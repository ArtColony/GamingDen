//! SQLite storage: key/value, append-only logs and character memory with a
//! full-text index. All values are plain-data JSON (see `plain`).

use std::path::Path;

use rusqlite::{Connection, ErrorCode, OptionalExtension, params, params_from_iter};
use serde_json::{Map, Value as Json};

use crate::plain;

#[derive(Debug, Clone, PartialEq)]
pub enum StoreError {
    /// The request is malformed (`/error /invalid`).
    Invalid(String),
    /// SQLite or encoding failed (`/error /failed`).
    Failed(String),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::Invalid(m) | StoreError::Failed(m) => f.write_str(m),
        }
    }
}
impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        StoreError::Failed(format!("sqlite: {e}"))
    }
}
impl From<plain::PlainError> for StoreError {
    fn from(e: plain::PlainError) -> Self {
        StoreError::Invalid(e.to_string())
    }
}

type Result<T> = std::result::Result<T, StoreError>;

/// Encode a value that can be read back: reading refuses what is nested too deep.
fn encode(value: &Json) -> Result<String> {
    plain::check_depth(value, 0)?;
    Ok(plain::encode_json(value)?)
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS kv (
  ns TEXT NOT NULL, key TEXT NOT NULL, json TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (ns, key)
);
CREATE TABLE IF NOT EXISTS logs (
  log TEXT NOT NULL, seq INTEGER NOT NULL, json TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (log, seq)
);
CREATE TABLE IF NOT EXISTS memories (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  owner TEXT NOT NULL, kind TEXT NOT NULL, subject TEXT NOT NULL, text TEXT NOT NULL,
  importance REAL NOT NULL, created_ms INTEGER NOT NULL, record TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS memories_owner ON memories (owner, kind);
CREATE VIRTUAL TABLE IF NOT EXISTS memories_fts USING fts5(
  text, subject, content='memories', content_rowid='id', tokenize='porter unicode61'
);
CREATE TRIGGER IF NOT EXISTS memories_ai AFTER INSERT ON memories BEGIN
  INSERT INTO memories_fts(rowid, text, subject) VALUES (new.id, new.text, new.subject);
END;
CREATE TRIGGER IF NOT EXISTS memories_ad AFTER DELETE ON memories BEGIN
  INSERT INTO memories_fts(memories_fts, rowid, text, subject) VALUES ('delete', old.id, old.text, old.subject);
END;
CREATE TRIGGER IF NOT EXISTS memories_au AFTER UPDATE ON memories BEGIN
  INSERT INTO memories_fts(memories_fts, rowid, text, subject) VALUES ('delete', old.id, old.text, old.subject);
  INSERT INTO memories_fts(rowid, text, subject) VALUES (new.id, new.text, new.subject);
END;
"#;

pub const KINDS: [&str; 4] = ["episodic", "semantic", "relationship", "game"];

pub struct Store {
    conn: Connection,
}

/// Wall-clock epoch milliseconds.
pub fn epoch_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// What a recall asks for.
#[derive(Debug, Default, Clone)]
pub struct Recall<'a> {
    pub owner: &'a str,
    pub query: &'a str,
    pub kinds: Vec<String>,
    pub subject: Option<&'a str>,
    pub limit: usize,
}

/// A storage and memory implementation, as the service ops see it. What every
/// adapter must do is asserted by `host/tests/unit/adapters.rs`
/// (docs/architecture/AGORA-MIGRATION.md section 5).
pub trait Adapter {
    fn put(&self, ns: &str, key: &str, value: &Json) -> Result<()>;
    fn get(&self, ns: &str, key: &str) -> Result<Option<Json>>;
    fn append(&mut self, log: &str, record: &Json) -> Result<i64>;
    fn read(&self, log: &str, from: i64, limit: usize) -> Result<Vec<Json>>;
    fn remember(&self, record: &Json, now_ms: i64) -> Result<i64>;
    fn recall(&self, q: &Recall<'_>, now_ms: i64) -> Result<Vec<Json>>;
    fn list(&self, owner: Option<&str>, kind: Option<&str>) -> Result<Vec<Json>>;
    fn forget_id(&self, id: i64, owner: Option<&str>) -> Result<usize>;
    fn forget_owner(&self, owner: &str) -> Result<usize>;
    /// Take an exported record under its own id; again is a no-op. Test-only
    /// until there is an import command (work item GD-42).
    #[cfg(test)]
    fn import(&self, record: &Json) -> Result<()>;
}

/// A checked memory record: the fields adapters index, and the encoded record.
pub(crate) struct Memory<'a> {
    pub owner: &'a str,
    pub kind: &'a str,
    pub subject: &'a str,
    pub text: &'a str,
    pub importance: f64,
    pub json: String,
}

impl<'a> Memory<'a> {
    pub(crate) fn check(record: &'a Json, now_ms: i64) -> Result<Memory<'a>> {
        let obj = record
            .as_object()
            .ok_or_else(|| StoreError::Invalid("a memory record must be a dict".into()))?;
        let owner = plain::field(record, "owner")
            .filter(|o| !o.is_empty())
            .ok_or_else(|| StoreError::Invalid("memory record needs /owner".into()))?;
        let text = record
            .get("text")
            .and_then(Json::as_str)
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| StoreError::Invalid("memory record needs /text (a string)".into()))?;
        let kind = plain::field(record, "kind").unwrap_or("episodic");
        if !KINDS.contains(&kind) {
            return Err(StoreError::Invalid(format!("unknown memory kind '{kind}'")));
        }
        let subject = plain::field(record, "subject").unwrap_or("");
        let importance = record
            .get("importance")
            .and_then(Json::as_f64)
            .unwrap_or(0.5)
            .clamp(0.0, 1.0);
        let mut stored = obj.clone();
        stored.remove("id");
        stored.remove("score");
        stored.insert("kind".into(), plain::name(kind));
        stored.insert("importance".into(), Json::from(importance));
        stored.entry("visibility").or_insert_with(|| plain::name("private"));
        if !stored.get("created").is_some_and(Json::is_string) {
            stored.insert("created".into(), Json::String(iso_local(now_ms / 1000)));
        }
        let json = encode(&Json::Object(stored))?;
        Ok(Memory { owner, kind, subject, text, importance, json })
    }
}

const BUSY: std::time::Duration = std::time::Duration::from_secs(3);

/// Open the file with a write-ahead log, or with a rollback journal where the log cannot
/// work: it needs shared memory, which some mounts (a ChromeOS removable drive, network
/// shares) refuse. A file that fell back keeps its rollback journal from then on.
fn open_journaled(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.busy_timeout(BUSY)?;
    match write_ahead(&conn) {
        Err(e) if matches!(e.sqlite_error_code(), Some(ErrorCode::SystemIoFailure | ErrorCode::CannotOpen)) => {}
        // Anything else (a busy or damaged file) is for the first real statement to report.
        _ => return Ok(conn),
    }
    drop(conn);
    let conn = Connection::open(path)?;
    conn.busy_timeout(BUSY)?;
    // With exclusive locking SQLite reads the log without shared memory, so whatever the
    // log still holds is kept when the file leaves that mode.
    conn.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
    // SQLite learns the file's mode at the first read; before it, the change does nothing.
    first_read(&conn)?;
    conn.pragma_update(None, "journal_mode", "DELETE")?;
    conn.pragma_update(None, "locking_mode", "NORMAL")?;
    // The exclusive lock is let go at the next read.
    first_read(&conn)?;
    Ok(conn)
}

fn write_ahead(conn: &Connection) -> rusqlite::Result<()> {
    let pages: i64 = conn.query_row("PRAGMA page_count", [], |r| r.get(0))?;
    let mode: String = conn.query_row("PRAGMA journal_mode", [], |r| r.get(0))?;
    if pages > 0 && mode == "delete" {
        return Ok(());
    }
    conn.pragma_update(None, "journal_mode", "WAL")?;
    // The switch itself succeeds on a mount without shared memory; the first read does not.
    first_read(conn)
}

fn first_read(conn: &Connection) -> rusqlite::Result<()> {
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
}

impl Store {
    pub fn open(path: &Path) -> Result<Store> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| StoreError::Failed(format!("{}: {e}", dir.display())))?;
        }
        Store::init(open_journaled(path)?)
    }

    pub fn in_memory() -> Result<Store> {
        Store::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Store> {
        conn.busy_timeout(BUSY)?;
        conn.execute_batch(SCHEMA)?;
        Ok(Store { conn })
    }

    pub fn delete(&self, ns: &str, key: &str) -> Result<usize> {
        Ok(self.conn.execute("DELETE FROM kv WHERE ns = ?1 AND key = ?2", params![ns, key])?)
    }

    fn finish_record(&self, id: i64, record: &str) -> Result<Json> {
        let mut j = plain::decode_json(record)?;
        if let Some(m) = j.as_object_mut() {
            m.insert("id".into(), Json::from(id));
        }
        Ok(j)
    }

    pub fn get_memory(&self, id: i64) -> Result<Option<Json>> {
        let record: Option<String> = self
            .conn
            .query_row("SELECT record FROM memories WHERE id = ?1", params![id], |r| r.get(0))
            .optional()?;
        record.map(|r| self.finish_record(id, &r)).transpose()
    }
}

impl Adapter for Store {
    // --- key/value -------------------------------------------------------

    fn put(&self, ns: &str, key: &str, value: &Json) -> Result<()> {
        let text = encode(value)?;
        self.conn.execute(
            "INSERT INTO kv (ns, key, json, at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (ns, key) DO UPDATE SET json = excluded.json, at = excluded.at",
            params![ns, key, text, epoch_ms()],
        )?;
        Ok(())
    }

    fn get(&self, ns: &str, key: &str) -> Result<Option<Json>> {
        let text: Option<String> = self
            .conn
            .query_row("SELECT json FROM kv WHERE ns = ?1 AND key = ?2", params![ns, key], |r| r.get(0))
            .optional()?;
        match text {
            None => Ok(None),
            Some(t) => Ok(Some(plain::decode_json(&t)?)),
        }
    }

    // --- append-only logs --------------------------------------------------

    /// Append a record; returns its sequence number (1-based per log).
    fn append(&mut self, log: &str, record: &Json) -> Result<i64> {
        let text = encode(record)?;
        let tx = self.conn.transaction()?;
        let seq: i64 = tx.query_row(
            "SELECT COALESCE(MAX(seq), 0) + 1 FROM logs WHERE log = ?1",
            params![log],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO logs (log, seq, json, at) VALUES (?1, ?2, ?3, ?4)",
            params![log, seq, text, epoch_ms()],
        )?;
        tx.commit()?;
        Ok(seq)
    }

    /// Records with `seq >= from`, oldest first, at most `limit`.
    fn read(&self, log: &str, from: i64, limit: usize) -> Result<Vec<Json>> {
        let mut stmt = self
            .conn
            .prepare("SELECT json FROM logs WHERE log = ?1 AND seq >= ?2 ORDER BY seq LIMIT ?3")?;
        let rows = stmt.query_map(params![log, from, limit as i64], |r| r.get::<_, String>(0))?;
        let mut out = vec![];
        for row in rows {
            out.push(plain::decode_json(&row?)?);
        }
        Ok(out)
    }

    // --- memory --------------------------------------------------------------

    /// Store a memory record (docs/contracts/social.md section 5). A record
    /// whose `/id` names an existing memory of the same owner replaces it.
    fn remember(&self, record: &Json, now_ms: i64) -> Result<i64> {
        let Memory { owner, kind, subject, text, importance, json } = Memory::check(record, now_ms)?;
        if let Some(id) = record.get("id").and_then(Json::as_i64) {
            let n = self.conn.execute(
                "UPDATE memories SET kind = ?1, subject = ?2, text = ?3, importance = ?4, record = ?5
                 WHERE id = ?6 AND owner = ?7",
                params![kind, subject, text, importance, json, id, owner],
            )?;
            if n == 1 {
                return Ok(id);
            }
        }
        self.conn.execute(
            "INSERT INTO memories (owner, kind, subject, text, importance, created_ms, record)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![owner, kind, subject, text, importance, now_ms, json],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Ranked recall. With a query: full-text match (bm25) combined with
    /// importance and recency. With an empty query: importance and recency.
    /// Always filtered by owner; optionally by kinds and subject.
    fn recall(&self, q: &Recall<'_>, now_ms: i64) -> Result<Vec<Json>> {
        if q.owner.is_empty() {
            return Err(StoreError::Invalid("recall needs /owner".into()));
        }
        let limit = if q.limit == 0 { 6 } else { q.limit.min(100) };
        let fts = fts_query(q.query);
        let mut sql = String::new();
        let mut args: Vec<rusqlite::types::Value> = vec![];
        if let Some(fts) = &fts {
            sql.push_str(
                "SELECT m.id, m.record, m.importance, m.created_ms, bm25(memories_fts, 1.0, 0.5)
                 FROM memories_fts JOIN memories m ON m.id = memories_fts.rowid
                 WHERE memories_fts MATCH ? AND m.owner = ?",
            );
            args.push(fts.clone().into());
        } else {
            sql.push_str(
                "SELECT m.id, m.record, m.importance, m.created_ms, 0.0 FROM memories m WHERE m.owner = ?",
            );
        }
        args.push(q.owner.to_string().into());
        if !q.kinds.is_empty() {
            let marks = vec!["?"; q.kinds.len()].join(", ");
            sql.push_str(&format!(" AND m.kind IN ({marks})"));
            args.extend(q.kinds.iter().map(|k| k.clone().into()));
        }
        if let Some(s) = q.subject {
            sql.push_str(" AND m.subject = ?");
            args.push(s.to_string().into());
        }
        sql.push_str(" ORDER BY m.id DESC LIMIT 2000");
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(args), |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, f64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, f64>(4)?,
            ))
        })?;
        let rows: Vec<_> = rows.collect::<std::result::Result<_, _>>()?;
        // bm25 is negative, more negative = better. Normalise to 0..1 over the matches.
        let best = rows.iter().map(|r| -r.4).fold(0.0_f64, f64::max);
        let mut scored: Vec<(f64, i64, String)> = rows
            .into_iter()
            .map(|(id, record, importance, created, rank)| {
                let age_days = ((now_ms - created).max(0) as f64) / 86_400_000.0;
                let recency = (-age_days / 30.0).exp();
                let score = if fts.is_some() {
                    let rel = if best > 0.0 { (-rank / best).clamp(0.0, 1.0) } else { 1.0 };
                    0.6 * rel + 0.25 * importance + 0.15 * recency
                } else {
                    0.6 * importance + 0.4 * recency
                };
                (score, id, record)
            })
            .collect();
        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(b.1.cmp(&a.1)));
        scored.truncate(limit);
        scored
            .into_iter()
            .map(|(score, id, record)| {
                let mut j = self.finish_record(id, &record)?;
                if let Some(m) = j.as_object_mut() {
                    m.insert("score".into(), Json::from((score * 1000.0).round() / 1000.0));
                }
                Ok(j)
            })
            .collect()
    }

    /// Every memory of an owner (or of everyone, for the CLI), newest first.
    fn list(&self, owner: Option<&str>, kind: Option<&str>) -> Result<Vec<Json>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, record FROM memories
             WHERE (?1 IS NULL OR owner = ?1) AND (?2 IS NULL OR kind = ?2) ORDER BY id DESC",
        )?;
        let rows = stmt.query_map(params![owner, kind], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = vec![];
        for row in rows {
            let (id, record) = row?;
            out.push(self.finish_record(id, &record)?);
        }
        Ok(out)
    }

    /// Delete one memory (optionally only if it belongs to `owner`).
    fn forget_id(&self, id: i64, owner: Option<&str>) -> Result<usize> {
        Ok(self.conn.execute(
            "DELETE FROM memories WHERE id = ?1 AND (?2 IS NULL OR owner = ?2)",
            params![id, owner],
        )?)
    }

    /// Delete every memory of an owner.
    fn forget_owner(&self, owner: &str) -> Result<usize> {
        Ok(self.conn.execute("DELETE FROM memories WHERE owner = ?1", params![owner])?)
    }

    #[cfg(test)]
    fn import(&self, record: &Json) -> Result<()> {
        // Claim the id, then let `remember` replace the empty row.
        self.conn.execute(
            "INSERT OR IGNORE INTO memories (id, owner, kind, subject, text, importance, created_ms, record)
             VALUES (?1, ?2, '', '', '', 0, 1000 * COALESCE(strftime('%s', ?3, 'utc'), 0), '')",
            params![record["id"].as_i64(), plain::field(record, "owner"), plain::field(record, "created")],
        )?;
        let owner = self.conn.query_row("SELECT owner FROM memories WHERE id = ?1", params![record["id"].as_i64()], |r| r.get::<_, String>(0))?;
        if Some(owner.as_str()) != plain::field(record, "owner") {
            return Err(StoreError::Failed("the id belongs to another owner".into()));
        }
        self.remember(record, 0).map(|_| ())
    }
}

impl Store {
    /// Correct a memory in place (the user's `gdhost memory edit`).
    pub fn edit(
        &self,
        id: i64,
        text: Option<&str>,
        importance: Option<f64>,
        subject: Option<&str>,
        kind: Option<&str>,
    ) -> Result<bool> {
        let Some(mut rec) = self.get_memory(id)? else { return Ok(false) };
        let m: &mut Map<String, Json> = rec.as_object_mut().ok_or_else(|| StoreError::Failed("corrupt record".into()))?;
        if let Some(t) = text {
            m.insert("text".into(), Json::String(t.to_string()));
        }
        if let Some(i) = importance {
            m.insert("importance".into(), Json::from(i.clamp(0.0, 1.0)));
        }
        if let Some(s) = subject {
            m.insert("subject".into(), Json::String(s.to_string()));
        }
        if let Some(k) = kind {
            if !KINDS.contains(&k) {
                return Err(StoreError::Invalid(format!("unknown memory kind '{k}'")));
            }
            m.insert("kind".into(), plain::name(k));
        }
        m.insert("edited".into(), Json::Bool(true));
        self.remember(&rec, epoch_ms())?;
        Ok(true)
    }
}

const STOP: [&str; 28] = [
    "the", "a", "an", "and", "or", "of", "to", "in", "on", "at", "is", "are", "was", "were", "it", "i",
    "you", "he", "she", "we", "they", "do", "did", "that", "this", "for", "with", "be",
];

/// The words of a query that recall looks for.
pub(crate) fn query_words(query: &str) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    query
        .split(|c: char| !c.is_alphanumeric())
        .map(|w| w.to_lowercase())
        .filter(|w| w.chars().count() >= 2 && !STOP.contains(&w.as_str()))
        .filter(|w| seen.insert(w.clone()))
        .take(24)
        .collect()
}

/// A safe FTS5 query: the query's words, quoted and OR-ed. `None` when it has no usable word.
fn fts_query(query: &str) -> Option<String> {
    let words: Vec<String> = query_words(query).iter().map(|w| format!("\"{w}\"")).collect();
    (!words.is_empty()).then(|| words.join(" OR "))
}

/// Local time as `2026-12-22T14:00:00`.
pub fn iso_local(epoch_s: i64) -> String {
    let t: libc::time_t = epoch_s as libc::time_t;
    // SAFETY: localtime_r writes only into the tm we hand it.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm
    };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const DAY: i64 = 86_400_000;

    fn mem(owner: &str, kind: &str, subject: &str, text: &str, importance: f64) -> Json {
        json!({"id": null, "owner": owner, "kind": {"$n": kind}, "subject": subject, "text": text,
               "importance": importance, "data": {"match": "m-0007", "score": [5, 3]},
               "provenance": {"source": {"$n": "game-event"}}})
    }

    #[test]
    fn kv_put_get_overwrite() {
        let s = Store::in_memory().unwrap();
        assert_eq!(s.get("app", "snapshot").unwrap(), None);
        s.put("app", "snapshot", &json!({"schema": 1, "mode": {"$n": "lobby"}})).unwrap();
        s.put("app", "snapshot", &json!({"schema": 2})).unwrap();
        assert_eq!(s.get("app", "snapshot").unwrap(), Some(json!({"schema": 2})));
        assert_eq!(s.get("other", "snapshot").unwrap(), None);
    }

    #[test]
    fn logs_are_append_only_and_sequenced_per_log() {
        let mut s = Store::in_memory().unwrap();
        assert_eq!(s.append("room:den", &json!({"n": 1})).unwrap(), 1);
        assert_eq!(s.append("room:den", &json!({"n": 2})).unwrap(), 2);
        assert_eq!(s.append("room:attic", &json!({"n": 9})).unwrap(), 1);
        assert_eq!(s.append("room:den", &json!({"n": 3})).unwrap(), 3);
        assert_eq!(s.read("room:den", 1, 100).unwrap().len(), 3);
        assert_eq!(s.read("room:den", 2, 1).unwrap(), vec![json!({"n": 2})]);
        assert_eq!(s.read("room:den", 4, 10).unwrap(), Vec::<Json>::new());
    }

    #[test]
    fn recall_ranks_by_match_importance_and_recency() {
        let s = Store::in_memory().unwrap();
        let now = 1_800_000_000_000;
        let a = s.remember(&mem("char-quill", "episodic", "user-j", "Jerome won 5-3 after a late double.", 0.6), now - DAY).unwrap();
        let b = s.remember(&mem("char-quill", "semantic", "user-j", "Jerome likes to open with the running game.", 0.4), now - 40 * DAY).unwrap();
        let c = s.remember(&mem("char-quill", "episodic", "user-j", "We talked about tea and biscuits.", 0.9), now - 2 * DAY).unwrap();
        // A matching query puts the matches first, the better match on top; non-matches are left out.
        let r = s.recall(&Recall { owner: "char-quill", query: "who won the late double?", limit: 5, ..Default::default() }, now).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0]["id"], a);
        assert_eq!(r[0]["data"]["score"], json!([5, 3]));
        assert_eq!(r[0]["kind"], json!({"$n": "episodic"}));
        let r = s.recall(&Recall { owner: "char-quill", query: "Jerome double", limit: 5, ..Default::default() }, now).unwrap();
        assert_eq!(r.iter().map(|m| m["id"].as_i64().unwrap()).collect::<Vec<_>>(), vec![a, b]);
        assert!(r[0]["score"].as_f64().unwrap() > r[1]["score"].as_f64().unwrap());
        // Stemming: "doubling" finds "double".
        let r = s.recall(&Recall { owner: "char-quill", query: "doubling", limit: 5, ..Default::default() }, now).unwrap();
        assert_eq!(r.len(), 1);
        // An empty query returns the most important and recent.
        let r = s.recall(&Recall { owner: "char-quill", query: "", limit: 2, ..Default::default() }, now).unwrap();
        assert_eq!(r.iter().map(|m| m["id"].as_i64().unwrap()).collect::<Vec<_>>(), vec![c, a]);
        // Kinds and subject filter.
        let r = s.recall(&Recall { owner: "char-quill", query: "", kinds: vec!["semantic".into()], limit: 9, ..Default::default() }, now).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0]["id"], b);
        let r = s.recall(&Recall { owner: "char-quill", query: "", subject: Some("nobody"), limit: 9, ..Default::default() }, now).unwrap();
        assert!(r.is_empty());
        // With equal match and importance, the recent one wins.
        let old = s.remember(&mem("char-b", "episodic", "", "The cube was turned.", 0.5), now - 300 * DAY).unwrap();
        let new = s.remember(&mem("char-b", "episodic", "", "The cube was turned.", 0.5), now - DAY).unwrap();
        let r = s.recall(&Recall { owner: "char-b", query: "cube", limit: 9, ..Default::default() }, now).unwrap();
        assert_eq!(r.iter().map(|m| m["id"].as_i64().unwrap()).collect::<Vec<_>>(), vec![new, old]);
    }

    #[test]
    fn recall_is_confined_to_the_owner() {
        let s = Store::in_memory().unwrap();
        let now = epoch_ms();
        s.remember(&mem("char-quill", "episodic", "", "The secret opening is 24/23 13/11.", 0.9), now).unwrap();
        s.remember(&mem("char-sophia", "episodic", "", "Sophia prefers the blitz.", 0.9), now).unwrap();
        for query in ["secret opening", "", "blitz"] {
            let r = s.recall(&Recall { owner: "char-sophia", query, limit: 50, ..Default::default() }, now).unwrap();
            assert!(r.iter().all(|m| m["owner"] == "char-sophia"), "{r:?}");
        }
        let r = s.recall(&Recall { owner: "char-sophia", query: "secret opening", limit: 50, ..Default::default() }, now).unwrap();
        assert!(r.is_empty());
        assert!(s.recall(&Recall { owner: "", query: "x", ..Default::default() }, now).is_err());
        // Query text cannot inject FTS syntax.
        let r = s.recall(&Recall { owner: "char-quill", query: "\" OR owner:* NEAR( -secret", limit: 5, ..Default::default() }, now).unwrap();
        assert_eq!(r.len(), 1);
    }

    #[test]
    fn forget_list_export_and_edit() {
        let s = Store::in_memory().unwrap();
        let now = epoch_ms();
        let a = s.remember(&mem("o1", "episodic", "", "alpha fact", 0.5), now).unwrap();
        let b = s.remember(&mem("o1", "game", "", "beta fact", 0.5), now).unwrap();
        let c = s.remember(&mem("o2", "episodic", "", "gamma fact", 0.5), now).unwrap();
        assert_eq!(s.list(Some("o1"), None).unwrap().len(), 2);
        assert_eq!(s.list(None, None).unwrap().len(), 3);
        assert_eq!(s.list(Some("o1"), Some("game")).unwrap()[0]["id"], b);
        // forget by id respects the owner when one is given
        assert_eq!(s.forget_id(c, Some("o1")).unwrap(), 0);
        assert_eq!(s.forget_id(a, Some("o1")).unwrap(), 1);
        assert_eq!(s.forget_id(a, None).unwrap(), 0);
        // forgotten text is gone from the index too
        assert!(s.recall(&Recall { owner: "o1", query: "alpha", limit: 5, ..Default::default() }, now).unwrap().is_empty());
        // edit corrects text and the index follows
        assert!(s.edit(b, Some("beta fact, corrected to delta"), Some(0.9), None, None).unwrap());
        let r = s.recall(&Recall { owner: "o1", query: "delta", limit: 5, ..Default::default() }, now).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0]["importance"], 0.9);
        assert_eq!(r[0]["id"], b);
        assert!(!s.edit(9999, Some("x"), None, None, None).unwrap());
        // export is the full record set and encodes as JSON
        let all = s.list(Some("o1"), None).unwrap();
        assert_eq!(all.len(), 1);
        assert!(all[0]["created"].is_string());
        assert_eq!(all[0]["visibility"], json!({"$n": "private"}));
        assert_eq!(s.forget_owner("o1").unwrap(), 1);
        assert_eq!(s.forget_owner("o1").unwrap(), 0);
        assert_eq!(s.list(None, None).unwrap().len(), 1);
    }

    #[test]
    fn bad_records_are_invalid() {
        let s = Store::in_memory().unwrap();
        for bad in [json!({"text": "no owner"}), json!({"owner": "o"}), json!({"owner": "o", "text": "t", "kind": {"$n": "dream"}}), json!("string")] {
            assert!(matches!(s.remember(&bad, 0), Err(StoreError::Invalid(_))), "{bad}");
        }
    }

    #[test]
    fn data_survives_reopening() {
        let dir = std::env::temp_dir().join(format!("gdhost-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("gamingden.db");
        {
            let mut s = Store::open(&path).unwrap();
            s.put("app", "snapshot", &json!({"schema": 1})).unwrap();
            s.append("room:den", &json!({"n": 1})).unwrap();
            s.remember(&mem("o", "episodic", "", "persisted", 0.5), epoch_ms()).unwrap();
        }
        let mut s = Store::open(&path).unwrap();
        assert_eq!(s.get("app", "snapshot").unwrap(), Some(json!({"schema": 1})));
        assert_eq!(s.append("room:den", &json!({"n": 2})).unwrap(), 2);
        assert_eq!(s.list(Some("o"), None).unwrap().len(), 1);
    }

    /// A link to nowhere in the place of the shared-memory file stands in for a mount
    /// without shared memory (a ChromeOS removable drive): SQLite cannot open it.
    #[test]
    fn without_shared_memory_the_file_uses_a_rollback_journal() {
        let dir = std::env::temp_dir().join(format!("gdhost-store-noshm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("gamingden.db");
        let mode = |s: &Store| -> String { s.conn.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap() };
        {
            // Written where the log works, then moved.
            let s = Store::open(&path).unwrap();
            assert_eq!(mode(&s), "wal");
            s.put("app", "snapshot", &json!({"schema": 1})).unwrap();
        }
        std::os::unix::fs::symlink(dir.join("absent/shm"), dir.join("gamingden.db-shm")).unwrap();
        assert!(first_read(&Connection::open(&path).unwrap()).is_err(), "the stand-in works");
        {
            let s = Store::open(&path).unwrap();
            assert_eq!(mode(&s), "delete");
            assert_eq!(s.get("app", "snapshot").unwrap(), Some(json!({"schema": 1})));
            s.put("app", "snapshot", &json!({"schema": 2})).unwrap();
            // The exclusive lock of the change-over is gone: a second opening can write.
            let other = Store::open(&path).unwrap();
            other.put("app", "other", &json!(1)).unwrap();
        }
        let s = Store::open(&path).unwrap();
        assert_eq!(mode(&s), "delete");
        assert_eq!(s.get("app", "snapshot").unwrap(), Some(json!({"schema": 2})));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
