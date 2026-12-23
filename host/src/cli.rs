//! Command line: `run`, `shot`, `script`, `bench`, `catalog`, `memory`.

use std::path::PathBuf;

use anyhow::{Context, Result, anyhow, bail};
use serde_json::Value as Json;

use crate::headless::{self, Driver};
use crate::manifest;
use crate::plain;
use crate::runtime::{Options, Runtime};
use crate::store::{Adapter, Store};

pub const USAGE: &str = "\
gdhost: the native host for GamingDen (docs/contracts/runtime.md)

  gdhost run [--root DIR] [--data DIR] [--set k=v]... [--fresh] [--print-fps] [--scale S]
  gdhost shot --out a.png [--script events.jsonl] [--ticks N] [--scale S] [--probe X,Y]...
  gdhost script events.jsonl [--save-at-end] [--paint]
  gdhost bench --ticks N [--script events.jsonl] [--scale S] [--full]
  gdhost catalog [--invalid] [terms...]
  gdhost memory list   [--owner O] [--kind K]
  gdhost memory export [--owner O] [--out FILE]
  gdhost memory forget (--id N | --owner O)
  gdhost memory edit ID [--text T] [--importance X] [--subject S] [--kind K]

Common options: --root DIR (default .), --data DIR, --set k=v, --fresh, --seed N,
--live-services (headless modes: real providers instead of the fakes),
--deny SERVICE, --grant debug.
Headless modes persist nothing unless --data is given.";

#[derive(Default)]
struct Args {
    positional: Vec<String>,
    root: Option<PathBuf>,
    data: Option<PathBuf>,
    set: Vec<(String, String)>,
    fresh: bool,
    live: bool,
    seed: Option<i64>,
    scale: Option<f32>,
    deny: Vec<String>,
    grant: Vec<String>,
    out: Option<PathBuf>,
    script: Option<PathBuf>,
    ticks: Option<u64>,
    save_at_end: bool,
    paint: bool,
    full: bool,
    print_fps: bool,
    quit_after: Option<u64>,
    invalid: bool,
    owner: Option<String>,
    kind: Option<String>,
    id: Option<i64>,
    text: Option<String>,
    importance: Option<f64>,
    subject: Option<String>,
    probe: Vec<(f64, f64)>,
}

fn parse(argv: &[String]) -> Result<Args> {
    let mut a = Args::default();
    let mut it = argv.iter();
    while let Some(arg) = it.next() {
        let mut value = |flag: &str| -> Result<String> {
            it.next().cloned().ok_or_else(|| anyhow!("{flag} needs a value"))
        };
        match arg.as_str() {
            "--root" => a.root = Some(value("--root")?.into()),
            "--data" => a.data = Some(value("--data")?.into()),
            "--set" => {
                let kv = value("--set")?;
                let (k, v) = kv.split_once('=').ok_or_else(|| anyhow!("--set needs key=value"))?;
                a.set.push((k.to_string(), v.to_string()));
            }
            "--fresh" => a.fresh = true,
            "--live-services" => a.live = true,
            "--seed" => a.seed = Some(value("--seed")?.parse().context("--seed")?),
            "--scale" => a.scale = Some(value("--scale")?.parse().context("--scale")?),
            "--deny" => a.deny.push(value("--deny")?),
            "--grant" => a.grant.push(value("--grant")?),
            "--out" => a.out = Some(value("--out")?.into()),
            "--script" => a.script = Some(value("--script")?.into()),
            "--ticks" => a.ticks = Some(value("--ticks")?.parse().context("--ticks")?),
            "--save-at-end" => a.save_at_end = true,
            "--paint" => a.paint = true,
            "--full" => a.full = true,
            "--print-fps" => a.print_fps = true,
            "--quit-after" => a.quit_after = Some(value("--quit-after")?.parse().context("--quit-after")?),
            "--invalid" => a.invalid = true,
            "--owner" => a.owner = Some(value("--owner")?),
            "--kind" => a.kind = Some(value("--kind")?),
            "--id" => a.id = Some(value("--id")?.parse().context("--id")?),
            "--text" => a.text = Some(value("--text")?),
            "--importance" => a.importance = Some(value("--importance")?.parse().context("--importance")?),
            "--subject" => a.subject = Some(value("--subject")?),
            "--probe" => {
                let p = value("--probe")?;
                let xy = p.split_once(',').and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?)));
                a.probe.push(xy.ok_or_else(|| anyhow!("--probe needs X,Y in stage units"))?);
            }
            flag if flag.starts_with("--") => bail!("unknown option {flag}"),
            _ => a.positional.push(arg.clone()),
        }
    }
    Ok(a)
}

/// `~/Library/Application Support/GamingDen`, or `GAMINGDEN_DATA`.
pub fn default_data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("GAMINGDEN_DATA").filter(|d| !d.is_empty()) {
        return d.into();
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join("Library/Application Support/GamingDen")
}

fn absolute(p: PathBuf) -> PathBuf {
    if p.is_absolute() { p } else { std::env::current_dir().map(|c| c.join(&p)).unwrap_or(p) }
}

fn options(a: &Args, headless: bool) -> Options {
    let mut o = Options::new(absolute(a.root.clone().unwrap_or_else(|| PathBuf::from("."))));
    o.data_dir = match (&a.data, headless) {
        (Some(d), _) => Some(absolute(d.clone())),
        (None, false) => Some(default_data_dir()),
        (None, true) => None,
    };
    o.args = a.set.clone();
    o.fresh = a.fresh;
    o.live = !headless || a.live;
    o.manual_clock = headless;
    o.scale = a.scale.unwrap_or(1.0);
    o.seed = a.seed;
    o.deny = a.deny.clone();
    o.grant = a.grant.clone();
    o
}

/// Entry point; returns the process exit code.
pub fn main() -> i32 {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let Some(mode) = argv.first().cloned() else {
        eprintln!("{USAGE}");
        return 2;
    };
    if matches!(mode.as_str(), "-h" | "--help" | "help") {
        println!("{USAGE}");
        return 0;
    }
    if matches!(mode.as_str(), "-V" | "--version") {
        println!("{} (contract {}, pscat {})", crate::HOST_VERSION, crate::CONTRACT, crate::PSCAT_VERSION);
        return 0;
    }
    let result = parse(&argv[1..]).and_then(|a| match mode.as_str() {
        "run" => run(a),
        "shot" => shot(a),
        "script" => script(a),
        "bench" => bench(a),
        "catalog" => catalog(a),
        "memory" => memory(a),
        other => bail!("unknown mode '{other}'\n\n{USAGE}"),
    });
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("gdhost: {e:#}");
            1
        }
    }
}

fn run(a: Args) -> Result<i32> {
    let mut o = options(&a, false);
    let stats = a.print_fps || std::env::var("GAMINGDEN_STATS").is_ok_and(|v| v == "1");
    // In a window the scale comes from the display unless --scale fixes it.
    o.scale = a.scale.unwrap_or(0.0);
    crate::window::run(o, stats, a.quit_after)
}

fn finish(rt: &mut Runtime, save: bool) {
    if save {
        match rt.save_snapshot() {
            Ok(true) => {}
            Ok(false) => rt.host_log("the app has no gd-save: nothing saved"),
            Err(e) => rt.host_log(&format!("snapshot not saved: {e:#}")),
        }
    }
    rt.shutdown();
}

fn script(a: Args) -> Result<i32> {
    let path = a
        .positional
        .first()
        .map(PathBuf::from)
        .or_else(|| a.script.clone())
        .map(absolute)
        .ok_or_else(|| anyhow!("script needs an events.jsonl file"))?;
    let mut o = options(&a, true);
    o.log_to_stdout = true;
    let mut rt = Runtime::load(&o)?;
    let mut d = Driver::new(&mut rt);
    d.paint = a.paint;
    let ran = d.run_script(&path);
    if a.paint {
        rt.host_log(&format!("stats: {}", rt.stats.report()));
    }
    let quit = rt.quit_requested();
    finish(&mut rt, a.save_at_end || quit);
    ran?;
    Ok(if rt.errors == 0 { 0 } else { 1 })
}

fn shot(a: Args) -> Result<i32> {
    let out = absolute(a.out.clone().ok_or_else(|| anyhow!("shot needs --out FILE.png"))?);
    let script = a.script.clone().map(absolute);
    let o = options(&a, true);
    let mut rt = Runtime::load(&o)?;
    let mut d = Driver::new(&mut rt);
    let ran = match &script {
        Some(s) => d.run_script(s),
        None => Ok(()),
    };
    if ran.is_ok() {
        for _ in 0..a.ticks.unwrap_or(1) {
            d.tick(1);
        }
        d.rt.settle();
    }
    rt.damage_all();
    rt.paint();
    rt.composite();
    let saved = rt.save_png(&out);
    for (x, y) in &a.probe {
        match rt.probe(*x, *y) {
            Some([r, g, b]) => println!("probe {x} {y} -> {r} {g} {b}"),
            None => println!("probe {x} {y} -> outside"),
        }
    }
    finish(&mut rt, false);
    ran?;
    saved?;
    Ok(if rt.errors == 0 { 0 } else { 1 })
}

fn bench(a: Args) -> Result<i32> {
    let script = a.script.clone().map(absolute);
    let mut o = options(&a, true);
    o.scale = a.scale.unwrap_or(2.0);
    let mut rt = Runtime::load(&o)?;
    let report = headless::bench(&mut rt, script.as_deref(), a.ticks.unwrap_or(300), a.full);
    finish(&mut rt, false);
    println!("{}", report?);
    Ok(if rt.errors == 0 { 0 } else { 1 })
}

fn catalog(a: Args) -> Result<i32> {
    let root = absolute(a.root.clone().unwrap_or_else(|| PathBuf::from(".")));
    let user = a.data.clone().map(absolute).unwrap_or_else(default_data_dir).join("packages");
    let scan = manifest::scan(&root, user.is_dir().then_some(user.as_path()));
    if a.invalid {
        for bad in &scan.invalid {
            println!("{}\t{}", bad.dir.display(), bad.reason);
        }
        return Ok(0);
    }
    for bad in &scan.invalid {
        eprintln!("[gdhost] catalog: skipped {}: {}", bad.dir.display(), bad.reason);
    }
    for p in scan.packages.iter().filter(|p| p.matches(&a.positional)) {
        println!("{}\t{}\t{}\t{}\t{}", p.id, p.kind, p.version, p.name, p.summary);
    }
    Ok(0)
}

fn show(v: Option<&Json>) -> String {
    match v {
        None | Some(Json::Null) => String::new(),
        Some(j) => plain::text(j).map(str::to_string).unwrap_or_else(|| j.to_string()),
    }
}

fn memory(a: Args) -> Result<i32> {
    let data = a.data.clone().map(absolute).unwrap_or_else(default_data_dir);
    let db = data.join("gamingden.db");
    let op = a.positional.first().map(String::as_str).unwrap_or("");
    if !matches!(op, "list" | "export" | "forget" | "edit") {
        bail!("memory needs list, export, forget or edit\n\n{USAGE}");
    }
    if !db.is_file() {
        bail!("no database at {} (run the app first, or pass --data DIR)", db.display());
    }
    let store = Store::open(&db).map_err(|e| anyhow!("{}: {e}", db.display()))?;
    match op {
        "list" => {
            let rows = store.list(a.owner.as_deref(), a.kind.as_deref()).map_err(|e| anyhow!("{e}"))?;
            println!("id\towner\tkind\timportance\tcreated\tsubject\ttext");
            for r in &rows {
                println!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    show(r.get("id")),
                    show(r.get("owner")),
                    show(r.get("kind")),
                    show(r.get("importance")),
                    show(r.get("created")),
                    show(r.get("subject")),
                    show(r.get("text")).replace(['\n', '\t'], " ")
                );
            }
            eprintln!("{} memories", rows.len());
        }
        "export" => {
            let rows = store.list(a.owner.as_deref(), a.kind.as_deref()).map_err(|e| anyhow!("{e}"))?;
            let text = serde_json::to_string_pretty(&Json::Array(rows))?;
            match &a.out {
                Some(path) => std::fs::write(path, text + "\n").with_context(|| path.display().to_string())?,
                None => println!("{text}"),
            }
        }
        "forget" => {
            let id = a.id.or_else(|| a.positional.get(1).and_then(|p| p.parse().ok()));
            let n = match (id, &a.owner) {
                (Some(id), owner) => store.forget_id(id, owner.as_deref()),
                (None, Some(owner)) => store.forget_owner(owner),
                (None, None) => bail!("memory forget needs --id N or --owner O"),
            }
            .map_err(|e| anyhow!("{e}"))?;
            println!("forgot {n}");
        }
        _ => {
            let id = a
                .id
                .or_else(|| a.positional.get(1).and_then(|p| p.parse().ok()))
                .ok_or_else(|| anyhow!("memory edit needs an id"))?;
            if a.text.is_none() && a.importance.is_none() && a.subject.is_none() && a.kind.is_none() {
                bail!("memory edit needs at least one of --text, --importance, --subject, --kind");
            }
            let found = store
                .edit(id, a.text.as_deref(), a.importance, a.subject.as_deref(), a.kind.as_deref())
                .map_err(|e| anyhow!("{e}"))?;
            if !found {
                bail!("no memory with id {id}");
            }
            println!("{}", serde_json::to_string_pretty(&store.get_memory(id).map_err(|e| anyhow!("{e}"))?)?);
        }
    }
    Ok(0)
}
