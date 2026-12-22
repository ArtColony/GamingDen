//! End-to-end tests: the real `gdhost` binary driving tests/host/miniapp.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

fn miniapp() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/host/miniapp").canonicalize().unwrap()
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gdhost-e2e-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

struct Run {
    code: i32,
    out: String,
    err: String,
}

fn gdhost(args: &[&str]) -> Run {
    let o = Command::new(env!("CARGO_BIN_EXE_gdhost"))
        .args(args)
        .env_remove("GAMINGDEN_LLM")
        .env_remove("GAMINGDEN_DATA")
        .output()
        .expect("gdhost runs");
    Run {
        code: o.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&o.stdout).into_owned(),
        err: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

fn key(c: &str) -> String {
    format!(r#"{{"Name":"Key","Key":"Char","Char":"{c}"}}"#)
}

const TICK: &str = r#"{"Name":"Tick","ticks":1}"#;

/// Write a script and run `gdhost script` on the miniapp with extra arguments.
fn script(name: &str, lines: &[String], extra: &[&str]) -> Run {
    let dir = scratch(name);
    let path = dir.join("events.jsonl");
    std::fs::write(&path, lines.join("\n") + "\n").unwrap();
    let root = miniapp();
    let mut args = vec!["script", path.to_str().unwrap(), "--root", root.to_str().unwrap()];
    args.extend_from_slice(extra);
    gdhost(&args)
}

fn lines(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn script_drives_the_lifecycle_and_storage() {
    let r = script(
        "lifecycle",
        &[
            "# comments and blank lines are skipped".to_string(),
            String::new(),
            r#"{"Name":"Down","X":10,"Y":20}"#.to_string(),
            r#"{"Name":"Up","X":10,"Y":20}"#.to_string(),
            r#"{"Name":"Tick","ticks":30}"#.to_string(),
            key("s"),
            TICK.to_string(),
            key("a"),
            key("a"),
            key("S"),
            r#"{"Name":"Key","Key":"Return","Mods":["shift","cmd"]}"#.to_string(),
            r#"{"Name":"Lifecycle","What":"suspend"}"#.to_string(),
            r#"{"Name":"NoSuchEvent","X":1}"#.to_string(),
        ],
        &["--set", "mode=test", "--set", "level=3"],
    );
    assert_eq!(r.code, 0, "stdout:\n{}\nstderr:\n{}", r.out, r.err);
    let want = [
        "init: fresh",
        "init: host gdhost 0.1.0 contract 1 stage [ 1280 800 ] now 0 seed 123456789",
        "init: services [ /storage /memory /inference /speech /audio /catalog /clock ]",
        "init: package dice kind game root games/dice/ contract 1 entry game.ps",
        "down 10 20 button 0",
        "up",
        "service put ok true final true",
        "service get-missing ok null final true",
        "state /schema 1 /count 31 /x 10 /y 20 /note (none) /tags [ /a (b) 1.5 true null ] ",
        "named key /Return mods [ /shift /cmd ]",
        "lifecycle /suspend",
        // results arrive before the next tick, or when the script ends
        "service append ok 1 final true",
        "service read ok [ << /n 31 >> ] final true",
        "service append ok 2 final true",
        "service read ok [ << /n 31 >> << /n 31 >> ] final true",
        "unload",
    ];
    let mut at = 0;
    for w in want {
        let found = r.out[at..].find(w).unwrap_or_else(|| panic!("missing (in order) {w:?} in:\n{}", r.out));
        at += found + w.len();
    }
    assert!(r.out.contains("/mode (test)") && r.out.contains("/level (3)"), "{}", r.out);
    // The stored value came back as the same plain data (names, strings, reals, null).
    let get = r.out.lines().find(|l| l.starts_with("service get ok")).unwrap();
    for part in ["/x 10", "/y 20", "/count 30", "/note (none)", "/schema 1", "/tags [ /a (b) 1.5 true null ]"] {
        assert!(get.contains(part), "{get}");
    }
    // Invalid packages are skipped with a reason and never reach the catalog.
    assert!(r.err.contains("skipped") && r.err.contains("contract 99"), "{}", r.err);
    assert!(!r.out.contains("package broken") && !r.out.contains("package escape"));
}

#[test]
fn script_output_is_deterministic() {
    let events = lines(&[
        r#"{"Name":"Down","X":300,"Y":200}"#,
        &key("i"),
        &key("p"),
        &key("m"),
        &key("w"),
        &key("k"),
        r#"{"Name":"Tick","ticks":5}"#,
        r#"{"Name":"Tick","ticks":40}"#,
        &key("S"),
    ]);
    let a = script("det-a", &events, &[]);
    let b = script("det-b", &events, &[]);
    assert_eq!(a.code, 0, "{}\n{}", a.out, a.err);
    assert_eq!(a.out, b.out);
    assert!(a.out.contains("/provider (fake)"), "{}", a.out);
    assert!(a.out.contains("/iso (2026-12-22T14:00:00)"));
    // Speech is the silent fake: a first part now, the final part once enough ticks have passed.
    let first = a.out.find("service speak ok << ").expect("first speech part");
    assert!(a.out[first..].contains("final false"));
    let done = a.out.find("service speak ok << /done true >> final true").expect("final speech part");
    assert!(done > first);
    // Memory: remembered, recalled for the owner, invisible to another owner.
    assert!(a.out.contains("service remember ok 1 final true"));
    assert!(a.out.contains("service recall-other ok [ ] final true"));
    let recall = a.out.lines().find(|l| l.starts_with("service recall ok")).unwrap();
    assert!(recall.contains("(The tester rolled double sixes.)") && recall.contains("/roll [ 6 6 ]"), "{recall}");
}

#[test]
fn snapshot_survives_a_new_process() {
    let data = scratch("snapshot-data");
    let data = data.to_str().unwrap();
    let first = script(
        "snap-1",
        &lines(&[r#"{"Name":"Down","X":111,"Y":222}"#, r#"{"Name":"Tick","ticks":7}"#, &key("n"), &key("S")]),
        &["--data", data, "--save-at-end"],
    );
    assert_eq!(first.code, 0, "{}\n{}", first.out, first.err);
    assert!(first.out.contains("init: fresh"));
    let saved = first.out.lines().find(|l| l.starts_with("state ")).unwrap().trim_start_matches("state ").to_string();
    assert!(saved.contains("/count 1007") && saved.contains("/note (changed)") && saved.contains("/x 111"), "{saved}");

    // A new process restores exactly what gd-save returned.
    let second = script("snap-2", &lines(&[&key("S")]), &["--data", data]);
    assert_eq!(second.code, 0, "{}\n{}", second.out, second.err);
    assert!(second.out.contains(&format!("init: restored {saved}")), "{}", second.out);
    assert!(second.out.contains(&format!("state {saved}")));

    // Without --save-at-end nothing is written; --fresh ignores the stored snapshot.
    let third = script("snap-3", &lines(&[&key("S")]), &["--data", data, "--fresh"]);
    assert!(third.out.contains("init: fresh"), "{}", third.out);
    assert!(third.out.contains("/count 0 /x 640"));
    let fourth = script("snap-4", &lines(&[&key("S")]), &["--data", data]);
    assert!(fourth.out.contains(&format!("init: restored {saved}")));

    // gd.quit saves too, and stops the script there.
    let quit = script("snap-5", &lines(&[r#"{"Name":"Down","X":5,"Y":6}"#, &key("q"), &key("n")]), &["--data", data]);
    assert_eq!(quit.code, 0, "{}\n{}", quit.out, quit.err);
    assert!(quit.out.contains("quitting") && !quit.out.contains("note changed"));
    let after = script("snap-6", &lines(&[&key("S")]), &["--data", data]);
    assert!(after.out.contains("/x 5 /y 6"), "{}", after.out);
}

#[test]
fn a_runaway_dispatch_is_cut_and_the_app_keeps_running() {
    let started = Instant::now();
    let r = script(
        "runaway",
        &lines(&[r#"{"Name":"Down","X":1,"Y":2}"#, &key("l"), &key("e"), &key("S"), TICK, &key("S")]),
        &[],
    );
    assert!(started.elapsed() < Duration::from_secs(20), "the budget must stop the loop promptly");
    assert_eq!(r.code, 1, "errors make the script exit 1");
    assert!(r.out.contains("looping forever"));
    assert!(r.err.contains("gd-dispatch failed: limitexceeded"), "{}", r.err);
    assert!(r.err.contains("budget") && r.err.contains("`loop`"), "{}", r.err);
    // The undefined name is reported with its command and a backtrace into app.ps.
    assert!(r.err.contains("gd-dispatch failed: undefined in `this-name-is-not-defined`"), "{}", r.err);
    assert!(r.err.contains(">>> this-name-is-not-defined <<<") && r.err.contains("app.ps:"), "{}", r.err);
    // State set before the failures is intact and later events still work.
    assert!(r.out.contains("state /schema 1 /count 0 /x 1 /y 2"), "{}", r.out);
    assert!(r.out.contains("state /schema 1 /count 1 /x 1 /y 2"), "{}", r.out);
    assert!(r.out.contains("unload"));
}

#[test]
fn file_reads_are_confined_to_the_roots() {
    let r = script("roots", &lines(&[&key("r")]), &[]);
    assert_eq!(r.code, 0, "{}\n{}", r.out, r.err);
    assert!(r.out.contains("read outside the roots: refused with /invalidfileaccess"), "{}", r.out);
    assert!(r.out.contains("run outside the roots: refused with /invalidfileaccess"), "{}", r.out);
    assert!(r.out.contains("read inside the roots: ok"));
}

#[test]
fn capabilities_backpressure_timeout_and_cancel() {
    // A service that is not granted raises invalidaccess; so does one that does not exist.
    let denied = script("denied", &lines(&[&key("d")]), &["--deny", "inference"]);
    assert_eq!(denied.code, 0, "{}\n{}", denied.out, denied.err);
    assert!(denied.out.contains("init: services [ /storage /memory /speech /audio /catalog /clock ]"), "{}", denied.out);
    assert!(denied.out.contains("denied service: /invalidaccess"), "{}", denied.out);
    assert!(denied.out.contains("unknown service: /invalidaccess"));
    // The debug service exists only when granted.
    let no_debug = script("no-debug", &lines(&[&key("b")]), &[]);
    assert!(no_debug.out.contains("backpressure: 0 requests accepted, then /invalidaccess"), "{}", no_debug.out);

    let started = Instant::now();
    let r = script(
        "pressure",
        &lines(&[&key("b"), TICK, &key("t"), &key("c"), TICK, &key("v"), TICK, &key("s"), TICK]),
        &["--grant", "debug"],
    );
    assert_eq!(r.code, 0, "{}\n{}", r.out, r.err);
    assert!(started.elapsed() < Duration::from_secs(4), "cancel and timeout must not wait for the sleeps");
    assert!(r.out.contains("backpressure: 32 requests accepted, then /limitcheck"), "{}", r.out);
    assert_eq!(r.out.matches("error /cancelled").count(), 33, "{}", r.out);
    assert!(r.out.contains("service slow error /timeout"), "{}", r.out);
    assert!(r.out.contains("service cancelled-one error /cancelled"));
    assert!(r.out.contains("service bad-op error /invalid") && r.out.contains("service bad-payload error /invalid"));
    // After the pressure is gone requests work again.
    assert!(r.out.contains("service put ok true final true"));
}

#[test]
fn shot_composites_two_layers() {
    let dir = scratch("shot");
    let events = dir.join("events.jsonl");
    std::fs::write(&events, "{\"Name\":\"Down\",\"X\":300,\"Y\":200}\n").unwrap();
    let root = miniapp();
    let shoot = |name: &str, with_script: bool, extra: &[&str]| {
        let png = dir.join(name);
        let mut args = vec!["shot", "--out", png.to_str().unwrap(), "--root", root.to_str().unwrap()];
        if with_script {
            args.extend_from_slice(&["--script", events.to_str().unwrap()]);
        }
        args.extend_from_slice(extra);
        let r = gdhost(&args);
        assert_eq!(r.code, 0, "{}\n{}", r.out, r.err);
        (std::fs::read(&png).unwrap(), r.out)
    };
    let probes = ["--probe", "300,200", "--probe", "640,400", "--probe", "100,700", "--probe", "40,400"];
    let (a, out) = shoot("a.png", true, &probes);
    // PNG signature and IHDR size 1280x800.
    assert_eq!(&a[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(u32::from_be_bytes(a[16..20].try_into().unwrap()), 1280);
    assert_eq!(u32::from_be_bytes(a[20..24].try_into().unwrap()), 800);
    // The front layer's disc sits where the pointer went down; the back layer shows elsewhere.
    assert!(out.contains("probe 300 200 -> 230 51 26"), "{out}");
    assert!(out.contains("probe 640 400 -> 26 77 51"), "{out}");
    assert!(out.contains("probe 100 700 -> 26 77 51"), "{out}");
    assert!(out.contains("probe 40 400 -> 230 230 204"), "the back layer's frame line: {out}");
    // Same input, same bytes; different input, different picture.
    let (b, _) = shoot("b.png", true, &[]);
    assert_eq!(a, b);
    let (c, out) = shoot("c.png", false, &["--probe", "300,200", "--probe", "640,400", "--ticks", "3"]);
    assert_ne!(a, c);
    assert!(out.contains("probe 300 200 -> 26 77 51") && out.contains("probe 640 400 -> 230 51 26"), "{out}");
    // A higher scale renders more pixels of the same picture.
    let (d, out) = shoot("d.png", true, &["--scale", "2", "--probe", "300,200"]);
    assert_eq!(u32::from_be_bytes(d[16..20].try_into().unwrap()), 2560);
    assert!(out.contains("probe 300 200 -> 230 51 26"));
}

#[test]
fn only_damaged_layers_repaint_and_paint_failures_show_the_error_screen() {
    let r = script(
        "damage",
        &lines(&[TICK, TICK, r#"{"Name":"Down","X":50,"Y":60}"#, TICK, TICK, r#"{"Name":"Down","X":70,"Y":60}"#, TICK]),
        &["--paint"],
    );
    assert_eq!(r.code, 0, "{}\n{}", r.out, r.err);
    let stats = r.err.lines().find(|l| l.contains("stats:")).unwrap();
    assert!(stats.contains("paint back avg") && stats.contains("paint front avg"), "{stats}");
    let n = |layer: &str| {
        let at = stats.find(&format!("paint {layer} ")).unwrap();
        let rest = &stats[at..];
        let n = &rest[rest.find("(n=").unwrap() + 3..];
        n[..n.find(')').unwrap()].parse::<u32>().unwrap()
    };
    assert_eq!((n("back"), n("front")), (1, 3), "{stats}");
    assert!(stats.contains("frames 3"), "only frames that changed are composited: {stats}");

    // Break the front layer: three failed paints bring up the host error screen; fixing it recovers.
    let r = script("paintfail", &lines(&[TICK, &key("x"), TICK, TICK, TICK, TICK, &key("S"), &key("x"), r#"{"Name":"Tick","ticks":31}"#, TICK]), &["--paint"]);
    assert_eq!(r.code, 1);
    assert!(r.err.contains("gd-paint of /front failed: undefined in `this-paint-operator-does-not-exist`"), "{}", r.err);
    assert!(r.err.contains("three consecutive paint failures"), "{}", r.err);
    assert_eq!(r.err.matches("gd-paint of /front failed").count(), 3, "a repeated failure is logged three times, not every frame:\n{}", r.err);
    assert!(r.out.contains("state /schema 1"), "the app keeps running: {}", r.out);
    assert!(r.err.contains("painting works again"), "{}", r.err);
    let stats = r.err.lines().find(|l| l.contains("stats:")).unwrap();
    assert!(stats.contains("paint front"), "{stats}");

    // A layer that repaints fine on every tick must not hide a layer that never paints.
    let mut events = lines(&[TICK, &key("y"), &key("x")]);
    events.extend(std::iter::repeat_n(TICK.to_string(), 8));
    let r = script("paintfail-busy", &events, &["--paint"]);
    assert_eq!(r.code, 1);
    assert!(r.err.contains("three consecutive paint failures"), "{}", r.err);
    assert_eq!(r.err.matches("gd-paint of /front failed").count(), 3, "{}", r.err);
    assert!(!r.err.contains("painting works again"), "{}", r.err);

    // The error screen is what a shot shows while the failure lasts.
    let dir = scratch("paintfail-shot");
    let path = dir.join("events.jsonl");
    std::fs::write(&path, [key("x"), TICK.to_string()].join("\n") + "\n").unwrap();
    let root = miniapp();
    let png = dir.join("error.png");
    let shoot = |ticks: &str| {
        gdhost(&["shot", "--out", png.to_str().unwrap(), "--root", root.to_str().unwrap(), "--script", path.to_str().unwrap(),
                 "--ticks", ticks, "--probe", "1200,100"])
    };
    // Three failed paints are needed: with one paint per shot the app's own layers still show.
    let r = shoot("1");
    assert_eq!(r.code, 1);
    assert!(r.out.contains("probe 1200 100 -> 26 77 51"), "{}", r.out);
}

#[test]
fn postscript_print_goes_to_stderr_not_into_the_log_stream() {
    let r = script("print", &lines(&[&key("P"), &key("S")]), &[]);
    assert_eq!(r.code, 0, "{}\n{}", r.out, r.err);
    assert!(r.err.contains("[ps] printed with print") && r.err.contains("[ps] 42"), "{}", r.err);
    assert!(!r.out.contains("printed with print") && !r.out.contains("42\n"), "{}", r.out);
}

/// A throwaway HTTP server: records each request, answers from `respond(path, headers, body)`.
fn serve(
    respond: impl Fn(&str, &str, &str) -> (u16, String) + Send + 'static,
) -> (u16, std::sync::Arc<std::sync::Mutex<Vec<(String, String, String)>>>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
    let log = seen.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let Ok(mut conn) = conn else { continue };
            let mut buf = vec![];
            let mut chunk = [0u8; 4096];
            let (head_end, length) = loop {
                let n = conn.read(&mut chunk).unwrap_or(0);
                if n == 0 {
                    break (buf.len(), 0);
                }
                buf.extend_from_slice(&chunk[..n]);
                if let Some(at) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&buf[..at]).to_lowercase();
                    let length = head
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length:"))
                        .and_then(|v| v.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    break (at + 4, length);
                }
            };
            while buf.len() < head_end + length {
                let n = conn.read(&mut chunk).unwrap_or(0);
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
            }
            let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
            let body = String::from_utf8_lossy(&buf[head_end..]).into_owned();
            let path = head.split_whitespace().nth(1).unwrap_or("").to_string();
            let (status, reply) = respond(&path, &head.to_lowercase(), &body);
            log.lock().unwrap().push((head.lines().next().unwrap_or("").to_string(), head.to_lowercase(), body));
            let _ = write!(
                conn,
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}",
                reply.len()
            );
        }
    });
    (port, seen)
}

/// `gdhost script --live-services` on the miniapp with an environment for the adapters.
fn live_chat(name: &str, env: &[(&str, &str)]) -> Run {
    let dir = scratch(name);
    let path = dir.join("events.jsonl");
    std::fs::write(&path, [key("i"), TICK.to_string()].join("\n") + "\n").unwrap();
    let root = miniapp();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_gdhost"));
    cmd.args(["script", path.to_str().unwrap(), "--root", root.to_str().unwrap(), "--live-services"]);
    for var in ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_BASE_URL", "GAMINGDEN_LLM", "GAMINGDEN_LLM_URL",
                "GAMINGDEN_LLM_KEY", "GAMINGDEN_LLM_MODEL", "GAMINGDEN_LLM_THINKING", "GAMINGDEN_DATA"] {
        cmd.env_remove(var);
    }
    cmd.envs(env.iter().copied());
    let o = cmd.output().unwrap();
    Run {
        code: o.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&o.stdout).into_owned(),
        err: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

#[test]
fn anthropic_adapter_speaks_the_messages_api() {
    let (port, seen) = serve(|path, head, _body| {
        if path != "/v1/messages" {
            return (404, r#"{"type":"error","error":{"type":"not_found_error","message":"no such path"}}"#.into());
        }
        if !head.contains("x-api-key: sk-test-secret-123") {
            return (401, r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#.into());
        }
        (200, r#"{"id":"msg_1","type":"message","role":"assistant","content":[{"type":"text","text":"A fine roll indeed."}],"stop_reason":"end_turn","usage":{"input_tokens":9,"output_tokens":6}}"#.into())
    });
    let base = format!("http://127.0.0.1:{port}");
    let r = live_chat("anthropic-ok", &[("GAMINGDEN_LLM", "anthropic"), ("ANTHROPIC_API_KEY", "sk-test-secret-123"), ("ANTHROPIC_BASE_URL", &base)]);
    assert_eq!(r.code, 0, "{}\n{}", r.out, r.err);
    assert!(r.out.contains("/text (A fine roll indeed.)") && r.out.contains("/provider (anthropic)"), "{}", r.out);
    {
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        let (line, head, body) = &seen[0];
        assert!(line.starts_with("POST /v1/messages "), "{line}");
        assert!(head.contains("anthropic-version: 2023-06-01") && head.contains("content-type: application/json"), "{head}");
        let body: serde_json::Value = serde_json::from_str(body).expect("the body is JSON");
        assert_eq!(body["model"], "claude-haiku-5-5");
        assert_eq!(body["max_tokens"], 50);
        assert_eq!(body["system"], "You are a test.");
        assert_eq!(body["messages"], serde_json::json!([{"role": "user", "content": "Nice roll!"}]));
        assert_eq!(body["thinking"], serde_json::json!({"type": "disabled"}));
    }
    // The key never appears in anything the host prints.
    assert!(!r.out.contains("sk-test-secret") && !r.err.contains("sk-test-secret"));

    // A rejected key is an error event with the server's reason, not the key.
    let r = live_chat("anthropic-401", &[("GAMINGDEN_LLM", "anthropic"), ("ANTHROPIC_API_KEY", "sk-wrong-key-999"), ("ANTHROPIC_BASE_URL", &base), ("GAMINGDEN_LLM_MODEL", "claude-opus-5-6")]);
    assert_eq!(r.code, 0, "{}\n{}", r.out, r.err);
    assert!(r.out.contains("service chat error /failed"), "{}", r.out);
    assert!(!r.out.contains("sk-wrong-key") && !r.err.contains("sk-wrong-key"));
    let seen = seen.lock().unwrap();
    let body: serde_json::Value = serde_json::from_str(&seen[1].2).unwrap();
    assert_eq!(body["model"], "claude-opus-5-6");
    assert!(body.get("thinking").is_none(), "only Haiku models get thinking disabled: {body}");

    // No server at all: /unavailable.
    let r = live_chat("anthropic-down", &[("GAMINGDEN_LLM", "anthropic"), ("ANTHROPIC_API_KEY", "k"), ("ANTHROPIC_BASE_URL", "http://127.0.0.1:9")]);
    assert!(r.out.contains("service chat error /unavailable"), "{}", r.out);
}

#[test]
fn openai_adapter_speaks_chat_completions() {
    let (port, seen) = serve(|path, _head, _body| {
        if path != "/v1/chat/completions" {
            return (404, r#"{"error":{"message":"no such path"}}"#.into());
        }
        (200, r#"{"choices":[{"message":{"role":"assistant","content":"Local model says hi."}}]}"#.into())
    });
    let base = format!("http://127.0.0.1:{port}");
    let r = live_chat("openai", &[("GAMINGDEN_LLM_URL", &base), ("GAMINGDEN_LLM_KEY", "local-key-abc"), ("GAMINGDEN_LLM_MODEL", "qwen")]);
    assert_eq!(r.code, 0, "{}\n{}", r.out, r.err);
    assert!(r.out.contains("/text (Local model says hi.)") && r.out.contains("/provider (openai)"), "{}", r.out);
    let seen = seen.lock().unwrap();
    let (line, head, body) = &seen[0];
    assert!(line.starts_with("POST /v1/chat/completions "), "{line}");
    assert!(head.contains("authorization: bearer local-key-abc"), "{head}");
    let body: serde_json::Value = serde_json::from_str(body).unwrap();
    assert_eq!(body["model"], "qwen");
    assert_eq!(body["messages"][0], serde_json::json!({"role": "system", "content": "You are a test."}));
    assert_eq!(body["messages"][1], serde_json::json!({"role": "user", "content": "Nice roll!"}));

    // GAMINGDEN_LLM=none answers /unavailable without touching the network.
    let r = live_chat("none", &[("GAMINGDEN_LLM", "none")]);
    assert!(r.out.contains("service chat error /unavailable"), "{}", r.out);
}

#[test]
fn catalog_lists_searches_and_reports_invalid_packages() {
    let root = miniapp();
    let root = root.to_str().unwrap();
    let data = scratch("catalog-data");
    let data = data.to_str().unwrap();
    let all = gdhost(&["catalog", "--root", root, "--data", data]);
    assert_eq!(all.code, 0);
    assert_eq!(all.out.trim(), "dice\tgame\t0.1.0\tDice\tRoll two dice; a fixture for the host tests.");
    assert_eq!(gdhost(&["catalog", "--root", root, "--data", data, "FIXTURE", "roll"]).out.lines().count(), 1);
    assert_eq!(gdhost(&["catalog", "--root", root, "--data", data, "dice", "chess"]).out.trim(), "");
    let invalid = gdhost(&["catalog", "--root", root, "--data", data, "--invalid"]);
    assert_eq!(invalid.out.lines().count(), 2, "{}", invalid.out);
    assert!(invalid.out.contains("games/broken\trequires contract 99"), "{}", invalid.out);
    assert!(invalid.out.contains("games/escape\tentry '../dice/game.ps'"), "{}", invalid.out);
}

#[test]
fn memory_cli_lists_exports_edits_and_forgets() {
    let data = scratch("memory-data");
    let data = data.to_str().unwrap();
    let r = script("memory", &lines(&[&key("m"), TICK, &key("m"), TICK]), &["--data", data]);
    assert_eq!(r.code, 0, "{}\n{}", r.out, r.err);
    let list = gdhost(&["memory", "list", "--data", data]);
    assert_eq!(list.code, 0, "{}", list.err);
    assert_eq!(list.out.lines().count(), 3, "{}", list.out);
    assert!(list.out.contains("char-mini\tepisodic\t0.7") && list.out.contains("The tester rolled double sixes."));
    assert_eq!(gdhost(&["memory", "list", "--data", data, "--owner", "nobody"]).out.lines().count(), 1);

    let edit = gdhost(&["memory", "edit", "1", "--data", data, "--text", "The tester rolled a 6 and a 5.", "--importance", "0.2"]);
    assert_eq!(edit.code, 0, "{}", edit.err);
    let export = gdhost(&["memory", "export", "--data", data, "--owner", "char-mini"]);
    let json: serde_json::Value = serde_json::from_str(&export.out).expect("export is JSON");
    let rows = json.as_array().unwrap();
    assert_eq!(rows.len(), 2);
    let edited = rows.iter().find(|r| r["id"] == 1).unwrap();
    assert_eq!(edited["text"], "The tester rolled a 6 and a 5.");
    assert_eq!(edited["importance"], 0.2);
    assert_eq!(edited["kind"], serde_json::json!({"$n": "episodic"}));
    assert_eq!(edited["data"]["roll"], serde_json::json!([6, 6]));

    assert_eq!(gdhost(&["memory", "forget", "--data", data, "--id", "1"]).out.trim(), "forgot 1");
    assert_eq!(gdhost(&["memory", "forget", "--data", data, "--owner", "char-mini"]).out.trim(), "forgot 1");
    assert_eq!(gdhost(&["memory", "list", "--data", data]).out.lines().count(), 1);
    assert_eq!(gdhost(&["memory", "edit", "1", "--data", data, "--text", "x"]).code, 1);
    assert_eq!(gdhost(&["memory", "forget", "--data", data]).code, 1);
}

#[test]
fn bench_reports_dispatch_and_paint_times() {
    let root = miniapp();
    let r = gdhost(&["bench", "--ticks", "20", "--root", root.to_str().unwrap(), "--scale", "1", "--full"]);
    assert_eq!(r.code, 0, "{}\n{}", r.out, r.err);
    assert!(r.out.contains("bench: 20 ticks at 1280x800 px"), "{}", r.out);
    assert!(r.out.contains("steady: dispatch avg") && r.out.contains("paint back avg") && r.out.contains("rss"), "{}", r.out);
}

#[test]
fn bad_invocations_fail_cleanly() {
    let dir = scratch("empty-root");
    let r = gdhost(&["shot", "--out", dir.join("x.png").to_str().unwrap(), "--root", dir.to_str().unwrap()]);
    assert_eq!(r.code, 1);
    assert!(r.err.contains("has no app.ps"), "{}", r.err);
    assert_eq!(gdhost(&["frobnicate"]).code, 1);
    assert_eq!(gdhost(&["script"]).code, 1);
    assert_eq!(gdhost(&["--help"]).code, 0);
    // An app whose app.ps fails to load reports the PostScript error.
    std::fs::write(dir.join("app.ps"), "/gd-init { pop } def\n1 0 div\n").unwrap();
    let r = gdhost(&["shot", "--out", dir.join("x.png").to_str().unwrap(), "--root", dir.to_str().unwrap()]);
    assert_eq!(r.code, 1);
    assert!(r.err.contains("loading app.ps failed: undefinedresult"), "{}", r.err);
}
