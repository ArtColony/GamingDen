//! Asynchronous services behind `gd.request` (contract section 5).
//!
//! The manager lives on the main thread. Storage, memory, catalog and clock
//! run in request order on one database worker; inference, speech, audio and
//! the debug service get a thread per request (at most 32 are ever in flight).
//! Workers answer over a channel; `poll` turns answers, timeouts, timers and
//! cancellations into `/Service` events.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

use crate::inference::{self, ChatProvider, ChatRequest};
use crate::manifest;
use crate::plain;
use crate::proc::{self, Clock, Fail, Token};
use crate::speech::{self, SpeakRequest};
use crate::store::{self, Adapter, Recall, Store, StoreError};

/// Requests in flight before `gd.request` raises `limitcheck`.
pub const MAX_IN_FLIGHT: usize = 32;
pub const DEFAULT_TIMEOUT_MS: u64 = 30_000;
/// The services of the contract, in `/services` order.
pub const SERVICES: [&str; 7] = ["storage", "memory", "inference", "speech", "audio", "catalog", "clock"];

/// What every worker can see.
pub struct Ctx {
    pub root: PathBuf,
    pub user_dir: Option<PathBuf>,
    /// `None`: a private in-memory database (headless runs without `--data`).
    pub db_path: Option<PathBuf>,
    /// Real providers, audio and wall clock; false gives the deterministic fakes.
    pub live: bool,
    pub clock: Arc<Clock>,
    pub chat: Option<Arc<dyn ChatProvider>>,
    /// Prefixes of the memory owners the session may name (social contract section 5); `""` is every owner.
    pub memory_owners: Vec<String>,
    notes: Sender<String>,
}

impl Ctx {
    /// A host diagnostic from a worker thread (printed by the main loop).
    pub fn note(&self, line: &str) {
        let _ = self.notes.send(line.to_string());
    }
}

/// Worker to manager.
pub enum Msg {
    /// A result part. `last` ends the request. `extend_ms` moves the deadline
    /// of a stream that has started (speech playback).
    Part { id: u64, payload: Json, last: bool, extend_ms: Option<u64> },
    Fail { id: u64, fail: Fail },
    /// Deliver `payload` as the last part once the host clock has advanced by `after_ms`.
    Timer { id: u64, after_ms: u64, payload: Json },
}

/// One `/Service` event.
#[derive(Debug, Clone, PartialEq)]
pub struct ServiceEvent {
    pub id: u64,
    pub result: Result<Json, Fail>,
    pub last: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The service is not in the granted list: `invalidaccess`.
    Denied,
    /// Too many requests in flight: `limitcheck`.
    Busy,
    /// Not a request dict (`/service` and `/op` are required): `typecheck`.
    Malformed,
}

struct Flight {
    token: Arc<Token>,
    deadline: Option<Instant>,
    /// A worker thread still owes an answer (as opposed to a pending timer).
    working: bool,
}

struct Timer {
    due: u64,
    id: u64,
    payload: Json,
}

enum Reply {
    Event(u64),
    Sync(Sender<Result<Json, Fail>>),
}

struct Job {
    service: String,
    op: String,
    payload: Json,
    token: Arc<Token>,
    reply: Reply,
}

pub struct Services {
    ctx: Arc<Ctx>,
    granted: Vec<String>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    notes: Receiver<String>,
    db_tx: Option<Sender<Job>>,
    db_thread: Option<JoinHandle<()>>,
    flights: HashMap<u64, Flight>,
    timers: Vec<Timer>,
    ready: VecDeque<ServiceEvent>,
    speaking: HashMap<String, u64>,
    listening: Option<u64>,
    next_id: u64,
}

pub struct Config {
    pub root: PathBuf,
    pub user_dir: Option<PathBuf>,
    pub db_path: Option<PathBuf>,
    pub live: bool,
    pub clock: Arc<Clock>,
    pub granted: Vec<String>,
}

impl Services {
    pub fn new(cfg: Config) -> Services {
        let (tx, rx) = channel();
        let (note_tx, notes) = channel();
        let ctx = Arc::new(Ctx {
            root: cfg.root,
            user_dir: cfg.user_dir,
            db_path: cfg.db_path,
            live: cfg.live,
            clock: cfg.clock,
            chat: inference::select(cfg.live),
            // One application, one principal: every owner.
            memory_owners: vec![String::new()],
            notes: note_tx,
        });
        let (db_tx, db_rx) = channel::<Job>();
        let (worker_ctx, worker_tx) = (ctx.clone(), tx.clone());
        let db_thread = std::thread::Builder::new()
            .name("gd-db".into())
            .spawn(move || db_worker(db_rx, worker_tx, worker_ctx))
            .ok();
        Services {
            ctx,
            granted: cfg.granted,
            tx,
            rx,
            notes,
            db_tx: Some(db_tx),
            db_thread,
            flights: HashMap::new(),
            timers: vec![],
            ready: VecDeque::new(),
            speaking: HashMap::new(),
            listening: None,
            next_id: 0,
        }
    }

    pub fn granted(&self) -> &[String] {
        &self.granted
    }

    pub fn in_flight(&self) -> usize {
        self.flights.len()
    }

    /// The name of the inference adapter in use, or `none`.
    pub fn chat_provider(&self) -> &'static str {
        self.ctx.chat.as_ref().map(|c| c.name()).unwrap_or("none")
    }

    /// Diagnostics workers left for the host log.
    pub fn take_notes(&mut self) -> Vec<String> {
        self.notes.try_iter().collect()
    }

    /// Start a request (`gd.request`). `req` is the request dict as mapped JSON.
    pub fn request(&mut self, req: &Json) -> Result<u64, Refusal> {
        let service = plain::field(req, "service").ok_or(Refusal::Malformed)?.to_string();
        let op = plain::field(req, "op").ok_or(Refusal::Malformed)?.to_string();
        if !self.granted.iter().any(|g| *g == service) {
            return Err(Refusal::Denied);
        }
        if self.flights.len() >= MAX_IN_FLIGHT {
            return Err(Refusal::Busy);
        }
        let payload = match req.get("payload") {
            None | Some(Json::Null) => json!({}),
            Some(p) => p.clone(),
        };
        let timeout = req
            .get("timeout")
            .and_then(Json::as_f64)
            .map(|t| t.clamp(1.0, 600_000.0) as u64)
            .unwrap_or(DEFAULT_TIMEOUT_MS);
        self.next_id += 1;
        let id = self.next_id;
        let token = Arc::new(Token::new());
        let deadline = Instant::now() + Duration::from_millis(timeout);
        match self.start(id, &service, &op, payload, &token, deadline) {
            Ok(working) => {
                // A request that only waits on the host clock (silent speech) has no deadline.
                self.flights.insert(id, Flight { token, deadline: working.then_some(deadline), working });
            }
            Err(Start::Now(result)) => self.ready.push_back(ServiceEvent { id, result, last: true }),
        }
        Ok(id)
    }

    fn start(
        &mut self,
        id: u64,
        service: &str,
        op: &str,
        payload: Json,
        token: &Arc<Token>,
        deadline: Instant,
    ) -> Result<bool, Start> {
        let unknown = || Start::Now(Err(Fail::invalid(format!("service '{service}' has no op '{op}'"))));
        match (service, op) {
            ("storage", "put" | "get" | "append" | "read")
            | ("memory", "remember" | "recall" | "forget" | "list" | "export")
            | ("catalog", "rescan")
            | ("clock", "wall") => {
                let job = Job {
                    service: service.into(),
                    op: op.into(),
                    payload,
                    token: token.clone(),
                    reply: Reply::Event(id),
                };
                match self.db_tx.as_ref().map(|tx| tx.send(job)) {
                    Some(Ok(())) => Ok(true),
                    _ => Err(Start::Now(Err(Fail::unavailable("the storage worker is not running")))),
                }
            }
            ("inference", "chat") => {
                let req = ChatRequest::from_payload(&payload).map_err(|f| Start::Now(Err(f)))?;
                let Some(provider) = self.ctx.chat.clone() else {
                    return Err(Start::Now(Err(Fail::unavailable(
                        "no inference provider configured (see GAMINGDEN_LLM)",
                    ))));
                };
                let (tx, token) = (self.tx.clone(), token.clone());
                self.spawn(id, "gd-chat", move || {
                    let msg = match provider.chat(&req, &token, deadline) {
                        Ok(reply) => Msg::Part {
                            id,
                            payload: inference::reply_payload(&reply, provider.name()),
                            last: true,
                            extend_ms: None,
                        },
                        Err(fail) => Msg::Fail { id, fail },
                    };
                    let _ = tx.send(msg);
                })
            }
            ("speech", "speak") => {
                let req = SpeakRequest::from_payload(&payload).map_err(|f| Start::Now(Err(f)))?;
                // One utterance per actor: a new one ends the one before it.
                if let Some(prev) = self.speaking.remove(&req.actor) {
                    self.stop_speech(prev);
                }
                self.speaking.insert(req.actor.clone(), id);
                if !self.ctx.live || req.engine == "none" {
                    let duration = speech::estimate_ms(&req.text);
                    let now = self.ctx.clock.now();
                    self.ready.push_back(ServiceEvent {
                        id,
                        result: Ok(speech::first_part(now, duration, &[], &[], "none")),
                        last: false,
                    });
                    self.timers.push(Timer { due: now + duration, id, payload: speech::done_part(false) });
                    return Ok(false);
                }
                let (ctx, tx, token) = (self.ctx.clone(), self.tx.clone(), token.clone());
                self.spawn(id, "gd-speak", move || speech::speak(&ctx, id, &req, &token, &tx))
            }
            ("speech", "stop") => {
                let ids: Vec<u64> = match plain::field(&payload, "actor") {
                    Some(actor) => self.speaking.remove(actor).into_iter().collect(),
                    None => self.speaking.drain().map(|(_, id)| id).collect(),
                };
                for id in ids {
                    self.stop_speech(id);
                }
                Err(Start::Now(Ok(Json::Bool(true))))
            }
            ("speech", "listen") => {
                if !self.ctx.live {
                    return Err(Start::Now(Err(Fail::unavailable("no speech recogniser in test mode"))));
                }
                if self.listening.is_some_and(|l| self.flights.contains_key(&l)) {
                    return Err(Start::Now(Err(Fail::failed("already listening"))));
                }
                self.listening = Some(id);
                let (tx, token) = (self.tx.clone(), token.clone());
                self.spawn(id, "gd-listen", move || speech::listen(id, &payload, &token, &tx))
            }
            ("speech", "stop-listen") => {
                if let Some(f) = self.listening.and_then(|l| self.flights.get(&l)) {
                    f.token.stop();
                }
                Err(Start::Now(Ok(Json::Bool(true))))
            }
            ("audio", "play") => {
                let sound = plain::field(&payload, "sound").unwrap_or("");
                let clean = !sound.is_empty()
                    && sound.len() <= 64
                    && sound.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
                if !clean {
                    return Err(Start::Now(Err(Fail::invalid("audio play needs /sound, a name of [A-Za-z0-9_-]"))));
                }
                let path = self.ctx.root.join("assets/sounds").join(format!("{sound}.wav"));
                if self.ctx.live && path.is_file() {
                    let gain = payload.get("gain").and_then(Json::as_f64).unwrap_or(1.0).clamp(0.0, 2.0);
                    // Fire and forget: the request answers now, the sound plays on.
                    let _ = std::thread::Builder::new().name("gd-audio".into()).spawn(move || {
                        let mut cmd = Command::new("afplay");
                        cmd.args(["-v", &format!("{gain:.2}")]).arg(path);
                        let _ = proc::run(&mut cmd, None, &Token::new(), Some(Instant::now() + Duration::from_secs(30)));
                    });
                }
                Err(Start::Now(Ok(Json::Bool(true))))
            }
            ("debug", "sleep") => {
                let ms = payload.get("ms").and_then(Json::as_u64).unwrap_or(100);
                let (tx, token) = (self.tx.clone(), token.clone());
                self.spawn(id, "gd-debug", move || {
                    if proc::sleep(&token, ms) {
                        let _ = tx.send(Msg::Part { id, payload: json!(ms), last: true, extend_ms: None });
                    }
                })
            }
            ("debug", "echo") => Err(Start::Now(Ok(payload))),
            _ => Err(unknown()),
        }
    }

    fn spawn(&self, _id: u64, name: &str, body: impl FnOnce() + Send + 'static) -> Result<bool, Start> {
        std::thread::Builder::new()
            .name(name.into())
            .spawn(body)
            .map(|_| true)
            .map_err(|e| Start::Now(Err(Fail::failed(format!("cannot start a worker thread: {e}")))))
    }

    /// End an utterance early; its request still gets a final part.
    fn stop_speech(&mut self, id: u64) {
        if let Some(pos) = self.timers.iter().position(|t| t.id == id) {
            self.timers.remove(pos);
            self.flights.remove(&id);
            self.ready.push_back(ServiceEvent { id, result: Ok(speech::done_part(true)), last: true });
        } else if let Some(f) = self.flights.get(&id) {
            f.token.stop();
        }
    }

    /// `gd.cancel`: unknown ids are ignored.
    pub fn cancel(&mut self, id: u64) {
        if let Some(f) = self.flights.remove(&id) {
            f.token.cancel();
            self.forget(id);
            self.ready.push_back(ServiceEvent {
                id,
                result: Err(Fail::new("cancelled", "the request was cancelled")),
                last: true,
            });
        }
    }

    fn forget(&mut self, id: u64) {
        self.timers.retain(|t| t.id != id);
        self.speaking.retain(|_, v| *v != id);
        if self.listening == Some(id) {
            self.listening = None;
        }
    }

    fn absorb(&mut self, msg: Msg) {
        match msg {
            Msg::Part { id, payload, last, extend_ms } => {
                let Some(f) = self.flights.get_mut(&id) else { return };
                if last {
                    self.flights.remove(&id);
                    self.forget(id);
                } else if let Some(ms) = extend_ms {
                    f.deadline = Some(Instant::now() + Duration::from_millis(ms));
                }
                self.ready.push_back(ServiceEvent { id, result: Ok(payload), last });
            }
            Msg::Fail { id, fail } => {
                if self.flights.remove(&id).is_some() {
                    self.forget(id);
                    self.ready.push_back(ServiceEvent { id, result: Err(fail), last: true });
                }
            }
            Msg::Timer { id, after_ms, payload } => {
                if let Some(f) = self.flights.get_mut(&id) {
                    f.working = false;
                    f.deadline = None;
                    self.timers.push(Timer { due: self.ctx.clock.now() + after_ms, id, payload });
                }
            }
        }
    }

    fn expire(&mut self) {
        let now = Instant::now();
        let mut late: Vec<u64> = self
            .flights
            .iter()
            .filter(|(_, f)| f.deadline.is_some_and(|d| now >= d))
            .map(|(id, _)| *id)
            .collect();
        late.sort_unstable();
        for id in late {
            if let Some(f) = self.flights.remove(&id) {
                f.token.cancel();
                self.forget(id);
                self.ready.push_back(ServiceEvent {
                    id,
                    result: Err(Fail::new("timeout", "the request timed out")),
                    last: true,
                });
            }
        }
    }

    fn fire_timers(&mut self) {
        let now = self.ctx.clock.now();
        let mut due: Vec<Timer> = vec![];
        let mut i = 0;
        while i < self.timers.len() {
            if self.timers[i].due <= now {
                due.push(self.timers.remove(i));
            } else {
                i += 1;
            }
        }
        due.sort_by_key(|t| (t.due, t.id));
        for t in due {
            if self.flights.remove(&t.id).is_some() {
                self.forget(t.id);
                self.ready.push_back(ServiceEvent { id: t.id, result: Ok(t.payload), last: true });
            }
        }
    }

    /// Everything that is ready now, in order.
    pub fn poll(&mut self) -> Vec<ServiceEvent> {
        while let Ok(msg) = self.rx.try_recv() {
            self.absorb(msg);
        }
        self.fire_timers();
        self.expire();
        let mut events: Vec<ServiceEvent> = self.ready.drain(..).collect();
        if self.ctx.clock.is_manual() {
            // Deterministic runs: workers finish in any order, so deliver a batch
            // in request order (stable: the parts of one stream keep their order).
            events.sort_by_key(|e| e.id);
        }
        events
    }

    /// Block until no worker owes an answer (deterministic headless runs).
    /// Requests that only wait on the host clock (silent speech) do not count.
    pub fn wait_idle(&mut self) {
        loop {
            while let Ok(msg) = self.rx.try_recv() {
                self.absorb(msg);
            }
            self.expire();
            if !self.flights.values().any(|f| f.working) {
                return;
            }
            if let Ok(msg) = self.rx.recv_timeout(Duration::from_millis(5)) {
                self.absorb(msg);
            }
        }
    }

    fn call_sync(&self, service: &str, op: &str, payload: Json) -> Result<Json, Fail> {
        let (tx, rx) = channel();
        let job = Job {
            service: service.into(),
            op: op.into(),
            payload,
            token: Arc::new(Token::new()),
            reply: Reply::Sync(tx),
        };
        self.db_tx
            .as_ref()
            .ok_or_else(|| Fail::unavailable("the storage worker has stopped"))?
            .send(job)
            .map_err(|_| Fail::unavailable("the storage worker has stopped"))?;
        rx.recv_timeout(Duration::from_secs(10))
            .map_err(|_| Fail::failed("the storage worker did not answer"))?
    }

    /// Storage for the host itself (the snapshot), in order with the app's requests.
    pub fn storage_get(&self, ns: &str, key: &str) -> Result<Json, Fail> {
        self.call_sync("storage", "get", json!({"ns": ns, "key": key}))
    }

    pub fn storage_put(&self, ns: &str, key: &str, value: Json) -> Result<(), Fail> {
        self.call_sync("storage", "put", json!({"ns": ns, "key": key, "value": value})).map(|_| ())
    }

    /// Cancel everything, stop playback, and let the database worker finish its queue.
    pub fn shutdown(&mut self) {
        for (_, f) in self.flights.drain() {
            f.token.cancel();
        }
        self.timers.clear();
        self.db_tx = None;
        if let Some(t) = self.db_thread.take() {
            let _ = t.join();
            // First shutdown only: drop this process's scratch files (speech audio, request bodies).
            let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("gdhost-{}", std::process::id())));
        }
    }
}

impl Drop for Services {
    fn drop(&mut self) {
        self.shutdown();
    }
}

enum Start {
    /// Answered without a worker.
    Now(Result<Json, Fail>),
}

fn db_worker(rx: Receiver<Job>, tx: Sender<Msg>, ctx: Arc<Ctx>) {
    let opened = match &ctx.db_path {
        Some(p) => Store::open(p),
        None => Store::in_memory(),
    };
    let mut store = match opened {
        Ok(s) => Some(s),
        Err(e) => {
            ctx.note(&format!("storage is unavailable: {e}"));
            None
        }
    };
    for job in rx {
        if job.token.is_cancelled() {
            continue;
        }
        let result = handle_db(&ctx, store.as_mut().map(|s| s as &mut dyn Adapter), &job.service, &job.op, &job.payload);
        match job.reply {
            Reply::Sync(reply) => {
                let _ = reply.send(result);
            }
            Reply::Event(id) => {
                let _ = tx.send(match result {
                    Ok(payload) => Msg::Part { id, payload, last: true, extend_ms: None },
                    Err(fail) => Msg::Fail { id, fail },
                });
            }
        }
    }
}

impl From<StoreError> for Fail {
    fn from(e: StoreError) -> Fail {
        match e {
            StoreError::Invalid(m) => Fail::invalid(m),
            StoreError::Failed(m) => Fail::failed(m),
        }
    }
}

/// The fixed wall clock of deterministic runs.
pub const FAKE_WALL: (&str, i64) = ("2026-12-22T14:00:00", 1_797_948_000);

/// Wall time for memory timestamps: real when live, fixed in deterministic runs.
fn wall_ms(ctx: &Ctx) -> i64 {
    if ctx.live { store::epoch_ms() } else { FAKE_WALL.1 * 1000 }
}

/// Storage, memory, catalog and clock ops (public so tests can drive them directly).
pub fn handle_db(ctx: &Ctx, store: Option<&mut dyn Adapter>, service: &str, op: &str, p: &Json) -> Result<Json, Fail> {
    let need = |key: &str| -> Result<&str, Fail> {
        plain::field(p, key)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| Fail::invalid(format!("{service} {op} needs /{key}")))
    };
    match (service, op) {
        ("clock", "wall") => {
            if !ctx.live {
                return Ok(json!({"iso": FAKE_WALL.0, "epoch": FAKE_WALL.1}));
            }
            let epoch = store::epoch_ms() / 1000;
            return Ok(json!({"iso": store::iso_local(epoch), "epoch": epoch}));
        }
        ("catalog", "rescan") => {
            let scan = manifest::scan(&ctx.root, ctx.user_dir.as_deref());
            for bad in &scan.invalid {
                ctx.note(&format!("catalog: skipped {}: {}", bad.dir.display(), bad.reason));
            }
            return Ok(manifest::catalog_json(&scan));
        }
        _ => {}
    }
    if service == "memory" {
        // A request without an owner (forget by id) needs the grant of every owner.
        let owner = plain::field(p, "owner").unwrap_or("");
        if !ctx.memory_owners.iter().any(|prefix| owner.starts_with(prefix.as_str())) {
            return Err(Fail::new("denied", format!("memory {op}: the owner '{owner}' is not granted")));
        }
    }
    let store = store.ok_or_else(|| Fail::unavailable("storage could not be opened"))?;
    Ok(match (service, op) {
        ("storage", "put") => {
            store.put(need("ns")?, need("key")?, p.get("value").unwrap_or(&Json::Null))?;
            Json::Bool(true)
        }
        ("storage", "get") => store.get(need("ns")?, need("key")?)?.unwrap_or(Json::Null),
        ("storage", "append") => {
            let record = p
                .get("record")
                .filter(|r| r.is_object() && plain::is_name(r).is_none())
                .ok_or_else(|| Fail::invalid("storage append needs /record (a dict)"))?;
            Json::from(store.append(need("log")?, record)?)
        }
        ("storage", "read") => {
            let from = p.get("from").and_then(Json::as_i64).unwrap_or(1);
            let limit = p.get("limit").and_then(Json::as_u64).unwrap_or(100).clamp(1, 1000) as usize;
            Json::Array(store.read(need("log")?, from, limit)?)
        }
        ("memory", "remember") => {
            if !ctx.live && p.is_object() && !p.get("created").is_some_and(Json::is_string) {
                // Deterministic runs stamp memories with the fixed wall clock.
                let mut stamped = p.clone();
                stamped["created"] = Json::String(FAKE_WALL.0.into());
                Json::from(store.remember(&stamped, wall_ms(ctx))?)
            } else {
                Json::from(store.remember(p, wall_ms(ctx))?)
            }
        }
        ("memory", "recall") => {
            let kinds = match p.get("kinds") {
                None | Some(Json::Null) => vec![],
                Some(k) => k
                    .as_array()
                    .and_then(|a| a.iter().map(|x| plain::text(x).map(str::to_string)).collect::<Option<Vec<_>>>())
                    .ok_or_else(|| Fail::invalid("memory recall /kinds must be an array of names"))?,
            };
            let q = Recall {
                owner: need("owner")?,
                query: p.get("query").and_then(plain::text).unwrap_or(""),
                kinds,
                subject: plain::field(p, "subject").filter(|s| !s.is_empty()),
                limit: p.get("limit").and_then(Json::as_u64).unwrap_or(6) as usize,
            };
            Json::Array(store.recall(&q, wall_ms(ctx))?)
        }
        ("memory", "forget") => match (p.get("id").and_then(Json::as_i64), plain::field(p, "owner")) {
            (Some(id), owner) => Json::from(store.forget_id(id, owner)?),
            (None, Some(owner)) if !owner.is_empty() => Json::from(store.forget_owner(owner)?),
            _ => return Err(Fail::invalid("memory forget needs /id or /owner")),
        },
        ("memory", "list" | "export") => {
            let kind = plain::field(p, "kind").filter(|k| !k.is_empty());
            Json::Array(store.list(Some(need("owner")?), kind)?)
        }
        _ => return Err(Fail::invalid(format!("service '{service}' has no op '{op}'"))),
    })
}

#[cfg(test)]
#[path = "../tests/unit/adapters.rs"]
mod adapter_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn services(extra: &[&str]) -> Services {
        let mut granted: Vec<String> = SERVICES.iter().map(|s| s.to_string()).collect();
        granted.extend(extra.iter().map(|s| s.to_string()));
        Services::new(Config {
            root: std::env::temp_dir(),
            user_dir: None,
            db_path: None,
            live: false,
            clock: Arc::new(Clock::manual()),
            granted,
        })
    }

    fn req(service: &str, op: &str, payload: Json) -> Json {
        json!({"service": {"$n": service}, "op": {"$n": op}, "payload": payload})
    }

    fn settle(s: &mut Services) -> Vec<ServiceEvent> {
        s.wait_idle();
        s.poll()
    }

    #[test]
    fn storage_requests_answer_in_order() {
        let mut s = services(&[]);
        let a = s.request(&req("storage", "put", json!({"ns": "t", "key": "k", "value": {"n": 1}}))).unwrap();
        let b = s.request(&req("storage", "get", json!({"ns": "t", "key": "k"}))).unwrap();
        let c = s.request(&req("storage", "get", json!({"ns": "t", "key": "missing"}))).unwrap();
        let d = s.request(&req("storage", "append", json!({"log": "l", "record": {"x": 1}}))).unwrap();
        let e = s.request(&req("storage", "read", json!({"log": "l"}))).unwrap();
        let ev = settle(&mut s);
        assert_eq!(ev.iter().map(|e| e.id).collect::<Vec<_>>(), vec![a, b, c, d, e]);
        assert_eq!(ev[0].result, Ok(json!(true)));
        assert_eq!(ev[1].result, Ok(json!({"n": 1})));
        assert_eq!(ev[2].result, Ok(Json::Null));
        assert_eq!(ev[3].result, Ok(json!(1)));
        assert_eq!(ev[4].result, Ok(json!([{"x": 1}])));
        assert!(ev.iter().all(|e| e.last));
        assert_eq!(s.in_flight(), 0);
    }

    #[test]
    fn capability_denial_and_malformed_requests() {
        let mut granted: Vec<String> = SERVICES.iter().map(|s| s.to_string()).collect();
        granted.retain(|g| g != "inference");
        let mut s = Services::new(Config {
            root: std::env::temp_dir(),
            user_dir: None,
            db_path: None,
            live: false,
            clock: Arc::new(Clock::manual()),
            granted,
        });
        assert_eq!(s.request(&req("inference", "chat", json!({}))), Err(Refusal::Denied));
        assert_eq!(s.request(&req("debug", "sleep", json!({}))), Err(Refusal::Denied));
        assert_eq!(s.request(&req("network", "fetch", json!({}))), Err(Refusal::Denied));
        assert_eq!(s.request(&json!({"op": "get"})), Err(Refusal::Malformed));
        assert_eq!(s.request(&json!("storage")), Err(Refusal::Malformed));
        // A granted service with an unknown op, or a bad payload, answers /invalid.
        let a = s.request(&req("storage", "drop", json!({}))).unwrap();
        let b = s.request(&req("storage", "get", json!({"ns": "x"}))).unwrap();
        let ev = settle(&mut s);
        assert_eq!(ev.len(), 2);
        for (e, id) in ev.iter().zip([a, b]) {
            assert_eq!(e.id, id);
            assert_eq!(e.result.as_ref().unwrap_err().error, "invalid");
        }
    }

    #[test]
    fn timeout_cancel_and_late_answers() {
        let mut s = services(&["debug"]);
        let slow = s.request(&json!({"service": "debug", "op": "sleep", "payload": {"ms": 5000}, "timeout": 60})).unwrap();
        let cancelled = s.request(&req("debug", "sleep", json!({"ms": 5000}))).unwrap();
        let quick = s.request(&req("debug", "sleep", json!({"ms": 10}))).unwrap();
        s.cancel(cancelled);
        s.cancel(9999); // unknown ids are ignored
        let started = Instant::now();
        let mut ev = settle(&mut s);
        assert!(started.elapsed() < Duration::from_secs(2), "timeout and cancel must not wait for the sleep");
        ev.sort_by_key(|e| e.id);
        assert_eq!(ev.len(), 3);
        assert_eq!((ev[0].id, ev[0].result.as_ref().unwrap_err().error), (slow, "timeout"));
        assert_eq!((ev[1].id, ev[1].result.as_ref().unwrap_err().error), (cancelled, "cancelled"));
        assert_eq!((ev[2].id, ev[2].result.clone()), (quick, Ok(json!(10))));
        // Nothing arrives later for the abandoned requests.
        std::thread::sleep(Duration::from_millis(50));
        assert!(s.poll().is_empty());
        s.cancel(slow);
        assert!(s.poll().is_empty());
    }

    #[test]
    fn backpressure_at_32_in_flight() {
        let mut s = services(&["debug"]);
        let ids: Vec<u64> = (0..MAX_IN_FLIGHT)
            .map(|_| s.request(&req("debug", "sleep", json!({"ms": 3000}))).unwrap())
            .collect();
        assert_eq!(s.in_flight(), 32);
        assert_eq!(s.request(&req("debug", "sleep", json!({"ms": 1}))), Err(Refusal::Busy));
        assert_eq!(s.request(&req("storage", "get", json!({"ns": "a", "key": "b"}))), Err(Refusal::Busy));
        s.cancel(ids[0]);
        // One slot is free again.
        let again = s.request(&req("storage", "get", json!({"ns": "a", "key": "b"}))).unwrap();
        assert!(again > ids[31]);
        for id in &ids[1..] {
            s.cancel(*id);
        }
        let ev = settle(&mut s);
        assert_eq!(ev.iter().filter(|e| matches!(&e.result, Err(f) if f.error == "cancelled")).count(), 32);
        assert_eq!(s.in_flight(), 0);
    }

    #[test]
    fn fake_inference_and_clock_are_deterministic() {
        let mut s = services(&[]);
        let chat = json!({"system": "s", "messages": [{"role": {"$n": "user"}, "content": "Nice roll!"}]});
        let a = s.request(&req("inference", "chat", chat.clone())).unwrap();
        let b = s.request(&req("inference", "chat", chat)).unwrap();
        let c = s.request(&req("clock", "wall", json!({}))).unwrap();
        let bad = s.request(&req("inference", "chat", json!({"messages": "no"}))).unwrap();
        let mut ev = settle(&mut s);
        ev.sort_by_key(|e| e.id);
        assert_eq!(ev[0].id, a);
        assert_eq!(ev[0].result.as_ref().unwrap()["provider"], "fake");
        assert_eq!(ev[0].result.as_ref().unwrap()["tool-calls"], json!([]));
        assert_eq!(ev[0].result, ev[1].result);
        assert_eq!(ev[1].id, b);
        assert_eq!(ev[2].result, Ok(json!({"iso": "2026-12-22T14:00:00", "epoch": 1_797_948_000i64})));
        assert_eq!((ev[2].id, ev[3].id), (c, bad));
        assert_eq!(ev[3].result.as_ref().unwrap_err().error, "invalid");
    }

    #[test]
    fn silent_speech_streams_on_the_host_clock() {
        let clock = Arc::new(Clock::manual());
        let mut s = Services::new(Config {
            root: std::env::temp_dir(),
            user_dir: None,
            db_path: None,
            live: false,
            clock: clock.clone(),
            granted: SERVICES.iter().map(|s| s.to_string()).collect(),
        });
        clock.set(1000);
        let a = s.request(&req("speech", "speak", json!({"text": "0123456789", "actor": "quill"}))).unwrap();
        let ev = settle(&mut s);
        assert_eq!(ev.len(), 1);
        assert!(!ev[0].last);
        let first = ev[0].result.as_ref().unwrap();
        assert_eq!((first["started"].as_u64(), first["duration"].as_u64()), (Some(1000), Some(600)));
        assert_eq!(first["envelope"], json!([]));
        clock.set(1599);
        assert!(s.poll().is_empty());
        clock.set(1600);
        let ev = s.poll();
        assert_eq!(ev, vec![ServiceEvent { id: a, result: Ok(json!({"done": true})), last: true }]);
        // A second utterance by the same actor ends the first; another actor overlaps.
        let b = s.request(&req("speech", "speak", json!({"text": "first line", "actor": "quill"}))).unwrap();
        let other = s.request(&req("speech", "speak", json!({"text": "meanwhile", "actor": "sophia"}))).unwrap();
        let c = s.request(&req("speech", "speak", json!({"text": "second line", "actor": "quill"}))).unwrap();
        let ev = s.poll();
        let stopped: Vec<_> = ev.iter().filter(|e| e.last).collect();
        assert_eq!(stopped.len(), 1);
        assert_eq!((stopped[0].id, &stopped[0].result), (b, &Ok(json!({"done": true, "stopped": true}))));
        // stop with an actor ends only that actor's speech
        let stop = s.request(&req("speech", "stop", json!({"actor": "quill"}))).unwrap();
        let ev = s.poll();
        assert!(ev.contains(&ServiceEvent { id: c, result: Ok(json!({"done": true, "stopped": true})), last: true }));
        assert!(ev.contains(&ServiceEvent { id: stop, result: Ok(json!(true)), last: true }));
        assert_eq!(s.in_flight(), 1);
        // cancel gives /cancelled and no final part
        s.cancel(other);
        let ev = s.poll();
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].result.as_ref().unwrap_err().error, "cancelled");
        clock.set(99_999);
        assert!(s.poll().is_empty());
    }

    #[test]
    fn memory_ops_through_the_service() {
        let mut s = services(&[]);
        let rec = |owner: &str, text: &str| json!({"id": null, "owner": owner, "kind": {"$n": "episodic"}, "text": text, "importance": 0.5});
        s.request(&req("memory", "remember", rec("a", "The doubling cube went to four."))).unwrap();
        s.request(&req("memory", "remember", rec("b", "The cube belongs to someone else."))).unwrap();
        let recall = s.request(&req("memory", "recall", json!({"owner": "a", "query": "cube", "kinds": [{"$n": "episodic"}], "limit": 5}))).unwrap();
        let export = s.request(&req("memory", "export", json!({"owner": "a"}))).unwrap();
        let episodic = s.request(&req("memory", "list", json!({"owner": "a", "kind": {"$n": "episodic"}}))).unwrap();
        let games = s.request(&req("memory", "list", json!({"owner": "a", "kind": {"$n": "game"}}))).unwrap();
        let no_owner = s.request(&req("memory", "list", json!({}))).unwrap();
        let forget = s.request(&req("memory", "forget", json!({"owner": "a"}))).unwrap();
        let after = s.request(&req("memory", "list", json!({"owner": "a"}))).unwrap();
        let ev = settle(&mut s);
        let by = |id: u64| ev.iter().find(|e| e.id == id).unwrap().result.clone();
        let recalled = by(recall).unwrap();
        assert_eq!(recalled.as_array().unwrap().len(), 1);
        assert_eq!(recalled[0]["owner"], "a");
        assert_eq!(by(export).unwrap().as_array().unwrap().len(), 1);
        assert_eq!(by(episodic).unwrap().as_array().unwrap().len(), 1);
        assert_eq!(by(games), Ok(json!([])));
        assert_eq!(by(no_owner).unwrap_err().error, "invalid");
        assert_eq!(by(forget), Ok(json!(1)));
        assert_eq!(by(after), Ok(json!([])));
    }
}
