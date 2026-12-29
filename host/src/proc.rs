//! Child processes a request can be cancelled out of, and the shared clock.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// A service failure: one of the contract's error names plus a message.
#[derive(Debug, Clone, PartialEq)]
pub struct Fail {
    pub error: &'static str,
    pub message: String,
}

impl Fail {
    pub fn new(error: &'static str, message: impl Into<String>) -> Fail {
        Fail { error, message: message.into() }
    }
    pub fn invalid(m: impl Into<String>) -> Fail {
        Fail::new("invalid", m)
    }
    pub fn failed(m: impl Into<String>) -> Fail {
        Fail::new("failed", m)
    }
    pub fn unavailable(m: impl Into<String>) -> Fail {
        Fail::new("unavailable", m)
    }
}

/// Cancellation for one request. `cancel` abandons it (the host answers
/// `/cancelled` or `/timeout` itself); `stop` asks the worker to finish early
/// and still answer (speech stop, stop-listen). Either kills a running child.
#[derive(Debug, Default)]
pub struct Token {
    cancelled: AtomicBool,
    stopped: AtomicBool,
    pid: AtomicI32,
}

impl Token {
    pub fn new() -> Token {
        Token::default()
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.kill();
    }
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.kill();
    }
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
    pub fn halted(&self) -> bool {
        self.is_cancelled() || self.is_stopped()
    }
    /// Forget a stop (a worker that stopped one phase and goes on to the next).
    pub fn reset_stop(&self) {
        self.stopped.store(false, Ordering::SeqCst);
    }
    /// Name the child `cancel`/`stop` should signal (0 for none).
    pub fn attach(&self, pid: u32) {
        self.pid.store(pid as i32, Ordering::SeqCst);
    }
    fn kill(&self) {
        let pid = self.pid.load(Ordering::SeqCst);
        if pid > 0 {
            // SAFETY: plain signal to a child this process spawned and has not reaped.
            unsafe {
                libc::kill(pid, libc::SIGTERM);
            }
        }
    }
}

#[derive(Debug)]
pub enum RunError {
    /// The token was cancelled or stopped.
    Halted,
    Timeout,
    Spawn(String),
}

pub struct Output {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Run a child to completion, killing it if the token is halted or the
/// deadline passes. stdin, if given, is written from a helper thread.
pub fn run(
    cmd: &mut Command,
    stdin: Option<Vec<u8>>,
    token: &Token,
    deadline: Option<Instant>,
) -> Result<Output, RunError> {
    if token.halted() {
        return Err(RunError::Halted);
    }
    cmd.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| RunError::Spawn(format!("{}: {e}", cmd.get_program().to_string_lossy())))?;
    token.pid.store(child.id() as i32, Ordering::SeqCst);
    let writer = stdin.and_then(|bytes| {
        child.stdin.take().map(|mut pipe| {
            std::thread::spawn(move || {
                let _ = pipe.write_all(&bytes);
            })
        })
    });
    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
    let out_reader = std::thread::spawn(move || {
        let mut buf = vec![];
        if let Some(p) = out_pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let err_reader = std::thread::spawn(move || {
        let mut buf = vec![];
        if let Some(p) = err_pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let mut halted = None;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(_) => break None,
        }
        if token.halted() {
            halted = Some(RunError::Halted);
        } else if deadline.is_some_and(|d| Instant::now() >= d) {
            halted = Some(RunError::Timeout);
        }
        if halted.is_some() {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(4));
    };
    token.pid.store(0, Ordering::SeqCst);
    if let Some(w) = writer {
        let _ = w.join();
    }
    let stdout = out_reader.join().unwrap_or_default();
    let stderr = err_reader.join().unwrap_or_default();
    if let Some(h) = halted {
        return Err(h);
    }
    if token.halted() {
        return Err(RunError::Halted);
    }
    match status {
        Some(s) => Ok(Output { code: s.code().unwrap_or(-1), stdout, stderr }),
        None => Err(RunError::Spawn("the child process could not be waited for".into())),
    }
}

/// A sleep that ends early when the token is halted. Returns false if halted.
pub fn sleep(token: &Token, ms: u64) -> bool {
    let end = Instant::now() + Duration::from_millis(ms);
    loop {
        if token.halted() {
            return false;
        }
        let now = Instant::now();
        if now >= end {
            return true;
        }
        std::thread::sleep((end - now).min(Duration::from_millis(5)));
    }
}

/// Find an executable on PATH.
pub fn which(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        let p = PathBuf::from(name);
        return p.is_file().then_some(p);
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file())
}

/// Programs that play a WAV file: macOS, then PulseAudio, PipeWire and ALSA.
const PLAYERS: [&str; 4] = ["afplay", "paplay", "pw-play", "aplay"];

/// The command that plays `wav`, its samples times `gain`, with the first player this machine has.
pub fn player(wav: &Path, gain: f64) -> Option<Command> {
    let (name, bin) = PLAYERS.iter().find_map(|n| Some((*n, which(n)?)))?;
    let mut cmd = Command::new(bin);
    cmd.args(player_volume(name, gain)).arg(wav);
    Some(cmd)
}

fn player_volume(name: &str, gain: f64) -> Vec<String> {
    match name {
        "afplay" => vec!["-v".into(), format!("{gain:.2}")],
        // PulseAudio's scale is cubic: 65536 is unchanged, and twice that is eight times.
        "paplay" => vec![format!("--volume={:.0}", gain.cbrt() * 65536.0)],
        "pw-play" => vec![format!("--volume={gain:.2}")],
        _ => vec!["-q".into()], // aplay has no volume of its own
    }
}

#[cfg(test)]
mod player_tests {
    #[test]
    fn each_player_gets_its_own_volume_option() {
        assert_eq!(super::player_volume("afplay", 0.5), ["-v", "0.50"]);
        assert_eq!(super::player_volume("paplay", 1.0), ["--volume=65536"]);
        assert_eq!(super::player_volume("paplay", 0.125), ["--volume=32768"]);
        assert_eq!(super::player_volume("pw-play", 1.0), ["--volume=1.00"]);
        assert_eq!(super::player_volume("aplay", 0.5), ["-q"]);
    }
}

/// A private scratch directory for this process (speech audio, request bodies).
pub fn scratch_dir() -> std::io::Result<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("gdhost-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    Ok(dir)
}

/// Host time in milliseconds: monotonic in a window, advanced only by ticks headless.
#[derive(Debug)]
pub struct Clock {
    start: Instant,
    manual: Option<AtomicU64>,
}

impl Clock {
    pub fn monotonic() -> Clock {
        Clock { start: Instant::now(), manual: None }
    }
    pub fn manual() -> Clock {
        Clock { start: Instant::now(), manual: Some(AtomicU64::new(0)) }
    }
    pub fn now(&self) -> u64 {
        match &self.manual {
            Some(m) => m.load(Ordering::SeqCst),
            None => self.start.elapsed().as_millis() as u64,
        }
    }
    pub fn is_manual(&self) -> bool {
        self.manual.is_some()
    }
    /// Set a manual clock (ignored for a monotonic one).
    pub fn set(&self, ms: u64) {
        if let Some(m) = &self.manual {
            m.store(ms, Ordering::SeqCst);
        }
    }
}
