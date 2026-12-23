//! The persistent interpreter: load, dispatch, paint, composite, save.
//!
//! One `Runtime` is one loaded application. The window (`window.rs`) and the
//! headless drivers (`headless.rs`) both sit on top of it.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use pscat::host::Value;
use pscat::{Interp, Limits, PsError};
use serde_json::Value as Json;

use crate::manifest;
use crate::plain;
use crate::proc::Clock;
use crate::services::{self, Refusal, ServiceEvent, Services};
use crate::{CONTRACT, HOST_VERSION, STAGE_H, STAGE_W, TICK_HZ};

const MIB: usize = 1 << 20;
/// Contract section 9.
pub const DISPATCH_STEPS: u64 = 200_000_000;
pub const PAINT_STEPS: u64 = 400_000_000;
pub const CALL_TIME: Duration = Duration::from_secs(2);
pub const INTERP_MEMORY: usize = 512 * MIB;
/// Loading `app.ps` and `gd-init` is not a per-frame call: it gets a wider budget.
pub const LOAD_STEPS: u64 = 4_000_000_000;
pub const LOAD_TIME: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct Options {
    pub root: PathBuf,
    /// Storage, user packages and the log live here. `None`: nothing is
    /// persisted (a private in-memory database, no user packages).
    pub data_dir: Option<PathBuf>,
    /// `--set key=value`
    pub args: Vec<(String, String)>,
    /// Ignore a stored snapshot.
    pub fresh: bool,
    /// Real providers, audio and wall clock (false: deterministic fakes).
    pub live: bool,
    /// Host time advances only when the driver says so (headless).
    pub manual_clock: bool,
    /// Device pixels per stage unit.
    pub scale: f32,
    pub seed: Option<i64>,
    /// Services withheld from the granted list.
    pub deny: Vec<String>,
    /// Extra services granted (`debug`).
    pub grant: Vec<String>,
    /// Print `gd.log` lines on stdout (script mode) instead of stderr.
    pub log_to_stdout: bool,
}

impl Options {
    pub fn new(root: PathBuf) -> Options {
        Options {
            root,
            data_dir: None,
            args: vec![],
            fresh: false,
            live: false,
            manual_clock: true,
            scale: 1.0,
            seed: None,
            deny: vec![],
            grant: vec![],
            log_to_stdout: false,
        }
    }
}

/// State the native operators share with the runtime.
struct Shared {
    services: RefCell<Services>,
    damage: RefCell<Vec<String>>,
    quit: Cell<bool>,
    log_to_stdout: bool,
    log_file: RefCell<Option<std::fs::File>>,
}

impl Shared {
    fn write_file(&self, line: &str) {
        if let Some(f) = self.log_file.borrow_mut().as_mut() {
            let _ = writeln!(f, "{line}");
        }
    }
    /// A line the app logged with `gd.log`.
    fn app_log(&self, line: &str) {
        if self.log_to_stdout {
            println!("{line}");
        } else {
            eprintln!("[gd] {line}");
        }
        self.write_file(&format!("[gd] {line}"));
    }
    /// A host diagnostic.
    fn host_log(&self, line: &str) {
        eprintln!("[gdhost] {line}");
        self.write_file(&format!("[gdhost] {line}"));
    }
}

struct Layer {
    name: String,
    /// Premultiplied RGBA, the size of the canvas.
    pixels: Vec<u8>,
    damaged: bool,
    /// Rows that hold any ink (start, end exclusive).
    rows: (usize, usize),
    /// Every pixel is opaque: nothing below it shows.
    opaque: bool,
    /// Consecutive failed paints of this layer.
    failures: u32,
    last_error: String,
    /// Host time before which a layer that keeps failing is not tried again.
    retry_at: u64,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Timing {
    pub count: u64,
    pub total_ms: f64,
    pub max_ms: f64,
}

impl Timing {
    fn add(&mut self, d: Duration) {
        let ms = d.as_secs_f64() * 1000.0;
        self.count += 1;
        self.total_ms += ms;
        self.max_ms = self.max_ms.max(ms);
    }
    pub fn avg(&self) -> f64 {
        if self.count == 0 { 0.0 } else { self.total_ms / self.count as f64 }
    }
}

#[derive(Debug, Default, Clone)]
pub struct Stats {
    pub dispatch: Timing,
    pub paint: BTreeMap<String, Timing>,
    pub composite: Timing,
    pub frames: u64,
}

impl Stats {
    /// One line: average dispatch ms, paint ms per layer, frames, resident memory.
    pub fn report(&self) -> String {
        let mut s = format!(
            "dispatch avg {:.3} ms max {:.3} ms (n={})",
            self.dispatch.avg(),
            self.dispatch.max_ms,
            self.dispatch.count
        );
        for (name, t) in &self.paint {
            s.push_str(&format!(" | paint {name} avg {:.2} ms max {:.2} ms (n={})", t.avg(), t.max_ms, t.count));
        }
        s.push_str(&format!(
            " | composite avg {:.2} ms (n={}) | frames {} | rss {:.1} MiB",
            self.composite.avg(),
            self.composite.count,
            self.frames,
            rss_bytes() as f64 / MIB as f64
        ));
        s
    }
}

/// Resident set size of this process.
pub fn rss_bytes() -> u64 {
    std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u64>().ok())
        .map(|kib| kib * 1024)
        .unwrap_or(0)
}

pub struct Runtime {
    interp: Interp,
    shared: Rc<Shared>,
    pub clock: Arc<Clock>,
    layers: Vec<Layer>,
    width: u32,
    height: u32,
    composite: Vec<u8>,
    composite_stale: bool,
    error_screen: Option<Vec<u8>>,
    warned_no_layers: bool,
    warned_operands: bool,
    scale: f32,
    /// Errors that escaped `gd-dispatch`, `gd-paint` or `gd-save`.
    pub errors: u64,
    pub stats: Stats,
    pub load_ms: f64,
}

fn dict(entries: Vec<(&str, Value)>) -> Value {
    Value::Dict(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn name(n: &str) -> Value {
    Value::Name(n.to_string())
}

fn string(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

/// `/Down`, `/Up` or `/Move` at a stage position.
pub fn ev_pointer(kind: &str, x: f64, y: f64) -> Value {
    dict(vec![("Name", name(kind)), ("X", Value::Real(x)), ("Y", Value::Real(y)), ("Button", Value::Int(0))])
}

/// `/Key`: `key` is one of the contract's key names or `Char`; `text` is the typed text.
pub fn ev_key(key: &str, text: Option<&str>, mods: &[&str]) -> Value {
    let mut e = vec![("Name", name("Key")), ("Key", name(key))];
    if let Some(t) = text {
        e.push(("Char", string(t)));
    }
    e.push(("Mods", Value::Array(mods.iter().map(|m| name(m)).collect())));
    dict(e)
}

pub fn ev_lifecycle(what: &str) -> Value {
    dict(vec![("Name", name("Lifecycle")), ("What", name(what))])
}

pub fn ev_tick(now: u64, ticks: u64) -> Value {
    dict(vec![("Name", name("Tick")), ("now", Value::Int(now as i64)), ("ticks", Value::Int(ticks as i64))])
}

fn ev_service(e: &ServiceEvent) -> Value {
    let mut d = vec![("Name", name("Service")), ("id", Value::Int(e.id as i64))];
    let result = match &e.result {
        Ok(j) => plain::encode_json(j)
            .and_then(|_| plain::from_json(j))
            .map_err(|err| ("failed", format!("the result is not plain data: {err}"))),
        Err(f) => Err((f.error, f.message.clone())),
    };
    match result {
        Ok(v) => {
            d.push(("ok", Value::Bool(true)));
            d.push(("payload", v));
            d.push(("final", Value::Bool(e.last)));
        }
        Err((error, message)) => {
            d.push(("ok", Value::Bool(false)));
            d.push(("error", name(error)));
            d.push(("message", string(&message)));
            d.push(("final", Value::Bool(true)));
        }
    }
    dict(d)
}

/// One line of an `events.jsonl` script as an event dict. `Name`, `Key` and
/// `What` may be plain JSON strings; `Mods` an array of strings.
pub fn ev_from_json(j: &Json) -> Result<Value> {
    let obj = j.as_object().ok_or_else(|| anyhow!("an event must be a JSON object"))?;
    let kind = obj
        .get("Name")
        .and_then(plain::text)
        .ok_or_else(|| anyhow!("an event needs \"Name\""))?
        .to_string();
    let mut entries: Vec<(String, Value)> = vec![];
    for (k, v) in obj {
        let value = match (k.as_str(), v) {
            ("Name" | "Key" | "What", Json::String(s)) => name(s),
            ("Mods", Json::Array(a)) => Value::Array(
                a.iter()
                    .map(|m| plain::text(m).map(name).ok_or_else(|| anyhow!("Mods must be names")))
                    .collect::<Result<_>>()?,
            ),
            _ => plain::from_json(v).map_err(|e| anyhow!("{e}"))?,
        };
        entries.push((k.clone(), value));
    }
    let has = |k: &str| obj.contains_key(k);
    match kind.as_str() {
        "Down" | "Up" | "Move" => {
            if !has("X") || !has("Y") {
                bail!("a {kind} event needs X and Y");
            }
            if !has("Button") {
                entries.push(("Button".into(), Value::Int(0)));
            }
        }
        "Key" => {
            if !has("Key") {
                entries.push(("Key".into(), name("Char")));
            }
            if !has("Mods") {
                entries.push(("Mods".into(), Value::Array(vec![])));
            }
        }
        _ => {}
    }
    Ok(Value::Dict(entries))
}

/// Name, command, position and backtrace of an error, for the log.
fn describe(interp: &Interp, err: &PsError, what: &str) -> String {
    let d = interp.error_details(err);
    let mut s = format!("{what} failed: {}", d.name);
    if let Some(limit) = d.limit {
        s.push_str(&format!(" (the {limit} budget)"));
    }
    if let Some(detail) = &d.detail {
        s.push_str(&format!(": {detail}"));
    }
    if let Some(cmd) = &d.command {
        s.push_str(&format!(" in `{cmd}`"));
    }
    match (&d.file, d.line) {
        (Some(f), Some(l)) => s.push_str(&format!(" at {f}:{l}")),
        (None, Some(l)) => s.push_str(&format!(" at line {l}")),
        _ => {}
    }
    for frame in &d.backtrace {
        let proc_name = frame.procedure.as_deref().map(|p| format!("/{p}")).unwrap_or_else(|| "{...}".into());
        s.push_str(&format!("\n    in {proc_name}: {}", frame.excerpt));
        match (&frame.file, frame.line) {
            (Some(f), Some(l)) => s.push_str(&format!("   ({f}:{l})")),
            (None, Some(l)) => s.push_str(&format!("   (line {l})")),
            _ => {}
        }
    }
    s
}

impl Runtime {
    /// Load the application: read roots, operators, `app.ps`, catalog, `gd-init`.
    /// Changes the process's working directory to the application root.
    pub fn load(opts: &Options) -> Result<Runtime> {
        let started = Instant::now();
        let root = opts
            .root
            .canonicalize()
            .with_context(|| format!("application root {}", opts.root.display()))?;
        if !root.join("app.ps").is_file() {
            bail!("{} has no app.ps (pass --root DIR)", root.display());
        }
        std::env::set_current_dir(&root).with_context(|| format!("cannot enter {}", root.display()))?;

        let (db_path, user_dir, log_file) = match &opts.data_dir {
            Some(dir) => {
                let user = dir.join("packages");
                std::fs::create_dir_all(&user).with_context(|| format!("data directory {}", dir.display()))?;
                let log_path = dir.join("gdhost.log");
                if log_path.metadata().map(|m| m.len() > 5 << 20).unwrap_or(false) {
                    let _ = std::fs::rename(&log_path, dir.join("gdhost.log.1"));
                }
                let log = std::fs::OpenOptions::new().create(true).append(true).open(&log_path).ok();
                (Some(dir.join("gamingden.db")), Some(user.canonicalize()?), log)
            }
            None => (None, None, None),
        };

        let clock = Arc::new(if opts.manual_clock { Clock::manual() } else { Clock::monotonic() });
        let mut granted: Vec<String> = services::SERVICES
            .iter()
            .map(|s| s.to_string())
            .filter(|s| !opts.deny.contains(s))
            .collect();
        for g in &opts.grant {
            if !granted.contains(g) {
                granted.push(g.clone());
            }
        }
        let services = Services::new(services::Config {
            root: root.clone(),
            user_dir: user_dir.clone(),
            db_path,
            live: opts.live,
            clock: clock.clone(),
            granted: granted.clone(),
            // One application, one principal: every owner (social contract section 5).
            memory_owners: vec![String::new()],
        });
        let shared = Rc::new(Shared {
            services: RefCell::new(services),
            damage: RefCell::new(vec![]),
            quit: Cell::new(false),
            log_to_stdout: opts.log_to_stdout,
            log_file: RefCell::new(log_file),
        });

        let mut interp = Interp::with_page_scaled(STAGE_W, STAGE_H, opts.scale)
            .ok_or_else(|| anyhow!("scale {} gives an unusable page", opts.scale))?;
        interp.set_transparent_background();
        // What the app prints (`print`, `=`, `==`, `pstack`) goes to the host's
        // stderr with a [ps] prefix, so stdout carries only gd.log lines in script mode.
        interp.capture_stdout();
        let mut roots = vec![root.clone()];
        roots.extend(user_dir.clone());
        interp.set_read_roots(&roots).map_err(|e| anyhow!("read roots: {e}"))?;
        register_operators(&mut interp, &shared)?;

        let (width, height) = interp.canvas_size();
        let mut rt = Runtime {
            interp,
            shared,
            clock,
            layers: vec![],
            width,
            height,
            composite: vec![0; (width * height * 4) as usize],
            composite_stale: true,
            error_screen: None,
            warned_no_layers: false,
            warned_operands: false,
            scale: opts.scale,
            errors: 0,
            stats: Stats::default(),
            load_ms: 0.0,
        };

        rt.limits(LOAD_STEPS, LOAD_TIME)?;
        let loaded = rt.interp.run_source(b"(app.ps) run");
        rt.drain_ps_output();
        if let Err(e) = loaded {
            bail!("{}", describe(&rt.interp, &e, "loading app.ps"));
        }
        rt.interp.clear_operands();
        for needed in ["gd-init", "gd-dispatch", "gd-paint"] {
            if rt.interp.lookup(needed).is_none() {
                bail!("app.ps did not define /{needed} (docs/contracts/runtime.md section 2)");
            }
        }

        let scan = manifest::scan(&root, user_dir.as_deref());
        for bad in &scan.invalid {
            rt.shared.host_log(&format!("catalog: skipped {}: {}", bad.dir.display(), bad.reason));
        }
        let catalog = plain::from_json(&manifest::catalog_json(&scan)).map_err(|e| anyhow!("catalog: {e}"))?;

        let snapshot = if opts.fresh {
            Value::Null
        } else {
            match rt.shared.services.borrow().storage_get("app", "snapshot") {
                Ok(j) => plain::from_json(&j).unwrap_or_else(|e| {
                    rt.shared.host_log(&format!("stored snapshot ignored: {e}"));
                    Value::Null
                }),
                Err(f) => {
                    rt.shared.host_log(&format!("stored snapshot not read: {}", f.message));
                    Value::Null
                }
            }
        };
        let seed = opts.seed.unwrap_or_else(|| {
            if opts.manual_clock {
                123_456_789
            } else {
                let t = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(0);
                ((t ^ (std::process::id() as u64) << 20) % 0x7fff_ffff) as i64
            }
        }) & 0x7fff_ffff;
        let config = dict(vec![
            ("host", string(HOST_VERSION)),
            ("contract", Value::Int(CONTRACT)),
            ("stage", Value::Array(vec![Value::Int(STAGE_W as i64), Value::Int(STAGE_H as i64)])),
            ("now", Value::Int(rt.clock.now() as i64)),
            ("seed", Value::Int(seed)),
            ("services", Value::Array(granted.iter().map(|g| name(g)).collect())),
            ("catalog", catalog),
            ("snapshot", snapshot),
            ("args", Value::Dict(opts.args.iter().map(|(k, v)| (k.clone(), string(v))).collect())),
        ]);
        rt.limits(LOAD_STEPS, LOAD_TIME)?;
        rt.interp.push_value(&config).map_err(|e| anyhow!("config: {e}"))?;
        let inited = rt.interp.run_source(b"gd-init");
        rt.drain_ps_output();
        if let Err(e) = inited {
            bail!("{}", describe(&rt.interp, &e, "gd-init"));
        }
        rt.interp.clear_operands();
        rt.sync_layers();
        rt.load_ms = started.elapsed().as_secs_f64() * 1000.0;
        Ok(rt)
    }

    /// Forward what the program printed since the last call to stderr and the log.
    fn drain_ps_output(&mut self) {
        if self.interp.captured_stdout().is_empty() {
            return;
        }
        let text = String::from_utf8_lossy(self.interp.captured_stdout()).into_owned();
        self.interp.capture_stdout();
        for line in text.lines() {
            eprintln!("[ps] {line}");
            self.shared.write_file(&format!("[ps] {line}"));
        }
    }

    fn limits(&mut self, steps: u64, time: Duration) -> Result<()> {
        self.interp
            .set_limits(
                Limits::none()
                    .with_max_steps(steps)
                    .with_max_time(time)
                    .with_max_interp_memory(INTERP_MEMORY),
            )
            .map_err(|e| anyhow!("limits: {e}"))
    }

    pub fn host_log(&self, line: &str) {
        self.shared.host_log(line);
    }

    pub fn now(&self) -> u64 {
        self.clock.now()
    }

    /// Canvas size in device pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// The app called `gd.quit` (or PostScript `quit`).
    pub fn quit_requested(&self) -> bool {
        self.shared.quit.get()
    }

    pub fn chat_provider(&self) -> &'static str {
        self.shared.services.borrow().chat_provider()
    }

    /// A panic inside pscat poisons the interpreter; nothing more can run.
    pub fn poisoned(&self) -> Option<String> {
        self.interp.poisoned().map(str::to_string)
    }

    /// Run a lifecycle call with the dispatch budget; on error log it, clear
    /// the operand stack and put the dictionary stack back as it was.
    fn call(&mut self, source: &[u8], what: &str, arg: Option<&Value>) -> bool {
        let dicts = self.interp.dict_stack_len();
        if self.limits(DISPATCH_STEPS, CALL_TIME).is_err() {
            return false;
        }
        if let Some(v) = arg {
            if let Err(e) = self.interp.push_value(v) {
                self.shared.host_log(&format!("{what}: cannot pass the argument: {e}"));
                return false;
            }
        }
        let ran = self.interp.run_source(source);
        self.drain_ps_output();
        match ran {
            Ok(()) => {
                if self.interp.quit_requested() {
                    self.shared.quit.set(true);
                }
                true
            }
            Err(e) => {
                self.errors += 1;
                let text = describe(&self.interp, &e, what);
                self.shared.host_log(&text);
                self.interp.clear_operands();
                let open = self.interp.dict_stack_len();
                if open > dicts {
                    let _ = self.interp.run_source(format!("{} {{ end }} repeat", open - dicts).as_bytes());
                } else if open < dicts {
                    self.shared.host_log(&format!(
                        "{what} closed {} dictionaries it did not open; they cannot be reopened",
                        dicts - open
                    ));
                }
                false
            }
        }
    }

    /// Hand one event to `gd-dispatch`. False if an error escaped.
    pub fn dispatch(&mut self, event: &Value) -> bool {
        let t = Instant::now();
        let ok = self.call(b"gd-dispatch", "gd-dispatch", Some(event));
        self.stats.dispatch.add(t.elapsed());
        let left = self.interp.operand_count();
        if ok && left > 0 {
            if !self.warned_operands {
                self.warned_operands = true;
                self.shared.host_log(&format!(
                    "gd-dispatch left {left} operand(s) on the stack; the host clears them (reported once)"
                ));
            }
            self.interp.clear_operands();
        }
        ok
    }

    /// Deliver finished service results as `/Service` events. Returns how many.
    pub fn pump_services(&mut self) -> usize {
        let (events, notes) = {
            let mut s = self.shared.services.borrow_mut();
            (s.poll(), s.take_notes())
        };
        for n in notes {
            self.shared.host_log(&n);
        }
        for e in &events {
            self.dispatch(&ev_service(e));
        }
        events.len()
    }

    /// Wait for every worker and deliver results until nothing more happens
    /// (deterministic headless runs; requests waiting on the host clock stay pending).
    pub fn settle(&mut self) {
        for _ in 0..256 {
            self.shared.services.borrow_mut().wait_idle();
            if self.pump_services() == 0 {
                return;
            }
        }
        self.shared.host_log("services did not settle after 256 rounds of requests; continuing");
    }

    /// Dispatch `/Tick` with the current host time.
    pub fn tick(&mut self, ticks: u64) -> bool {
        let ev = ev_tick(self.clock.now(), ticks.max(1));
        self.dispatch(&ev)
    }

    fn sync_layers(&mut self) {
        let names: Vec<String> = match self.interp.lookup("gd-layers") {
            Some(Value::Array(items)) => items.iter().filter_map(|v| v.as_text().map(str::to_string)).collect(),
            _ => vec![],
        };
        if names.is_empty() && !self.warned_no_layers {
            self.warned_no_layers = true;
            self.shared.host_log("the app defines no /gd-layers (an array of names): nothing will be painted");
        }
        let same = names.len() == self.layers.len() && names.iter().zip(&self.layers).all(|(n, l)| *n == l.name);
        if same {
            return;
        }
        let mut old: Vec<Layer> = std::mem::take(&mut self.layers);
        for n in names {
            let layer = match old.iter().position(|l| l.name == n) {
                Some(i) => old.swap_remove(i),
                None => Layer {
                    name: n,
                    pixels: vec![],
                    damaged: true,
                    rows: (0, 0),
                    opaque: false,
                    failures: 0,
                    last_error: String::new(),
                    retry_at: 0,
                },
            };
            self.layers.push(layer);
        }
        self.composite_stale = true;
    }

    /// Mark every layer stale.
    pub fn damage_all(&mut self) {
        for l in &mut self.layers {
            l.damaged = true;
        }
    }

    pub fn layer_names(&self) -> Vec<String> {
        self.layers.iter().map(|l| l.name.clone()).collect()
    }

    /// Repaint the damaged layers. True if any pixels changed (a composite is due).
    pub fn paint(&mut self) -> bool {
        self.sync_layers();
        let damage: Vec<String> = std::mem::take(&mut *self.shared.damage.borrow_mut());
        for l in &mut self.layers {
            if damage.iter().any(|d| *d == l.name) {
                l.damaged = true;
            }
        }
        let now = self.clock.now();
        let mut changed = false;
        for i in 0..self.layers.len() {
            if !self.layers[i].damaged || now < self.layers[i].retry_at {
                continue;
            }
            let layer_name = self.layers[i].name.clone();
            if self.limits(PAINT_STEPS, CALL_TIME).is_err() {
                break;
            }
            let dicts = self.interp.dict_stack_len();
            let t = Instant::now();
            let result = self.interp.redraw_named("gd-paint", &[("gd-layer", Value::Name(layer_name.clone()))]);
            self.drain_ps_output();
            match result {
                Ok(()) => {
                    let canvas = self.interp.canvas_premultiplied_rgba8();
                    let layer = &mut self.layers[i];
                    layer.pixels.clear();
                    layer.pixels.extend_from_slice(canvas);
                    let (rows, opaque) = ink_rows(&layer.pixels, self.width as usize);
                    layer.rows = rows;
                    layer.opaque = opaque;
                    layer.damaged = false;
                    layer.failures = 0;
                    layer.last_error.clear();
                    // The time includes copying the canvas into the layer buffer.
                    self.stats.paint.entry(layer_name).or_default().add(t.elapsed());
                    changed = true;
                }
                Err(e) => {
                    self.stats.paint.entry(layer_name.clone()).or_default().add(t.elapsed());
                    self.errors += 1;
                    let text = describe(&self.interp, &e, &format!("gd-paint of /{layer_name}"));
                    self.interp.clear_operands();
                    if self.interp.dict_stack_len() != dicts {
                        self.shared.host_log("gd-paint left the dictionary stack changed");
                    }
                    // Failures are counted per layer: another layer that paints
                    // fine every tick must not hide a layer that never does.
                    let layer = &mut self.layers[i];
                    layer.failures += 1;
                    let log = layer.failures <= 3 || text != layer.last_error;
                    layer.last_error = text.clone();
                    if layer.failures >= 3 {
                        layer.retry_at = now + 1000;
                    }
                    if log {
                        self.shared.host_log(&text);
                    }
                }
            }
        }
        // The error screen is up while any layer has failed three times running.
        let failing = self.layers.iter().find(|l| l.failures >= 3).map(|l| l.last_error.clone());
        match (failing, self.error_screen.is_some()) {
            (Some(text), false) => {
                self.shared.host_log(
                    "three consecutive paint failures: showing the host error screen (the app stays loaded, retrying every second)",
                );
                self.error_screen = Some(self.render_error_screen(&text));
                changed = true;
            }
            (None, true) => {
                self.error_screen = None;
                self.shared.host_log("painting works again: leaving the host error screen");
                changed = true;
            }
            _ => {}
        }
        if changed {
            self.composite_stale = true;
        }
        std::mem::take(&mut self.composite_stale)
    }

    /// True while the host error screen is up.
    pub fn showing_error_screen(&self) -> bool {
        self.error_screen.is_some()
    }

    fn render_error_screen(&self, error: &str) -> Vec<u8> {
        let fallback = || {
            let mut px = vec![0u8; (self.width * self.height * 4) as usize];
            for p in px.chunks_exact_mut(4) {
                p.copy_from_slice(&[96, 24, 24, 255]);
            }
            px
        };
        let Some(mut small) = Interp::with_page_scaled(STAGE_W, STAGE_H, self.scale) else { return fallback() };
        let _ = small.set_read_roots::<&str>(&[]);
        let _ = small.set_limits(Limits::none().with_max_steps(5_000_000).with_max_time(Duration::from_secs(2)));
        let mut lines = vec![];
        for line in error.lines().take(12) {
            let clean: String = line
                .chars()
                .filter(|c| c.is_ascii() && !c.is_ascii_control())
                .take(110)
                .collect();
            lines.push(Value::String(clean.into_bytes()));
        }
        let _ = small.define_value("lines", &Value::Array(lines));
        let program = "
            0.13 0.07 0.08 setrgbcolor 0 0 1280 800 rectfill
            0.75 0.2 0.2 setrgbcolor 60 690 1160 3 rectfill
            1 1 1 setrgbcolor /Helvetica-Bold findfont 30 scalefont setfont
            60 715 moveto (GamingDen could not paint the application) show
            0.85 0.85 0.85 setrgbcolor /Helvetica findfont 17 scalefont setfont
            60 655 moveto (The host is still running and the app is still loaded. It retries once a second.) show
            /Courier findfont 14 scalefont setfont 0.95 0.8 0.6 setrgbcolor
            /y 610 def lines { 60 y moveto show /y y 22 sub def } forall
        ";
        match small.run_str(program) {
            Ok(()) => small.canvas_premultiplied_rgba8().to_vec(),
            Err(_) => fallback(),
        }
    }

    /// Composite the layers back to front over black and return opaque RGBA.
    pub fn composite(&mut self) -> &[u8] {
        let t = Instant::now();
        if let Some(screen) = &self.error_screen {
            self.composite.copy_from_slice(screen);
        } else {
            let stride = self.width as usize * 4;
            let full = self.composite.len();
            // Nothing under the topmost opaque layer shows: start there.
            let first = self
                .layers
                .iter()
                .rposition(|l| l.opaque && l.pixels.len() == full)
                .unwrap_or(usize::MAX);
            if first == usize::MAX {
                for p in self.composite.chunks_exact_mut(4) {
                    p.copy_from_slice(&[0, 0, 0, 255]);
                }
            }
            for (i, layer) in self.layers.iter().enumerate() {
                if layer.pixels.len() != full || (first != usize::MAX && i < first) {
                    continue;
                }
                if i == first {
                    self.composite.copy_from_slice(&layer.pixels);
                    continue;
                }
                let (r0, r1) = layer.rows;
                let range = r0 * stride..r1 * stride;
                over(&mut self.composite[range.clone()], &layer.pixels[range]);
            }
        }
        self.stats.composite.add(t.elapsed());
        self.stats.frames += 1;
        &self.composite
    }

    /// The last composite (opaque RGBA).
    pub fn frame(&self) -> &[u8] {
        &self.composite
    }

    /// The composite's colour at a stage point (y up), for tests.
    pub fn probe(&self, x: f64, y: f64) -> Option<[u8; 3]> {
        let px = (x * self.scale as f64).floor();
        let py = ((crate::STAGE_H as f64 - y) * self.scale as f64).floor();
        if px < 0.0 || py < 0.0 || px >= self.width as f64 || py >= self.height as f64 {
            return None;
        }
        let i = (py as usize * self.width as usize + px as usize) * 4;
        Some([self.composite[i], self.composite[i + 1], self.composite[i + 2]])
    }

    /// Write the last composite as a PNG.
    pub fn save_png(&self, path: &std::path::Path) -> Result<()> {
        let page = pscat::Page::from_premultiplied_rgba8(self.width, self.height, self.composite.clone())
            .ok_or_else(|| anyhow!("cannot make a page of {}x{}", self.width, self.height))?;
        page.save_png(path).with_context(|| format!("writing {}", path.display()))
    }

    /// `gd-save`, then store the snapshot under storage ns `app`, key `snapshot`.
    pub fn save_snapshot(&mut self) -> Result<bool> {
        if self.interp.lookup("gd-save").is_none() {
            return Ok(false);
        }
        if !self.call(b"gd-save", "gd-save", None) {
            bail!("gd-save failed");
        }
        let value = self.interp.pop_value().map_err(|e| anyhow!("gd-save left nothing on the stack ({e})"))?;
        self.interp.clear_operands();
        if !matches!(value, Value::Dict(_)) {
            self.errors += 1;
            bail!("gd-save must return a dict");
        }
        let json = plain::to_json(&value).map_err(|e| {
            self.errors += 1;
            anyhow!("the snapshot is not plain data: {e}")
        })?;
        plain::encode_json(&json).map_err(|e| anyhow!("snapshot: {e}"))?;
        self.shared
            .services
            .borrow()
            .storage_put("app", "snapshot", json)
            .map_err(|f| anyhow!("storing the snapshot: {}", f.message))?;
        Ok(true)
    }

    /// `gd-unload`, then stop the services (pending storage writes finish first).
    pub fn shutdown(&mut self) {
        if self.interp.poisoned().is_none() && self.interp.lookup("gd-unload").is_some() {
            self.call(b"gd-unload", "gd-unload", None);
            self.interp.clear_operands();
        }
        self.shared.services.borrow_mut().shutdown();
    }

    /// Host time for whole tick `n` (30 Hz).
    pub fn tick_time(n: u64) -> u64 {
        n * 1000 / TICK_HZ
    }
}

fn register_operators(interp: &mut Interp, shared: &Rc<Shared>) -> Result<()> {
    let s = shared.clone();
    interp
        .register_operator("gd.request", move |i| {
            let v = i.pop_value()?;
            let refuse = |e: plain::PlainError| match e {
                plain::PlainError::Depth | plain::PlainError::Size(_) => PsError::Limitcheck,
                _ => PsError::Typecheck,
            };
            let j = plain::to_json(&v).map_err(refuse)?;
            plain::encode_json(&j).map_err(refuse)?; // the 4 MiB limit
            let id = s.services.borrow_mut().request(&j).map_err(|r| match r {
                Refusal::Denied => PsError::InvalidAccess,
                Refusal::Busy => PsError::Limitcheck,
                Refusal::Malformed => PsError::Typecheck,
            })?;
            i.push_int(id as i64);
            Ok(())
        })
        .map_err(|e| anyhow!("{e}"))?;
    let s = shared.clone();
    interp
        .register_operator("gd.cancel", move |i| {
            let id = i.pop_int()?;
            if id > 0 {
                s.services.borrow_mut().cancel(id as u64);
            }
            Ok(())
        })
        .map_err(|e| anyhow!("{e}"))?;
    let s = shared.clone();
    interp
        .register_operator("gd.damage", move |i| {
            let v = i.pop_value()?;
            let layer = v.as_text().ok_or(PsError::Typecheck)?.to_string();
            let mut d = s.damage.borrow_mut();
            if !d.contains(&layer) {
                d.push(layer);
            }
            Ok(())
        })
        .map_err(|e| anyhow!("{e}"))?;
    let s = shared.clone();
    interp
        .register_operator("gd.log", move |i| {
            let v = i.pop_value()?;
            let line = match &v {
                Value::String(bytes) => String::from_utf8_lossy(bytes).into_owned(),
                Value::Name(n) => n.clone(),
                _ => return Err(PsError::Typecheck),
            };
            for part in line.lines() {
                s.app_log(part);
            }
            Ok(())
        })
        .map_err(|e| anyhow!("{e}"))?;
    let s = shared.clone();
    interp
        .register_operator("gd.quit", move |_| {
            s.quit.set(true);
            Ok(())
        })
        .map_err(|e| anyhow!("{e}"))?;
    Ok(())
}

/// The rows of a premultiplied RGBA buffer that hold any ink, and whether every pixel is opaque.
fn ink_rows(pixels: &[u8], width: usize) -> ((usize, usize), bool) {
    let stride = width * 4;
    let (mut first, mut last, mut opaque) = (usize::MAX, 0usize, true);
    for (y, row) in pixels.chunks_exact(stride).enumerate() {
        let (mut any, mut all) = (0u8, 255u8);
        for px in row.chunks_exact(4) {
            any |= px[3];
            all &= px[3];
        }
        if any != 0 {
            first = first.min(y);
            last = y + 1;
        }
        opaque &= all == 255;
    }
    if first == usize::MAX { ((0, 0), false) } else { ((first, last), opaque) }
}

/// Premultiplied source over an opaque destination.
fn over(dst: &mut [u8], src: &[u8]) {
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        let a = s[3] as u32;
        if a == 0 {
            continue;
        }
        if a == 255 {
            d.copy_from_slice(s);
            continue;
        }
        let inv = 255 - a;
        d[0] = (s[0] as u32 + (d[0] as u32 * inv + 127) / 255).min(255) as u8;
        d[1] = (s[1] as u32 + (d[1] as u32 * inv + 127) / 255).min(255) as u8;
        d[2] = (s[2] as u32 + (d[2] as u32 * inv + 127) / 255).min(255) as u8;
        d[3] = 255;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn over_blends_premultiplied() {
        let mut dst = [100, 100, 100, 255, 10, 20, 30, 255, 9, 9, 9, 255];
        let src = [0, 0, 0, 0, 200, 0, 0, 255, 100, 0, 0, 128];
        over(&mut dst, &src);
        assert_eq!(&dst[0..4], &[100, 100, 100, 255]);
        assert_eq!(&dst[4..8], &[200, 0, 0, 255]);
        assert_eq!(&dst[8..12], &[104, 4, 4, 255]);
    }

    #[test]
    fn ink_rows_finds_the_painted_band() {
        let mut px = vec![0u8; 4 * 4 * 5];
        px[4 * 4 * 2 + 3] = 9; // row 2
        px[4 * 4 * 3 + 7] = 255; // row 3
        assert_eq!(ink_rows(&px, 4), ((2, 4), false));
        assert_eq!(ink_rows(&vec![0u8; 64], 4), ((0, 0), false));
        assert_eq!(ink_rows(&vec![255u8; 64], 4), ((0, 4), true));
    }

    #[test]
    fn script_events_become_event_dicts() {
        let e = ev_from_json(&serde_json::json!({"Name": "Down", "X": 10, "Y": 20.5})).unwrap();
        assert_eq!(e.get("Name").and_then(Value::as_text), Some("Down"));
        assert!(matches!(e.get("Name"), Some(Value::Name(_))));
        assert_eq!(e.get("Button").and_then(Value::as_i64), Some(0));
        let e = ev_from_json(&serde_json::json!({"Name": "Key", "Key": "Char", "Char": "a", "Mods": ["shift"]})).unwrap();
        assert!(matches!(e.get("Key"), Some(Value::Name(n)) if n == "Char"));
        assert!(matches!(e.get("Char"), Some(Value::String(_))));
        assert!(matches!(e.get("Mods"), Some(Value::Array(a)) if matches!(&a[0], Value::Name(n) if n == "shift")));
        assert!(ev_from_json(&serde_json::json!({"X": 1})).is_err());
        assert!(ev_from_json(&serde_json::json!({"Name": "Move", "X": 1})).is_err());
    }
}
