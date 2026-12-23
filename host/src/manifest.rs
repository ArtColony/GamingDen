//! Package discovery (contract section 7). Reads `manifest.toml` only;
//! nothing in a package runs here.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value as Json};

/// Package directories under a root, with the kind each holds.
pub const KIND_DIRS: [(&str, &str); 5] = [
    ("games", "game"),
    ("personas", "persona"),
    ("rooms", "room"),
    ("themes", "theme"),
    ("policies", "policy"),
];

#[derive(Debug, Clone)]
pub struct Package {
    pub id: String,
    pub kind: String,
    pub version: String,
    pub name: String,
    pub summary: String,
    pub tags: Vec<String>,
    /// `/root` as the app sees it: `games/backgammon/` under the application
    /// root, an absolute path with a trailing slash for a user package.
    pub root: String,
    pub dir: PathBuf,
    pub manifest: toml::Table,
}

#[derive(Debug, Clone)]
pub struct Invalid {
    pub dir: PathBuf,
    pub reason: String,
}

#[derive(Debug, Default, Clone)]
pub struct Scan {
    pub packages: Vec<Package>,
    pub invalid: Vec<Invalid>,
}

/// Scan the application root, then the user package directory.
pub fn scan(app_root: &Path, user_dir: Option<&Path>) -> Scan {
    let mut out = Scan::default();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut roots: Vec<(&Path, bool)> = vec![(app_root, false)];
    if let Some(u) = user_dir {
        roots.push((u, true));
    }
    for (root, is_user) in roots {
        for (dir_name, kind) in KIND_DIRS {
            let kind_root = root.join(dir_name);
            let Ok(read) = std::fs::read_dir(&kind_root) else { continue };
            let mut dirs: Vec<PathBuf> = read
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.join("manifest.toml").exists() || p.is_dir())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| !n.starts_with('.'))
                })
                .collect();
            dirs.sort();
            for dir in dirs {
                if !dir.join("manifest.toml").exists() {
                    // A directory with no manifest is not a package; say nothing for
                    // an empty placeholder, flag anything else.
                    continue;
                }
                let leaf = dir.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                let root_text = if is_user {
                    format!("{}/", dir.display())
                } else {
                    format!("{dir_name}/{leaf}/")
                };
                match load_package(&kind_root, &dir, kind, root_text) {
                    Ok(p) => {
                        if seen.insert((p.kind.clone(), p.id.clone())) {
                            out.packages.push(p);
                        } else {
                            out.invalid.push(Invalid {
                                dir,
                                reason: format!(
                                    "duplicate {} id '{}' (an earlier package wins)",
                                    p.kind, p.id
                                ),
                            });
                        }
                    }
                    Err(reason) => out.invalid.push(Invalid { dir, reason }),
                }
            }
        }
    }
    out
}

fn valid_id(id: &str) -> bool {
    (1..=40).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn parse_version(v: &str) -> Option<[u64; 3]> {
    let core = v.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let out = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(out)
}

/// Does `version` satisfy a simple semver range (`>=0.8.0`, `^0.8`, `0.8.0`, `>=0.8, <0.9`)?
pub fn version_satisfies(version: &str, range: &str) -> Result<bool, String> {
    let have = parse_version(version).ok_or_else(|| format!("bad version '{version}'"))?;
    let partial = |s: &str| -> Option<[u64; 3]> {
        let mut out = [0u64; 3];
        let mut n = 0;
        for (i, part) in s.trim().split('.').enumerate() {
            if i >= 3 {
                return None;
            }
            out[i] = part.parse().ok()?;
            n += 1;
        }
        (n > 0).then_some(out)
    };
    for clause in range.split(',') {
        let c = clause.trim();
        if c.is_empty() || c == "*" {
            continue;
        }
        let (op, rest) = ["^", "~", ">=", "<=", ">", "<", "="]
            .iter()
            .find_map(|op| c.strip_prefix(op).map(|r| (*op, r)))
            .unwrap_or(("^", c));
        let want = partial(rest).ok_or_else(|| format!("bad version range '{range}'"))?;
        let ok = match op {
            ">=" => have >= want,
            "<=" => have <= want,
            ">" => have > want,
            "<" => have < want,
            "=" => have == want,
            "~" => have >= want && have[0] == want[0] && have[1] == want[1],
            _ => {
                // caret: compatible within the leftmost non-zero component
                have >= want
                    && if want[0] > 0 {
                        have[0] == want[0]
                    } else {
                        have[0] == 0 && have[1] == want[1]
                    }
            }
        };
        if !ok {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Parse and validate one package directory.
pub fn load_package(
    kind_root: &Path,
    dir: &Path,
    expect_kind: &str,
    root_text: String,
) -> Result<Package, String> {
    // The package directory itself must not be a link out of its root.
    let canon_root = kind_root
        .canonicalize()
        .map_err(|e| format!("cannot resolve {}: {e}", kind_root.display()))?;
    let canon_dir = dir
        .canonicalize()
        .map_err(|e| format!("cannot resolve package directory: {e}"))?;
    if !canon_dir.starts_with(&canon_root) {
        return Err("package directory is a symlink that leaves the package root".into());
    }
    // Nor may the manifest: a parse error quotes the line it fails on, so reading a link
    // to a file outside the package would put a line of that file in the message.
    let path = dir.join("manifest.toml");
    let canon_manifest = path.canonicalize().map_err(|e| format!("manifest.toml: {e}"))?;
    if !canon_manifest.starts_with(&canon_dir) {
        return Err("manifest.toml is a symlink that leaves the package".into());
    }
    let path = canon_manifest;
    let meta = std::fs::metadata(&path).map_err(|e| format!("manifest.toml: {e}"))?;
    if meta.len() > 256 * 1024 {
        return Err("manifest.toml is larger than 256 KiB".into());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("manifest.toml: {e}"))?;
    let table: toml::Table = text.parse().map_err(|e| format!("manifest.toml: {e}"))?;
    let pkg = table
        .get("package")
        .and_then(|p| p.as_table())
        .ok_or("missing [package] table")?;
    let req_str = |key: &str| -> Result<String, String> {
        pkg.get(key)
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| format!("[package] {key} is missing or not a string"))
    };
    let id = req_str("id")?;
    if !valid_id(&id) {
        return Err(format!("id '{id}' does not match [a-z0-9_-]{{1,40}}"));
    }
    let kind = req_str("kind")?;
    if !["app", "game", "persona", "room", "theme", "policy"].contains(&kind.as_str()) {
        return Err(format!("unknown kind '{kind}'"));
    }
    if kind != expect_kind {
        return Err(format!("kind '{kind}' in a directory for kind '{expect_kind}'"));
    }
    let version = req_str("version")?;
    if parse_version(&version).is_none() {
        return Err(format!("version '{version}' is not MAJOR.MINOR.PATCH"));
    }
    let name = req_str("name")?;
    if name.trim().is_empty() {
        return Err("[package] name is empty".into());
    }
    let summary = pkg.get("summary").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let tags = match pkg.get("tags") {
        None => vec![],
        Some(t) => t
            .as_array()
            .and_then(|a| a.iter().map(|x| x.as_str().map(str::to_string)).collect::<Option<Vec<_>>>())
            .ok_or("[package] tags must be an array of strings")?,
    };
    let entry = req_str("entry")?;
    check_entry(&canon_dir, dir, &entry)?;

    let requires = table
        .get("requires")
        .and_then(|r| r.as_table())
        .ok_or("missing [requires] table")?;
    match requires.get("contract").and_then(|c| c.as_integer()) {
        Some(c) if c == crate::CONTRACT => {}
        Some(c) => {
            return Err(format!(
                "requires contract {c}, this host implements contract {}",
                crate::CONTRACT
            ));
        }
        None => return Err("[requires] contract is missing or not an integer".into()),
    }
    if let Some(range) = requires.get("pscat") {
        let range = range.as_str().ok_or("[requires] pscat must be a string")?;
        if !version_satisfies(crate::PSCAT_VERSION, range)? {
            return Err(format!(
                "requires pscat {range}, this host has {}",
                crate::PSCAT_VERSION
            ));
        }
    }
    for key in ["extensions", "services"] {
        if let Some(v) = requires.get(key) {
            let ok = v.as_array().is_some_and(|a| a.iter().all(|x| x.is_str()));
            if !ok {
                return Err(format!("[requires] {key} must be an array of strings"));
            }
        }
    }
    if let Some(ext) = requires.get("extensions").and_then(|v| v.as_array()) {
        for e in ext.iter().filter_map(|x| x.as_str()) {
            if !relative_clean(e) {
                return Err(format!("[requires] extension '{e}' is not a clean relative path"));
            }
        }
    }
    if let Some(p) = requires.get("packages") {
        let t = p.as_table().ok_or("[requires] packages must be a table")?;
        for (dep, range) in t {
            if !valid_id(dep) {
                return Err(format!("[requires] packages: bad id '{dep}'"));
            }
            let range = range.as_str().ok_or("[requires] packages values must be strings")?;
            version_satisfies("0.0.0", range)?;
        }
    }
    if let Some(state) = table.get("state") {
        let ok = state
            .as_table()
            .is_some_and(|t| t.get("schema").is_none_or(|s| s.is_integer()));
        if !ok {
            return Err("[state] schema must be an integer".into());
        }
    }
    Ok(Package {
        id,
        kind,
        version,
        name,
        summary,
        tags,
        root: root_text,
        dir: dir.to_path_buf(),
        manifest: table,
    })
}

/// A relative path with no `..`, no root and no empty parts.
fn relative_clean(p: &str) -> bool {
    !p.is_empty()
        && !p.contains('\0')
        && !p.contains('\\')
        && Path::new(p).components().all(|c| matches!(c, Component::Normal(_)))
}

fn check_entry(canon_dir: &Path, dir: &Path, entry: &str) -> Result<(), String> {
    if !relative_clean(entry) {
        return Err(format!(
            "entry '{entry}' must be a relative path inside the package (no '..', not absolute)"
        ));
    }
    let full = dir.join(entry);
    let canon = full
        .canonicalize()
        .map_err(|_| format!("entry '{entry}' does not exist"))?;
    if !canon.starts_with(canon_dir) {
        return Err(format!("entry '{entry}' is a symlink that leaves the package"));
    }
    if !canon.is_file() {
        return Err(format!("entry '{entry}' is not a file"));
    }
    Ok(())
}

fn toml_to_json(v: &toml::Value) -> Json {
    match v {
        toml::Value::String(s) => Json::String(s.clone()),
        toml::Value::Integer(i) => Json::from(*i),
        toml::Value::Float(f) => serde_json::Number::from_f64(*f).map(Json::Number).unwrap_or(Json::Null),
        toml::Value::Boolean(b) => Json::Bool(*b),
        toml::Value::Datetime(d) => Json::String(d.to_string()),
        toml::Value::Array(a) => Json::Array(a.iter().map(toml_to_json).collect()),
        toml::Value::Table(t) => Json::Object(t.iter().map(|(k, v)| (k.clone(), toml_to_json(v))).collect()),
    }
}

impl Package {
    /// The manifest as the app receives it (plain-data JSON mapping): every
    /// table of manifest.toml under its own name, the `[package]` fields also
    /// at the top level, and `/root`. TOML strings stay strings.
    pub fn to_json(&self) -> Json {
        let mut m = Map::new();
        for (k, v) in &self.manifest {
            m.insert(k.clone(), toml_to_json(v));
        }
        if let Some(pkg) = self.manifest.get("package").and_then(|p| p.as_table()) {
            for (k, v) in pkg {
                m.entry(k.clone()).or_insert_with(|| toml_to_json(v));
            }
        }
        m.entry("summary").or_insert_with(|| Json::String(String::new()));
        m.entry("tags").or_insert_with(|| Json::Array(vec![]));
        m.insert("root".into(), Json::String(self.root.clone()));
        Json::Object(m)
    }

    /// All terms match id, name, summary or tags, case-insensitively.
    pub fn matches(&self, terms: &[String]) -> bool {
        let hay = format!(
            "{}\n{}\n{}\n{}",
            self.id,
            self.name,
            self.summary,
            self.tags.join("\n")
        )
        .to_lowercase();
        terms.iter().all(|t| hay.contains(&t.to_lowercase()))
    }
}

/// `/catalog` as mapped JSON.
pub fn catalog_json(scan: &Scan) -> Json {
    Json::Array(scan.packages.iter().map(Package::to_json).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gdhost-manifest-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn manifest(id: &str, kind: &str, entry: &str) -> String {
        format!(
            "[package]\nid = \"{id}\"\nkind = \"{kind}\"\nversion = \"0.1.0\"\nname = \"Test {id}\"\n\
             summary = \"A test package about dice.\"\ntags = [\"board\", \"Two-Player\"]\n\
             license = \"MIT\"\nentry = \"{entry}\"\n\n[requires]\ncontract = 1\npscat = \">=0.8.0\"\n\
             extensions = [\"lib/oop.ps\"]\nservices = []\n\n[state]\nschema = 1\n\n[game]\nplayers = 2\n"
        )
    }

    fn make(root: &Path, kind_dir: &str, dir: &str, text: &str, entry: Option<&str>) -> PathBuf {
        let d = root.join(kind_dir).join(dir);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("manifest.toml"), text).unwrap();
        if let Some(e) = entry {
            fs::write(d.join(e), "% entry\n").unwrap();
        }
        d
    }

    #[test]
    fn valid_package_becomes_a_dict_with_root() {
        let root = tmp("valid");
        make(&root, "games", "backgammon", &manifest("backgammon", "game", "game.ps"), Some("game.ps"));
        let scan = scan(&root, None);
        assert!(scan.invalid.is_empty(), "{:?}", scan.invalid);
        assert_eq!(scan.packages.len(), 1);
        let j = scan.packages[0].to_json();
        assert_eq!(j["root"], "games/backgammon/");
        assert_eq!(j["id"], "backgammon");
        assert_eq!(j["package"]["entry"], "game.ps");
        assert_eq!(j["requires"]["contract"], 1);
        assert_eq!(j["game"]["players"], 2);
        assert_eq!(j["state"]["schema"], 1);
        assert!(scan.packages[0].matches(&["DICE".into(), "two-player".into()]));
        assert!(!scan.packages[0].matches(&["dice".into(), "chess".into()]));
    }

    #[test]
    fn bad_manifests_are_skipped_with_reasons() {
        let root = tmp("bad");
        make(&root, "games", "a", &manifest("Bad_ID", "game", "game.ps"), Some("game.ps"));
        make(&root, "games", "b", &manifest("b", "game", "../a/game.ps"), Some("game.ps"));
        make(&root, "games", "c", &manifest("c", "game", "/etc/hosts"), Some("game.ps"));
        make(&root, "games", "d", &manifest("d", "game", "missing.ps"), None);
        make(&root, "games", "e", &manifest("e", "persona", "game.ps"), Some("game.ps"));
        make(&root, "games", "f", &manifest("f", "game", "game.ps").replace("contract = 1", "contract = 2"), Some("game.ps"));
        make(&root, "games", "g", &manifest("g", "game", "game.ps").replace(">=0.8.0", ">=0.9.0"), Some("game.ps"));
        make(&root, "games", "h", "this is not toml [", Some("game.ps"));
        make(&root, "games", "i", &manifest("i", "game", "game.ps").replace("0.1.0", "one"), Some("game.ps"));
        make(&root, "games", "ok", &manifest("ok", "game", "game.ps"), Some("game.ps"));
        make(&root, "games", "ok2", &manifest("ok", "game", "game.ps"), Some("game.ps"));
        let scan = scan(&root, None);
        let ids: Vec<_> = scan.packages.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["ok"]);
        assert_eq!(scan.invalid.len(), 10, "{:#?}", scan.invalid);
        let reason = |leaf: &str| {
            scan.invalid
                .iter()
                .find(|i| i.dir.file_name().unwrap() == leaf)
                .map(|i| i.reason.clone())
                .unwrap()
        };
        assert!(reason("a").contains("does not match"));
        assert!(reason("b").contains("relative path inside the package"));
        assert!(reason("c").contains("relative path inside the package"));
        assert!(reason("d").contains("does not exist"));
        assert!(reason("e").contains("kind"));
        assert!(reason("f").contains("contract"));
        assert!(reason("g").contains("pscat"));
        assert!(reason("i").contains("MAJOR.MINOR.PATCH"));
        assert!(reason("ok2").contains("duplicate"));
    }

    #[test]
    fn symlinks_cannot_leave_the_package() {
        let root = tmp("symlink");
        let outside = root.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.ps"), "% secret\n").unwrap();
        // entry is a symlink to a file outside the package
        let d = make(&root, "games", "linkentry", &manifest("linkentry", "game", "game.ps"), None);
        std::os::unix::fs::symlink(outside.join("secret.ps"), d.join("game.ps")).unwrap();
        // entry goes through a directory symlink that leaves the package
        let d2 = make(&root, "games", "linkdir", &manifest("linkdir", "game", "sub/secret.ps"), None);
        std::os::unix::fs::symlink(&outside, d2.join("sub")).unwrap();
        // the whole package directory is a symlink out of games/
        let real = root.join("elsewhere");
        fs::create_dir_all(&real).unwrap();
        fs::write(real.join("manifest.toml"), manifest("away", "game", "game.ps")).unwrap();
        fs::write(real.join("game.ps"), "% entry\n").unwrap();
        std::os::unix::fs::symlink(&real, root.join("games").join("away")).unwrap();
        // the manifest is a symlink to a file outside; no line of it may be quoted
        fs::write(outside.join("secret.txt"), "hidden:line\n").unwrap();
        let d4 = root.join("games").join("manlink");
        fs::create_dir_all(&d4).unwrap();
        std::os::unix::fs::symlink(outside.join("secret.txt"), d4.join("manifest.toml")).unwrap();
        // a symlink that stays inside the package is fine
        let d3 = make(&root, "games", "inside", &manifest("inside", "game", "game.ps"), None);
        fs::write(d3.join("real.ps"), "% entry\n").unwrap();
        std::os::unix::fs::symlink(d3.join("real.ps"), d3.join("game.ps")).unwrap();

        let scan = scan(&root, None);
        let ids: Vec<_> = scan.packages.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["inside"]);
        assert_eq!(scan.invalid.len(), 4);
        assert!(scan.invalid.iter().all(|i| i.reason.contains("symlink")), "{:#?}", scan.invalid);
        assert!(!scan.invalid.iter().any(|i| i.reason.contains("hidden")), "{:#?}", scan.invalid);
    }

    #[test]
    fn user_packages_come_after_and_get_absolute_roots() {
        let root = tmp("user-app");
        let user = tmp("user-dir");
        make(&root, "personas", "quill", &manifest("quill", "persona", "persona.ps"), Some("persona.ps"));
        make(&user, "personas", "quill", &manifest("quill", "persona", "persona.ps"), Some("persona.ps"));
        make(&user, "themes", "night", &manifest("night", "theme", "theme.ps"), Some("theme.ps"));
        let scan = scan(&root, Some(&user));
        assert_eq!(scan.packages.len(), 2);
        assert_eq!(scan.packages[0].root, "personas/quill/");
        assert!(scan.packages[1].root.starts_with('/') && scan.packages[1].root.ends_with("/themes/night/"));
        assert_eq!(scan.invalid.len(), 1);
    }

    #[test]
    fn version_ranges() {
        assert!(version_satisfies("0.8.0", ">=0.8.0").unwrap());
        assert!(version_satisfies("0.8.0", "^0.8").unwrap());
        assert!(version_satisfies("0.8.0", "0.8.0").unwrap());
        assert!(version_satisfies("0.8.0", ">=0.7, <0.9").unwrap());
        assert!(!version_satisfies("0.8.0", ">=0.9.0").unwrap());
        assert!(!version_satisfies("0.8.0", "^0.7").unwrap());
        assert!(version_satisfies("0.8.0", "nonsense").is_err());
    }
}
