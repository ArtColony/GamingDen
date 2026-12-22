//! Plain data (contract section 6) and its JSON form.
//!
//! Integers, reals, booleans, null, strings, literal names, arrays and
//! dictionaries, nested at most 16 deep and at most 4 MiB encoded. Names are
//! `{"$n":"x"}`, strings are JSON strings, dicts are objects. One extension:
//! a string that is not valid UTF-8 is `{"$b":"<hex>"}` so no byte is lost.

use pscat::host::Value;
use serde_json::{Map, Value as Json};

pub const MAX_DEPTH: usize = 16;
pub const MAX_BYTES: usize = 4 << 20;

#[derive(Debug, Clone, PartialEq)]
pub enum PlainError {
    /// Containers nested deeper than [`MAX_DEPTH`].
    Depth,
    /// More than [`MAX_BYTES`] encoded.
    Size(usize),
    /// A procedure, file, mark, object or non-finite real.
    NotPlain(String),
    /// Text that is not JSON.
    Syntax(String),
}

impl std::fmt::Display for PlainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlainError::Depth => write!(f, "plain data nested deeper than {MAX_DEPTH}"),
            PlainError::Size(n) => write!(f, "plain data is {n} bytes encoded (limit {MAX_BYTES})"),
            PlainError::NotPlain(what) => write!(f, "not plain data: {what}"),
            PlainError::Syntax(e) => write!(f, "invalid JSON: {e}"),
        }
    }
}
impl std::error::Error for PlainError {}

/// A PostScript value as JSON in the persisted mapping.
pub fn to_json(v: &Value) -> Result<Json, PlainError> {
    to_json_at(v, 0)
}

fn to_json_at(v: &Value, depth: usize) -> Result<Json, PlainError> {
    Ok(match v {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::from(*i),
        Value::Real(r) => serde_json::Number::from_f64(*r)
            .map(Json::Number)
            .ok_or_else(|| PlainError::NotPlain("a real that is not finite".into()))?,
        Value::Name(n) => {
            let mut m = Map::new();
            m.insert("$n".into(), Json::String(n.clone()));
            Json::Object(m)
        }
        Value::String(bytes) => match std::str::from_utf8(bytes) {
            Ok(s) => Json::String(s.to_string()),
            Err(_) => {
                let mut m = Map::new();
                let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
                m.insert("$b".into(), Json::String(hex));
                Json::Object(m)
            }
        },
        Value::Array(items) => {
            if depth >= MAX_DEPTH {
                return Err(PlainError::Depth);
            }
            Json::Array(
                items
                    .iter()
                    .map(|i| to_json_at(i, depth + 1))
                    .collect::<Result<_, _>>()?,
            )
        }
        Value::Dict(entries) => {
            if depth >= MAX_DEPTH {
                return Err(PlainError::Depth);
            }
            let mut m = Map::new();
            for (k, val) in entries {
                m.insert(k.clone(), to_json_at(val, depth + 1)?);
            }
            Json::Object(m)
        }
        Value::Other(o) => return Err(PlainError::NotPlain(o.type_name().to_string())),
        _ => return Err(PlainError::NotPlain("unknown value".into())),
    })
}

/// JSON in the persisted mapping as a PostScript value. Nothing in it is
/// executable: names are literal, arrays are literal arrays.
pub fn from_json(j: &Json) -> Result<Value, PlainError> {
    from_json_at(j, 0)
}

fn from_json_at(j: &Json, depth: usize) -> Result<Value, PlainError> {
    Ok(match j {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => match n.as_i64() {
            Some(i) => Value::Int(i),
            None => Value::Real(n.as_f64().unwrap_or(0.0)),
        },
        Json::String(s) => Value::String(s.as_bytes().to_vec()),
        Json::Array(items) => {
            if depth >= MAX_DEPTH {
                return Err(PlainError::Depth);
            }
            Value::Array(
                items
                    .iter()
                    .map(|i| from_json_at(i, depth + 1))
                    .collect::<Result<_, _>>()?,
            )
        }
        Json::Object(m) => {
            if m.len() == 1 {
                if let Some(Json::String(n)) = m.get("$n") {
                    return Ok(Value::Name(n.clone()));
                }
                if let Some(Json::String(hex)) = m.get("$b") {
                    if let Some(bytes) = unhex(hex) {
                        return Ok(Value::String(bytes));
                    }
                }
            }
            if depth >= MAX_DEPTH {
                return Err(PlainError::Depth);
            }
            let mut entries = Vec::with_capacity(m.len());
            for (k, val) in m {
                entries.push((k.clone(), from_json_at(val, depth + 1)?));
            }
            Value::Dict(entries)
        }
    })
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// Encode for storage, enforcing depth and size.
pub fn encode(v: &Value) -> Result<String, PlainError> {
    encode_json(&to_json(v)?)
}

/// Encode already-mapped JSON, enforcing the size limit.
pub fn encode_json(j: &Json) -> Result<String, PlainError> {
    let s = serde_json::to_string(j).map_err(|e| PlainError::Syntax(e.to_string()))?;
    if s.len() > MAX_BYTES {
        return Err(PlainError::Size(s.len()));
    }
    Ok(s)
}

/// Decode stored text, enforcing size and depth.
pub fn decode(s: &str) -> Result<Value, PlainError> {
    from_json(&decode_json(s)?)
}

pub fn decode_json(s: &str) -> Result<Json, PlainError> {
    if s.len() > MAX_BYTES {
        return Err(PlainError::Size(s.len()));
    }
    let j: Json = serde_json::from_str(s).map_err(|e| PlainError::Syntax(e.to_string()))?;
    check_depth(&j, 0)?;
    Ok(j)
}

/// Depth check on mapped JSON (a `{"$n":..}` name is a leaf).
pub fn check_depth(j: &Json, depth: usize) -> Result<(), PlainError> {
    match j {
        Json::Array(a) => {
            if depth >= MAX_DEPTH {
                return Err(PlainError::Depth);
            }
            a.iter().try_for_each(|i| check_depth(i, depth + 1))
        }
        Json::Object(m) => {
            if is_name(j).is_some() {
                return Ok(());
            }
            if depth >= MAX_DEPTH {
                return Err(PlainError::Depth);
            }
            m.values().try_for_each(|i| check_depth(i, depth + 1))
        }
        _ => Ok(()),
    }
}

/// `{"$n":"x"}` as `x`.
pub fn is_name(j: &Json) -> Option<&str> {
    match j {
        Json::Object(m) if m.len() == 1 => m.get("$n").and_then(Json::as_str),
        _ => None,
    }
}

/// A name in the mapping.
pub fn name(n: &str) -> Json {
    let mut m = Map::new();
    m.insert("$n".into(), Json::String(n.to_string()));
    Json::Object(m)
}

/// The text of a JSON string or of a mapped name.
pub fn text(j: &Json) -> Option<&str> {
    j.as_str().or_else(|| is_name(j))
}

/// `obj[key]` as text (string or name).
pub fn field<'a>(obj: &'a Json, key: &str) -> Option<&'a str> {
    obj.get(key).and_then(text)
}

/// Mapped JSON as ordinary JSON for an outside API: names become strings.
pub fn natural(j: &Json) -> Json {
    match j {
        Json::Array(a) => Json::Array(a.iter().map(natural).collect()),
        Json::Object(m) => match is_name(j) {
            Some(n) => Json::String(n.to_string()),
            None => Json::Object(m.iter().map(|(k, v)| (k.clone(), natural(v))).collect()),
        },
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        Value::Dict(vec![
            ("schema".into(), Value::Int(1)),
            ("name".into(), Value::Name("backgammon".into())),
            ("title".into(), Value::String(b"Caf\xc3\xa9 (den)".to_vec())),
            ("ratio".into(), Value::Real(0.25)),
            ("whole".into(), Value::Real(2.0)),
            ("on".into(), Value::Bool(true)),
            ("none".into(), Value::Null),
            (
                "points".into(),
                Value::Array(vec![Value::Int(-3), Value::Real(1.5), Value::Name("bar".into())]),
            ),
            ("nested".into(), Value::Dict(vec![("k".into(), Value::Array(vec![]))])),
            ("raw".into(), Value::String(vec![0xff, 0x00, 0x41])),
        ])
    }

    fn same(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(x), Value::Bool(y)) => x == y,
            (Value::Int(x), Value::Int(y)) => x == y,
            (Value::Real(x), Value::Real(y)) => x == y,
            (Value::Name(x), Value::Name(y)) => x == y,
            (Value::String(x), Value::String(y)) => x == y,
            (Value::Array(x), Value::Array(y)) => {
                x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q))
            }
            (Value::Dict(x), Value::Dict(y)) => {
                x.len() == y.len()
                    && x.iter().all(|(k, v)| y.iter().any(|(k2, v2)| k == k2 && same(v, v2)))
            }
            _ => false,
        }
    }

    #[test]
    fn round_trip_keeps_types() {
        let v = sample();
        let text = encode(&v).unwrap();
        let back = decode(&text).unwrap();
        assert!(same(&v, &back), "{text}");
        // An integral real stays a real, an integer stays an integer.
        assert!(matches!(back.get("whole"), Some(Value::Real(r)) if *r == 2.0));
        assert!(matches!(back.get("schema"), Some(Value::Int(1))));
        // Names and strings stay apart.
        assert!(text.contains(r#""name":{"$n":"backgammon"}"#));
        assert!(matches!(back.get("title"), Some(Value::String(_))));
        // Encoding is stable.
        assert_eq!(encode(&back).unwrap(), text);
    }

    #[test]
    fn depth_is_enforced_both_ways() {
        let mut v = Value::Int(1);
        for _ in 0..MAX_DEPTH {
            v = Value::Array(vec![v]);
        }
        assert!(encode(&v).is_ok());
        let deeper = Value::Array(vec![v]);
        assert_eq!(encode(&deeper), Err(PlainError::Depth));
        let text = format!("{}1{}", "[".repeat(MAX_DEPTH + 1), "]".repeat(MAX_DEPTH + 1));
        assert_eq!(decode(&text).err(), Some(PlainError::Depth));
        let ok = format!("{}1{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
        assert!(decode(&ok).is_ok());
    }

    #[test]
    fn size_is_enforced() {
        let big = Value::String(vec![b'a'; MAX_BYTES + 1]);
        assert!(matches!(encode(&big), Err(PlainError::Size(_))));
        let text = format!("\"{}\"", "a".repeat(MAX_BYTES));
        assert!(matches!(decode(&text), Err(PlainError::Size(_))));
    }

    #[test]
    fn procedures_are_refused_and_nothing_decodes_executable() {
        let mut interp = pscat::Interp::new();
        interp.run_str("<< /p { 1 2 add } >>").unwrap();
        let v = interp.pop_value().unwrap();
        assert!(matches!(encode(&v), Err(PlainError::NotPlain(_))));
        assert!(matches!(encode(&Value::Real(f64::NAN)), Err(PlainError::NotPlain(_))));
        // Persisted text that looks like code is only ever a string or a literal name.
        let v = decode(r#"{"a":"quit","b":{"$n":"quit"},"c":["{ quit }"]}"#).unwrap();
        interp.push_value(&v).unwrap();
        interp.run_str("dup /b get xcheck exch /c get xcheck or").unwrap();
        assert_eq!(interp.pop_value().unwrap().as_bool(), Some(false));
    }

    #[test]
    fn natural_json_turns_names_into_strings() {
        let j = to_json(&sample()).unwrap();
        let n = natural(&j);
        assert_eq!(n["name"], Json::String("backgammon".into()));
        assert_eq!(n["points"][2], Json::String("bar".into()));
    }
}
