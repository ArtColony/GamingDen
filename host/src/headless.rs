//! Drivers without a window: `script`, `shot`, `bench`. Time advances only
//! by ticks, so a run is deterministic.

use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result, anyhow};
use serde_json::Value as Json;

use crate::runtime::{Runtime, ev_from_json};

pub struct Driver<'a> {
    pub rt: &'a mut Runtime,
    /// Whole ticks since the start.
    pub ticks: u64,
    /// Paint damaged layers after every tick.
    pub paint: bool,
    /// Mark every layer damaged before each paint (bench worst case).
    pub full: bool,
}

impl<'a> Driver<'a> {
    pub fn new(rt: &'a mut Runtime) -> Driver<'a> {
        Driver { rt, ticks: 0, paint: false, full: false }
    }

    /// Advance host time by `n` ticks and dispatch one `/Tick`. Service
    /// results that are ready, and timers that fall due, are delivered first.
    pub fn tick(&mut self, n: u64) {
        let n = n.max(1);
        self.rt.settle();
        self.ticks += n;
        self.rt.clock.set(Runtime::tick_time(self.ticks));
        self.rt.settle();
        self.rt.tick(n);
        if self.paint {
            if self.full {
                self.rt.damage_all();
            }
            if self.rt.paint() {
                self.rt.composite();
            }
        }
    }

    /// Feed an `events.jsonl` file. Stops early if the app asks to quit.
    pub fn run_script(&mut self, path: &Path) -> Result<()> {
        let text = std::fs::read_to_string(path).with_context(|| format!("script {}", path.display()))?;
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
                continue;
            }
            let at = || format!("{}:{}", path.display(), n + 1);
            let j: Json = serde_json::from_str(line).map_err(|e| anyhow!("{}: {e}", at()))?;
            if j.get("Name").and_then(crate::plain::text) == Some("Tick") {
                let ticks = j.get("ticks").and_then(Json::as_u64).unwrap_or(1);
                self.tick(ticks);
            } else {
                let ev = ev_from_json(&j).map_err(|e| anyhow!("{}: {e}", at()))?;
                self.rt.dispatch(&ev);
            }
            if let Some(p) = self.rt.poisoned() {
                return Err(anyhow!("the interpreter panicked: {p}"));
            }
            if self.rt.quit_requested() {
                break;
            }
        }
        self.rt.settle();
        Ok(())
    }
}

/// `gdhost bench`: N ticks with painting, then the numbers.
pub fn bench(rt: &mut Runtime, script: Option<&Path>, ticks: u64, full: bool) -> Result<String> {
    let mut d = Driver::new(rt);
    d.paint = true;
    if let Some(s) = script {
        d.run_script(s)?;
    }
    // The first paint of every layer is start-up cost: keep it out of the steady numbers.
    d.tick(1);
    let first = d.rt.stats.clone();
    d.rt.stats = Default::default();
    d.full = full;
    let started = Instant::now();
    for _ in 0..ticks {
        d.tick(1);
        if d.rt.quit_requested() {
            break;
        }
    }
    let wall = started.elapsed().as_secs_f64() * 1000.0;
    let (w, h) = d.rt.size();
    let mut out = String::new();
    out.push_str(&format!(
        "bench: {ticks} ticks at {w}x{h} px{}, load {:.1} ms, {:.3} ms per tick wall\n",
        if full { " (every layer repainted every tick)" } else { "" },
        d.rt.load_ms,
        wall / ticks.max(1) as f64
    ));
    out.push_str(&format!("first frame: {}\n", first.report()));
    out.push_str(&format!("steady: {}\n", d.rt.stats.report()));
    out.push_str(&format!("errors: {}", d.rt.errors));
    Ok(out)
}
