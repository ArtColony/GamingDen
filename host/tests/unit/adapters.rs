//! The shared adapter test: the ten assertions of
//! docs/architecture/AGORA-MIGRATION.md section 5, run through the service ops
//! against SQLite and against a second adapter that shares no storage code with it.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use pscat::Interp;

use super::*;
use crate::store::{Memory, query_words};

type Stored<T> = std::result::Result<T, StoreError>;

/// The second adapter: one JSON file, rewritten on every change; recall is a linear
/// scan for whole words. No index and no stemming.
struct JsonFile {
    path: PathBuf,
    state: RefCell<Json>,
}

impl JsonFile {
    fn open(path: &Path) -> JsonFile {
        let state = match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).unwrap(),
            Err(_) => json!({"kv": {}, "logs": {}, "memories": [], "last-id": 0}),
        };
        JsonFile { path: path.into(), state: RefCell::new(state) }
    }

    fn change<T>(&self, f: impl FnOnce(&mut Json) -> T) -> T {
        let mut state = self.state.borrow_mut();
        let out = f(&mut state);
        std::fs::write(&self.path, state.to_string()).unwrap();
        out
    }

    /// Delete the memories `gone` selects; how many there were.
    fn forget(&self, gone: impl Fn(&Json) -> bool) -> usize {
        self.change(|s| {
            let all = s["memories"].as_array_mut().unwrap();
            let before = all.len();
            all.retain(|m| !gone(m));
            before - all.len()
        })
    }
}

fn owned_by(m: &Json, owner: &str) -> bool {
    plain::field(m, "owner") == Some(owner)
}

impl Adapter for JsonFile {
    fn put(&self, ns: &str, key: &str, value: &Json) -> Stored<()> {
        let value = plain::decode_json(&plain::encode_json(value)?)?;
        self.change(|s| s["kv"][ns][key] = value);
        Ok(())
    }
    fn get(&self, ns: &str, key: &str) -> Stored<Option<Json>> {
        Ok(self.state.borrow()["kv"].get(ns).and_then(|n| n.get(key)).cloned())
    }
    fn append(&mut self, log: &str, record: &Json) -> Stored<i64> {
        let record = plain::decode_json(&plain::encode_json(record)?)?;
        Ok(self.change(|s| {
            let entries = &mut s["logs"][log];
            if entries.is_null() {
                *entries = json!([]);
            }
            let entries = entries.as_array_mut().unwrap();
            entries.push(record);
            entries.len() as i64
        }))
    }
    fn read(&self, log: &str, from: i64, limit: usize) -> Stored<Vec<Json>> {
        let state = self.state.borrow();
        let entries = state["logs"].get(log).and_then(Json::as_array).map(Vec::as_slice).unwrap_or(&[]);
        Ok(entries.iter().skip((from - 1).max(0) as usize).take(limit).cloned().collect())
    }
    fn remember(&self, record: &Json, now_ms: i64) -> Stored<i64> {
        let Memory { owner, json, .. } = Memory::check(record, now_ms)?;
        let mut stored = plain::decode_json(&json)?;
        Ok(self.change(|s| {
            let old = s["memories"].as_array_mut().unwrap().iter_mut().find(|m| m["id"] == record["id"] && owned_by(m, owner));
            if let Some(old) = old {
                stored["id"] = old["id"].clone();
                *old = stored;
                return old["id"].as_i64().unwrap();
            }
            let id = s["last-id"].as_i64().unwrap() + 1;
            s["last-id"] = id.into();
            stored["id"] = id.into();
            s["memories"].as_array_mut().unwrap().push(stored);
            id
        }))
    }
    fn recall(&self, q: &Recall<'_>, _now_ms: i64) -> Stored<Vec<Json>> {
        let wanted = query_words(q.query);
        let mut found = self.list(Some(q.owner), None)?;
        found.retain_mut(|m| {
            let subject = plain::field(m, "subject").unwrap_or("");
            let text = format!("{} {subject}", plain::field(m, "text").unwrap_or("")).to_lowercase();
            let hits = text.split(|c: char| !c.is_alphanumeric()).filter(|w| wanted.iter().any(|x| x == w)).count();
            let kind = plain::field(m, "kind").unwrap_or("");
            let keep = (wanted.is_empty() || hits > 0)
                && (q.kinds.is_empty() || q.kinds.iter().any(|k| k == kind))
                && q.subject.is_none_or(|s| s == subject);
            m["score"] = (hits as f64 + m["importance"].as_f64().unwrap_or(0.0)).into();
            keep
        });
        found.sort_by(|a, b| b["score"].as_f64().unwrap().total_cmp(&a["score"].as_f64().unwrap()));
        found.truncate(if q.limit == 0 { 6 } else { q.limit.min(100) });
        Ok(found)
    }
    fn list(&self, owner: Option<&str>, kind: Option<&str>) -> Stored<Vec<Json>> {
        let mut found = self.state.borrow()["memories"].as_array().unwrap().clone();
        found.retain(|m| owner.is_none_or(|o| owned_by(m, o)) && kind.is_none_or(|k| plain::field(m, "kind") == Some(k)));
        found.sort_by_key(|m| -m["id"].as_i64().unwrap());
        Ok(found)
    }
    fn forget_id(&self, id: i64, owner: Option<&str>) -> Stored<usize> {
        Ok(self.forget(|m| m["id"] == id && owner.is_none_or(|o| owned_by(m, o))))
    }
    fn forget_owner(&self, owner: &str) -> Stored<usize> {
        Ok(self.forget(|m| owned_by(m, owner)))
    }
    fn import(&self, record: &Json) -> Stored<()> {
        self.forget_id(record["id"].as_i64().unwrap(), plain::field(record, "owner"))?;
        if self.state.borrow()["memories"].as_array().unwrap().iter().any(|m| m["id"] == record["id"]) {
            return Err(StoreError::Failed("the id belongs to another owner".into()));
        }
        self.change(|s| {
            s["last-id"] = s["last-id"].as_i64().max(record["id"].as_i64()).into();
            s["memories"].as_array_mut().unwrap().push(record.clone());
        });
        Ok(())
    }
}

/// An adapter behind the service ops, as one session sees it.
struct Session {
    ctx: Arc<Ctx>,
    store: Box<dyn Adapter>,
}

impl Session {
    fn call(&mut self, service: &str, op: &str, payload: Json) -> Result<Json, &'static str> {
        handle_db(&self.ctx, Some(self.store.as_mut()), service, op, &payload).map_err(|f| f.error)
    }
    fn ok(&mut self, service: &str, op: &str, payload: Json) -> Json {
        self.call(service, op, payload).unwrap_or_else(|e| panic!("{service} {op}: {e}"))
    }
    fn export(&mut self, owner: &str) -> Json {
        self.ok("memory", "export", json!({"owner": owner}))
    }
    fn recalled(&mut self, owner: &str, query: &str) -> Vec<i64> {
        let found = self.ok("memory", "recall", json!({"owner": owner, "query": query, "limit": 50}));
        assert!(found.as_array().unwrap().iter().all(|m| m["owner"] == owner), "{found}");
        let mut ids: Vec<i64> = found.as_array().unwrap().iter().map(|m| m["id"].as_i64().unwrap()).collect();
        ids.sort_unstable();
        ids
    }
}

fn ctx(memory_owners: &[&str]) -> Arc<Ctx> {
    Arc::new(Ctx {
        root: std::env::temp_dir(),
        user_dir: None,
        db_path: None,
        live: false,
        clock: Arc::new(Clock::manual()),
        chat: None,
        memory_owners: memory_owners.iter().map(|s| s.to_string()).collect(),
        notes: channel().0,
    })
}

fn memory(owner: &str, text: &str) -> Json {
    json!({"id": null, "owner": owner, "kind": {"$n": "episodic"}, "subject": "user-j", "text": text,
           "importance": 0.6, "visibility": {"$n": "private"}, "data": {"score": [5, 3]},
           "provenance": {"source": {"$n": "game-event"}, "match": "m-7"}, "created": "2026-12-20T09:30:00"})
}

/// `levels` arrays, one inside the other.
fn nested(levels: usize) -> Json {
    (0..levels).fold(json!(1), |inner, _| if inner == 1 { json!([]) } else { json!([inner]) })
}

/// A PostScript interpreter with backgammon loaded, as a new process would have it.
fn table(source: &str, given: Option<&Json>) -> Json {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap();
    // Packages load by paths relative to the application root, as in `Runtime::load`.
    // No other unit test depends on the working directory.
    std::env::set_current_dir(&root).unwrap();
    let mut ps = Interp::with_page_scaled(100, 100, 1.0).unwrap();
    ps.set_read_roots(&[root]).unwrap();
    ps.run_source(b"(games/backgammon/tests/prelude.ps) run").unwrap();
    if let Some(j) = given {
        ps.push_value(&plain::from_json(j).unwrap()).unwrap();
    }
    ps.run_source(source.as_bytes()).unwrap();
    plain::to_json(&ps.pop_value().unwrap()).unwrap()
}

type Open = fn(&Path) -> Box<dyn Adapter>;
const SQLITE: Open = |p| Box::new(Store::open(p).unwrap());
const JSON_FILE: Open = |p| Box::new(JsonFile::open(p));

/// The ten assertions, for the adapter `open` opens; `other` is where its data moves to.
fn adapter_contract(name: &str, open: Open, other: Open) {
    let dir = std::env::temp_dir().join(format!("gdhost-adapter-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let everyone = ctx(&[""]);
    let mut a = Session { ctx: everyone.clone(), store: open(&dir.join("a")) };
    let mut b = Session { ctx: everyone.clone(), store: other(&dir.join("b")) };

    // 1. put then get is deeply equal.
    let mut bits = 1u64;
    let reals: Vec<Json> = std::iter::repeat_with(|| {
        bits = bits.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        f64::from_bits(bits)
    })
    .filter(|r| r.is_finite())
    .take(2000)
    .chain([0.1 + 0.2, 1.0 / 3.0, 2.0])
    .map(Json::from)
    .collect();
    let value = json!({"name": {"$n": "x"}, "string": "x", "int": 2, "real": 2.0, "big": i64::MIN, "null": null,
                       "on": true, "array": [], "dict": {}, "bytes": {"$b": "ff0041"}, "text": "Café (den)", "reals": reals});
    a.ok("storage", "put", json!({"ns": "t", "key": "k", "value": value}));
    let got = a.ok("storage", "get", json!({"ns": "t", "key": "k"}));
    for (key, want) in value.as_object().unwrap() {
        assert!(got[key] == *want, "{key} changed");
    }
    assert_eq!(got.as_object().unwrap().len(), value.as_object().unwrap().len());
    assert!(got["int"].is_i64() && got["real"].is_f64());

    // 2. A missing key is null.
    assert_eq!(a.ok("storage", "get", json!({"ns": "t", "key": "missing"})), Json::Null);
    assert_eq!(a.ok("storage", "get", json!({"ns": "missing", "key": "k"})), Json::Null);

    // 3. Sequence numbers from 1, per log; read keeps order and both bounds.
    for n in 1..=4 {
        assert_eq!(a.ok("storage", "append", json!({"log": "room:den", "record": {"n": n}})), n);
    }
    assert_eq!(a.ok("storage", "append", json!({"log": "room:attic", "record": {"n": 9}})), 1);
    let mut read = |from: i64, limit: i64| a.ok("storage", "read", json!({"log": "room:den", "from": from, "limit": limit}));
    assert_eq!(read(1, 100), json!([{"n": 1}, {"n": 2}, {"n": 3}, {"n": 4}]));
    assert_eq!(read(2, 2), json!([{"n": 2}, {"n": 3}]));
    assert_eq!(read(5, 10), json!([]));

    // 5. Too big or too deep is /invalid and leaves nothing behind.
    assert_eq!(a.call("storage", "put", json!({"ns": "t", "key": "limit", "value": nested(16)})), Ok(json!(true)));
    assert_eq!(a.ok("storage", "get", json!({"ns": "t", "key": "limit"})), nested(16));
    for bad in [json!("x".repeat(plain::MAX_BYTES)), nested(17)] {
        for key in ["k", "refused"] {
            assert_eq!(a.call("storage", "put", json!({"ns": "t", "key": key, "value": bad})), Err("invalid"));
        }
        assert_eq!(a.call("storage", "append", json!({"log": "room:den", "record": {"bad": bad}})), Err("invalid"));
        let mut record = memory("char-refused", "too much");
        record["data"] = bad;
        assert_eq!(a.call("memory", "remember", record), Err("invalid"));
    }
    assert!(a.ok("storage", "get", json!({"ns": "t", "key": "k"})) == got);
    assert_eq!(a.ok("storage", "get", json!({"ns": "t", "key": "refused"})), Json::Null);
    assert_eq!(a.ok("storage", "read", json!({"log": "room:den"})).as_array().unwrap().len(), 4);
    assert_eq!(a.export("char-refused"), json!([]));

    // 6. Memory is confined to the owner, and the session to its granted prefixes.
    let mut remember = |owner: &str, text: &str| a.ok("memory", "remember", memory(owner, text)).as_i64().unwrap();
    let double = remember("char-quill", "Jerome won after a late double.");
    let tea = remember("char-quill", "We talked about tea.");
    let both = remember("char-quill", "Tea, then a double!");
    let secret = remember("char-sophia", "Sophia plans a late double.");
    let pair = remember("pair:char-quill|char-sophia", "They share a double joke.");
    for (owner, ids) in [("char-quill", vec![double, tea, both]), ("char-sophia", vec![secret]), ("char-nobody", vec![])] {
        assert_eq!(a.recalled(owner, ""), ids);
    }
    let before = a.export("char-sophia");
    a.ctx = ctx(&["char-quill", "pair:"]);
    assert_eq!(a.recalled("pair:char-quill|char-sophia", ""), vec![pair]);
    for op in ["recall", "list", "export", "forget"] {
        assert_eq!(a.call("memory", op, json!({"owner": "char-sophia"})), Err("denied"), "{op}");
    }
    assert_eq!(a.call("memory", "remember", memory("char-sophia", "planted")), Err("denied"));
    assert_eq!(a.call("memory", "forget", json!({"id": secret})), Err("denied"));
    assert_eq!(a.ok("memory", "forget", json!({"id": secret, "owner": "char-quill"})), 0);
    a.ctx = everyone.clone();
    assert_eq!(a.export("char-sophia"), before);

    // 7. A word of the text finds exactly the records that hold it.
    assert_eq!(a.recalled("char-quill", "double"), vec![double, both]);
    assert_eq!(a.recalled("char-quill", "TEA"), vec![tea, both]);
    assert_eq!(a.recalled("char-quill", "jerome"), vec![double]);
    assert_eq!(a.recalled("char-quill", "sophia"), Vec::<i64>::new());

    // 8. forget counts what it removed, and the records are gone everywhere.
    assert_eq!(a.ok("memory", "forget", json!({"id": tea})), 1);
    assert_eq!(a.ok("memory", "forget", json!({"id": tea})), 0);
    assert_eq!(a.recalled("char-quill", "tea"), vec![both]);
    let ids = |rows: Json| rows.as_array().unwrap().iter().map(|m| m["id"].as_i64().unwrap()).collect::<Vec<_>>();
    assert_eq!(ids(a.export("char-quill")), vec![both, double]);
    assert_eq!(ids(a.ok("memory", "list", json!({"owner": "char-quill"}))), vec![both, double]);
    for text in ["one", "two"] {
        a.ok("memory", "remember", memory("char-gone", text));
    }
    assert_eq!(a.ok("memory", "forget", json!({"owner": "char-gone"})), 2);
    assert_eq!(a.export("char-gone"), json!([]));
    assert_eq!(a.recalled("char-gone", "one"), Vec::<i64>::new());

    // 4. Both adapters are durable: everything is there after a restart, and counters go on.
    let quill = a.export("char-quill");
    drop(a);
    let mut a = Session { ctx: everyone.clone(), store: open(&dir.join("a")) };
    assert!(a.ok("storage", "get", json!({"ns": "t", "key": "k"})) == got);
    assert_eq!(a.ok("storage", "append", json!({"log": "room:den", "record": {"n": 5}})), 5);
    assert_eq!(a.export("char-quill"), quill);
    assert_eq!(a.recalled("char-quill", "double"), vec![double, both]);
    let last = a.ok("memory", "remember", memory("char-late", "after the restart")).as_i64().unwrap();
    assert!(last > pair + 2, "a forgotten id was used again");

    // 9. Export, import into the other adapter (twice), export: the same records.
    for owner in ["char-quill", "char-sophia", "pair:char-quill|char-sophia"] {
        let rows = a.export(owner);
        for row in rows.as_array().unwrap().iter().chain(rows.as_array().unwrap()) {
            b.store.import(row).unwrap();
        }
        assert_eq!(b.export(owner), rows);
    }
    let mut stolen = memory("char-thief", "Another owner's id.");
    stolen["id"] = both.into();
    assert!(b.store.import(&stolen).is_err());
    assert_eq!(b.export("char-thief"), json!([]));
    assert_eq!(b.recalled("char-quill", "double"), vec![double, both]);
    assert!(b.ok("memory", "remember", memory("char-quill", "new here")).as_i64().unwrap() > pair);

    // 10. A match saved in the middle of a turn here, restored and replayed there.
    let saved = table(
        "/m << /match-length 3 >> 42 new-match def
         /advance-chance m send pop  m finish-turn
         6 { m /roll act step! pop  /advance-chance m send pop  m finish-turn } repeat
         m /roll act step! pop  /advance-chance m send pop
         m dup /state exch send dup /turn get /legal Def send 0 get step! pop
         /snapshot m send",
        None,
    );
    assert_eq!(saved["state"]["phase"], json!({"$n": "move"}));
    a.ok("storage", "put", json!({"ns": "rooms", "key": "match", "value": saved}));
    let moved = a.ok("storage", "get", json!({"ns": "rooms", "key": "match"}));
    b.ok("storage", "put", json!({"ns": "rooms", "key": "match", "value": moved}));
    drop(b);
    let mut b = Session { ctx: everyone, store: other(&dir.join("b")) };
    let loaded = b.ok("storage", "get", json!({"ns": "rooms", "key": "match"}));
    let states = table(
        "/s exch def [ /snapshot Def s bg-match-restore send  /snapshot Def s bg-match-replay send ]",
        Some(&loaded),
    );
    assert_eq!(states[0], saved, "restore");
    assert_eq!(states[1]["state"], saved["state"], "replay");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sqlite_keeps_the_adapter_contract() {
    adapter_contract("sqlite", SQLITE, JSON_FILE);
}

#[test]
fn json_file_keeps_the_adapter_contract() {
    adapter_contract("json-file", JSON_FILE, SQLITE);
}
