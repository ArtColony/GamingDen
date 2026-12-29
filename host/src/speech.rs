//! The `speech` service: speak (flite, then `say`, then silent timing) and
//! push-to-talk listening (ffmpeg + whisper-cli).

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

use crate::plain;
use crate::proc::{self, Fail, RunError, Token};
use crate::services::{Ctx, Msg};
use crate::wav;

/// Optional tools built by a psavatar checkout: `GAMINGDEN_PSAVATAR` names the
/// checkout (scripts/run.sh sets it when a sibling `../psavatar` exists). Unset, these
/// paths do not exist and the engines fall through.
fn psavatar(rel: &str) -> String {
    let base = std::env::var("GAMINGDEN_PSAVATAR").unwrap_or_else(|_| "/nonexistent".into());
    format!("{base}/target/{rel}")
}

/// Envelope values per second.
pub const ENVELOPE_HZ: u32 = 30;

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakRequest {
    pub text: String,
    pub voice: Option<String>,
    pub rate: f64,
    pub actor: String,
    /// Where the fallback chain starts: `flite`, `say` or `none`.
    pub engine: String,
}

impl SpeakRequest {
    /// `/text /voice /rate /actor`; `/voice` may be a name or the persona's
    /// `<< /engine /name /rate >>` dict; `/engine` may also be given beside it.
    pub fn from_payload(p: &Json) -> Result<SpeakRequest, Fail> {
        let text = p
            .get("text")
            .and_then(Json::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| Fail::invalid("speak needs /text (a non-empty string)"))?;
        if text.len() > 4000 {
            return Err(Fail::invalid("speak /text is longer than 4000 bytes"));
        }
        let voice_dict = p.get("voice").filter(|v| v.is_object() && plain::is_name(v).is_none());
        let voice = match voice_dict {
            Some(d) => plain::field(d, "name").map(str::to_string),
            None => p.get("voice").and_then(plain::text).map(str::to_string),
        }
        .filter(|v| !v.is_empty() && v != "auto" && v != "default");
        if let Some(v) = &voice {
            let ok = v.len() <= 64 && v.chars().all(|c| c.is_alphanumeric() || " _-().".contains(c)) && !v.starts_with('-');
            if !ok {
                return Err(Fail::invalid(format!("speak /voice '{v}' is not a voice name")));
            }
        }
        let rate = p
            .get("rate")
            .and_then(Json::as_f64)
            .or_else(|| voice_dict.and_then(|d| d.get("rate")).and_then(Json::as_f64))
            .unwrap_or(1.0);
        let engine = plain::field(p, "engine")
            .or_else(|| voice_dict.and_then(|d| plain::field(d, "engine")))
            .map(str::to_string)
            .or_else(|| std::env::var("GAMINGDEN_TTS").ok().filter(|v| !v.is_empty()))
            .unwrap_or_else(|| "flite".into());
        Ok(SpeakRequest {
            text: text.to_string(),
            voice,
            rate: if rate.is_finite() { rate.clamp(0.25, 4.0) } else { 1.0 },
            actor: plain::field(p, "actor").unwrap_or("").to_string(),
            engine,
        })
    }
}

/// Duration to assume when there is no audio: 60 ms per character.
pub fn estimate_ms(text: &str) -> u64 {
    (text.chars().count() as u64 * 60).max(300)
}

/// The first stream part.
pub fn first_part(started: u64, duration: u64, visemes: &[(u64, &str)], envelope: &[f64], engine: &str) -> Json {
    json!({
        "started": started,
        "duration": duration,
        "visemes": visemes.iter().map(|(t, n)| json!([t, plain::name(n)])).collect::<Vec<_>>(),
        "envelope": envelope,
        "engine": plain::name(engine),
    })
}

pub fn done_part(stopped: bool) -> Json {
    if stopped { json!({"done": true, "stopped": true}) } else { json!({"done": true}) }
}

/// psavatar's phoneme-to-viseme table (`src/voice.rs`, `align`).
pub fn viseme_of(phoneme: &str) -> &'static str {
    match phoneme {
        "m" | "b" | "p" => "MBP",
        "pau" | "sil" => "rest",
        "f" | "v" => "FV",
        "ow" | "uw" | "ao" | "w" | "oy" | "uh" => "O",
        "iy" | "ih" | "ey" | "eh" => "EE",
        "aa" | "ah" | "ae" | "ay" | "aw" => "AA",
        _ => "mid",
    }
}

/// flite's `-psdur` output (`phoneme:end-time ...`, times restarting with
/// each utterance) as viseme start times in ms, stretched to the clip's real
/// length. Empty when the timing disagrees with the audio by more than
/// max(10%, 200 ms), as upstream: then only the envelope drives the mouth.
pub fn visemes(timing: &str, wav_ms: u64) -> Vec<(u64, &'static str)> {
    let mut ends: Vec<(&'static str, f64)> = vec![];
    let (mut end, mut offset) = (0.0_f64, 0.0_f64);
    for token in timing.split_whitespace() {
        let Some((ph, t)) = token.split_once(':') else { return vec![] };
        let Ok(t) = t.parse::<f64>() else { return vec![] };
        if !(0.0..120.0).contains(&t) {
            return vec![];
        }
        if offset + t < end {
            offset = end;
        }
        end = offset + t;
        ends.push((viseme_of(ph), end));
    }
    let total = wav_ms as f64;
    if end <= 0.0 || (end * 1000.0 - total).abs() >= (total * 0.10).max(200.0) {
        return vec![];
    }
    let mut out: Vec<(u64, &'static str)> = vec![];
    let mut start = 0u64;
    for (name, t) in ends {
        let next = (t / end * total).round() as u64;
        if next > start {
            if out.last().map(|l| l.1) != Some(name) {
                out.push((start, name));
            }
            start = next;
        }
    }
    out
}

pub fn find_flite() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("GAMINGDEN_FLITE") {
        if !p.is_empty() {
            let p = PathBuf::from(p);
            return p.is_file().then_some(p);
        }
    }
    proc::which("flite").or_else(|| {
        let p = PathBuf::from(psavatar("flite/bin/flite"));
        p.is_file().then_some(p)
    })
}

struct Clip {
    path: PathBuf,
    duration: u64,
    visemes: Vec<(u64, &'static str)>,
    envelope: Vec<f64>,
}

/// Speech engines write quietly, and some voices more than others: bring the loudest sample
/// near full scale, so nothing is clipped, but never by more than three times.
fn speech_gain(samples: &[i16]) -> f64 {
    let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
    if peak == 0 { 1.0 } else { (0.95 * 32767.0 / peak as f64).clamp(1.0, 3.0) }
}

fn read_clip(path: PathBuf, timing: Option<&str>) -> Result<Clip, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let w = wav::parse(&bytes)?;
    let duration = w.duration_ms();
    if duration == 0 {
        return Err("the synthesiser wrote no audio".into());
    }
    // In the file and not through the player's volume, which some sound servers ignore.
    let gain = speech_gain(&w.samples);
    if gain > 1.0 {
        std::fs::write(&path, wav::encode(&w, gain)).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(Clip {
        visemes: timing.map(|t| visemes(t, duration)).unwrap_or_default(),
        envelope: wav::envelope(&w, ENVELOPE_HZ),
        duration,
        path,
    })
}

enum Synth {
    Clip(Clip),
    /// Try the next engine.
    Next(String),
    Halted,
}

fn run_synth(cmd: &mut Command, stdin: Option<Vec<u8>>, token: &Token) -> Result<proc::Output, Synth> {
    match proc::run(cmd, stdin, token, Some(Instant::now() + Duration::from_secs(20))) {
        Ok(out) if out.code == 0 => Ok(out),
        Ok(out) => Err(Synth::Next(format!(
            "exit {}: {}",
            out.code,
            String::from_utf8_lossy(&out.stderr).trim().chars().take(200).collect::<String>()
        ))),
        Err(RunError::Halted) => Err(Synth::Halted),
        Err(RunError::Timeout) => Err(Synth::Next("synthesis took longer than 20 s".into())),
        Err(RunError::Spawn(e)) => Err(Synth::Next(e)),
    }
}

fn synth_flite(req: &SpeakRequest, out: PathBuf, token: &Token) -> Synth {
    let Some(bin) = find_flite() else { return Synth::Next("flite not found".into()) };
    let voice = req.voice.as_deref().unwrap_or("rms");
    let mut cmd = Command::new(bin);
    cmd.args(["-voice", voice, "-psdur"]);
    if (req.rate - 1.0).abs() > 0.01 {
        cmd.args(["--setf", &format!("duration_stretch={:.3}", 1.0 / req.rate)]);
    }
    cmd.args(["-f", "/dev/stdin", "-o"]).arg(&out);
    match run_synth(&mut cmd, Some(req.text.clone().into_bytes()), token) {
        Ok(o) => {
            let timing = String::from_utf8_lossy(&o.stdout).into_owned();
            match read_clip(out, Some(&timing)) {
                Ok(c) => Synth::Clip(c),
                Err(e) => Synth::Next(e),
            }
        }
        Err(s) => s,
    }
}

fn synth_say(req: &SpeakRequest, out: PathBuf, token: &Token) -> Synth {
    let Some(bin) = proc::which("say") else { return Synth::Next("say not found".into()) };
    // The text goes through a file: `say` does not read /dev/stdin, and text
    // on the command line could be taken for an option.
    let text_path = out.with_extension("txt");
    if let Err(e) = std::fs::write(&text_path, &req.text) {
        return Synth::Next(format!("{}: {e}", text_path.display()));
    }
    let attempt = |voice: Option<&str>| {
        let mut cmd = Command::new(&bin);
        if let Some(v) = voice {
            cmd.args(["-v", v]);
        }
        cmd.args(["-r", &format!("{:.0}", 175.0 * req.rate)])
            .arg("-o")
            .arg(&out)
            .args(["--file-format=WAVE", "--data-format=LEI16@22050", "-f"])
            .arg(&text_path);
        run_synth(&mut cmd, None, token)
    };
    let mut result = attempt(req.voice.as_deref());
    // A flite voice name (rms, slt) means nothing to `say`: use the system voice.
    if req.voice.is_some() && matches!(result, Err(Synth::Next(_))) {
        result = attempt(None);
    }
    let _ = std::fs::remove_file(&text_path);
    match result {
        Ok(_) => match read_clip(out, None) {
            Ok(c) => Synth::Clip(c),
            Err(e) => Synth::Next(e),
        },
        Err(s) => s,
    }
}

/// Worker body for `speak` with real engines. Sends the first part when
/// playback starts and the final part when it ends (or is stopped).
pub fn speak(ctx: &Ctx, id: u64, req: &SpeakRequest, token: &Token, tx: &Sender<Msg>) {
    let order = ["flite", "say", "none"];
    let start = order.iter().position(|e| *e == req.engine).unwrap_or(0);
    let scratch = proc::scratch_dir().ok();
    let mut clip = None;
    let mut engine = "none";
    for e in &order[start..] {
        let Some(dir) = &scratch else { break };
        let out = dir.join(format!("speech-{id}.wav"));
        let result = match *e {
            "flite" => synth_flite(req, out, token),
            "say" => synth_say(req, out, token),
            _ => break,
        };
        match result {
            Synth::Clip(c) => {
                clip = Some(c);
                engine = e;
                break;
            }
            Synth::Halted => {
                if token.is_stopped() && !token.is_cancelled() {
                    let _ = tx.send(Msg::Part { id, payload: done_part(true), last: true, extend_ms: None });
                }
                return;
            }
            Synth::Next(why) => ctx.note(&format!("speech: {e} unavailable ({why}), falling back")),
        }
    }
    let Some(clip) = clip else {
        // Silent timing: the mouth can still move procedurally.
        let duration = estimate_ms(&req.text);
        let first = first_part(ctx.clock.now(), duration, &[], &[], "none");
        let _ = tx.send(Msg::Part { id, payload: first, last: false, extend_ms: None });
        let _ = tx.send(Msg::Timer { id, after_ms: duration, payload: done_part(false) });
        return;
    };
    let first = first_part(ctx.clock.now(), clip.duration, &clip.visemes, &clip.envelope, engine);
    let _ = tx.send(Msg::Part { id, payload: first, last: false, extend_ms: Some(clip.duration + 5000) });
    let started = Instant::now();
    let played = match proc::player(&clip.path, 1.0) {
        Some(mut cmd) => proc::run(&mut cmd, None, token, None),
        None => Err(RunError::Spawn("no audio player found".into())),
    };
    let _ = std::fs::remove_file(&clip.path);
    match played {
        Ok(out) if out.code == 0 => {
            let _ = tx.send(Msg::Part { id, payload: done_part(false), last: true, extend_ms: None });
        }
        Err(RunError::Halted) if token.is_cancelled() => {}
        Err(RunError::Halted) => {
            let _ = tx.send(Msg::Part { id, payload: done_part(true), last: true, extend_ms: None });
        }
        failed => {
            let why = match failed {
                Ok(out) => format!("exit {}: {}", out.code, String::from_utf8_lossy(&out.stderr).trim()),
                Err(RunError::Spawn(e)) => e,
                Err(_) => "stopped".into(),
            };
            ctx.note(&format!("speech: not heard ({why})"));
            // Not heard: keep the timing so the performance still ends on time.
            let after_ms = clip.duration.saturating_sub(started.elapsed().as_millis() as u64);
            let _ = tx.send(Msg::Timer { id, after_ms, payload: done_part(false) });
        }
    }
}

/// whisper-cli and a model, if the machine has them.
pub fn find_whisper() -> Option<(PathBuf, PathBuf)> {
    let bin = std::env::var("GAMINGDEN_WHISPER")
        .ok()
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| proc::which("whisper-cli"))
        .or_else(|| Some(PathBuf::from(psavatar("whisper/build/bin/whisper-cli"))))
        .filter(|p| p.is_file())?;
    let model = match std::env::var("GAMINGDEN_WHISPER_MODEL").ok().filter(|v| !v.is_empty()) {
        Some(m) => Some(PathBuf::from(m)).filter(|p| p.is_file()),
        None => {
            // A real model, not whisper.cpp's tiny `for-tests-*` placeholders.
            let mut models: Vec<PathBuf> = std::fs::read_dir(psavatar("whisper/models"))
                .ok()?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    name.starts_with("ggml-") && name.ends_with(".bin")
                })
                .filter(|p| p.metadata().map(|m| m.len() > 10 << 20).unwrap_or(false))
                .collect();
            models.sort();
            models.into_iter().next()
        }
    }?;
    Some((bin, model))
}

/// Worker body for `listen`: record until `stop-listen` or `/max-ms`, then transcribe.
pub fn listen(id: u64, payload: &Json, token: &Token, tx: &Sender<Msg>) {
    let fail = |f: Fail| {
        let _ = tx.send(Msg::Fail { id, fail: f });
    };
    let Some((whisper, model)) = find_whisper() else {
        return fail(Fail::unavailable("no speech recogniser (whisper-cli and a model) on this machine"));
    };
    let Some(ffmpeg) = proc::which("ffmpeg") else {
        return fail(Fail::unavailable("ffmpeg is not installed, cannot record"));
    };
    let max_ms = payload.get("max-ms").and_then(Json::as_u64).unwrap_or(8000).clamp(500, 60_000);
    let Ok(dir) = proc::scratch_dir() else { return fail(Fail::failed("no scratch directory")) };
    let wav_path = dir.join(format!("listen-{id}.wav"));
    let mut child = match Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-f", "avfoundation", "-i", ":0"])
        .args(["-ac", "1", "-ar", "16000", "-t", &format!("{:.3}", max_ms as f64 / 1000.0), "-y"])
        .arg(&wav_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return fail(Fail::unavailable(format!("ffmpeg: {e}"))),
    };
    token.attach(child.id());
    let hard_stop = Instant::now() + Duration::from_millis(max_ms + 3000);
    let mut asked_at: Option<Instant> = None;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) => {}
            Err(_) => break None,
        }
        if token.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            token.attach(0);
            let _ = std::fs::remove_file(&wav_path);
            return;
        }
        // stop-listen: the token already sent SIGTERM, which ffmpeg answers by
        // finishing the file. Give it two seconds before insisting.
        if token.is_stopped() && asked_at.is_none() {
            asked_at = Some(Instant::now());
        }
        if asked_at.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) || Instant::now() > hard_stop {
            let _ = child.kill();
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    token.attach(0);
    token.reset_stop();
    let recorded = wav_path.metadata().map(|m| m.len() > 1000).unwrap_or(false);
    if !recorded {
        let mut err = String::new();
        if let Some(mut pipe) = child.stderr.take() {
            use std::io::Read;
            let _ = pipe.read_to_string(&mut err);
        }
        let _ = std::fs::remove_file(&wav_path);
        return fail(Fail::unavailable(format!(
            "recording failed (microphone permission?): {} {}",
            status.map(|s| s.to_string()).unwrap_or_default(),
            err.trim().chars().take(200).collect::<String>()
        )));
    }
    let mut cmd = Command::new(whisper);
    cmd.arg("-m").arg(model).arg("-f").arg(&wav_path).args(["-nt", "-np"]);
    let result = proc::run(&mut cmd, None, token, Some(Instant::now() + Duration::from_secs(60)));
    let _ = std::fs::remove_file(&wav_path);
    match result {
        Ok(out) if out.code == 0 => {
            let text = String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let _ = tx.send(Msg::Part { id, payload: json!({ "text": text }), last: true, extend_ms: None });
        }
        Ok(out) => fail(Fail::failed(format!(
            "whisper-cli exited {}: {}",
            out.code,
            String::from_utf8_lossy(&out.stderr).trim().chars().take(200).collect::<String>()
        ))),
        Err(RunError::Halted) => {}
        Err(RunError::Timeout) => fail(Fail::new("timeout", "transcription took longer than 60 s")),
        Err(RunError::Spawn(e)) => fail(Fail::unavailable(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_voices_are_raised_without_clipping() {
        assert_eq!(speech_gain(&[]), 1.0);
        assert_eq!(speech_gain(&[0, i16::MIN]), 1.0); // already full
        assert_eq!(speech_gain(&[100, -200]), 3.0); // near silence is not blown up
        let gain = speech_gain(&[-15496, 9000]); // flite's rms voice
        assert!(gain > 1.9 && gain * 15496.0 <= 32767.0);
    }

    #[test]
    fn viseme_table_matches_upstream() {
        for (ph, v) in [("m", "MBP"), ("b", "MBP"), ("p", "MBP"), ("pau", "rest"), ("sil", "rest"), ("f", "FV"), ("v", "FV"),
                        ("ow", "O"), ("uw", "O"), ("ao", "O"), ("w", "O"), ("oy", "O"), ("uh", "O"),
                        ("iy", "EE"), ("ih", "EE"), ("ey", "EE"), ("eh", "EE"),
                        ("aa", "AA"), ("ah", "AA"), ("ae", "AA"), ("ay", "AA"), ("aw", "AA"),
                        ("hh", "mid"), ("l", "mid"), ("ax", "mid"), ("r", "mid")] {
            assert_eq!(viseme_of(ph), v, "{ph}");
        }
    }

    #[test]
    fn flite_timing_becomes_viseme_starts() {
        // real flite output for "Hello there, good move."
        let timing = "pau:0.119 hh:0.212 ax:0.261 l:0.412 ow:0.582 dh:0.638 eh:0.776 r:0.893 pau:0.945 g:1.031 uh:1.143 d:1.185 m:1.260 uw:1.538 v:1.644 pau:1.840 ";
        let v = visemes(timing, 1840);
        assert_eq!(v[0], (0, "rest"));
        assert_eq!(v[1], (119, "mid")); // hh ax l merged
        assert_eq!(v[2], (412, "O"));
        assert!(v.contains(&(1185, "MBP")));
        assert_eq!(v.last().unwrap(), &(1644, "rest"));
        assert!(v.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 != w[1].1));
        // stretched to the real clip length when close
        let v = visemes(timing, 1900);
        assert_eq!(v[1].0, (0.119f64 / 1.840 * 1900.0).round() as u64);
        // a second utterance restarts at zero and is offset
        let v = visemes("aa:0.5 pau:0.6 m:0.2 aa:0.5", 1100);
        assert_eq!(v, vec![(0, "AA"), (500, "rest"), (600, "MBP"), (800, "AA")]);
        // far from the audio length: envelope only
        assert!(visemes(timing, 4000).is_empty());
        assert!(visemes("garbage", 1000).is_empty());
    }

    #[test]
    fn speak_payload_forms() {
        let r = SpeakRequest::from_payload(&json!({"text": " Hello. ", "voice": "slt", "rate": 1.2, "actor": "char-1"})).unwrap();
        assert_eq!((r.text.as_str(), r.voice.as_deref(), r.rate, r.actor.as_str()), ("Hello.", Some("slt"), 1.2, "char-1"));
        let r = SpeakRequest::from_payload(&json!({"text": "Hi", "voice": {"engine": "say", "name": "Samantha", "rate": 0.95}})).unwrap();
        assert_eq!((r.engine.as_str(), r.voice.as_deref(), r.rate), ("say", Some("Samantha"), 0.95));
        assert!(SpeakRequest::from_payload(&json!({"text": ""})).is_err());
        assert!(SpeakRequest::from_payload(&json!({"text": "x", "voice": "-o /tmp/x"})).is_err());
        assert_eq!(estimate_ms("0123456789"), 600);
    }
}
