//! The `inference` service: one provider-agnostic `chat` over several adapters.
//!
//! Adapter choice (`GAMINGDEN_LLM`): `anthropic`, `openai` (any
//! OpenAI-compatible server, for example llama.cpp), `claude-cli`, `fake`,
//! `none`. HTTP goes through a `curl` child so a request can be killed; keys
//! travel in a config stream on curl's stdin, never in argv or in a log.

use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

use crate::plain;
use crate::proc::{self, Fail, RunError, Token};

pub const DEFAULT_ANTHROPIC_MODEL: &str = "claude-haiku-5-5";
const ANTHROPIC_VERSION: &str = "2023-06-01";

#[derive(Debug, Clone, PartialEq)]
pub struct ChatRequest {
    pub system: String,
    /// (role, content), role is `user` or `assistant`.
    pub messages: Vec<(String, String)>,
    pub max_tokens: u64,
    /// Tool definitions as ordinary JSON (`name`, `description`, `input_schema`).
    pub tools: Option<Json>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChatReply {
    pub text: String,
    /// `[{id, name, input}]`
    pub tool_calls: Vec<Json>,
}

pub trait ChatProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn chat(&self, req: &ChatRequest, token: &Token, deadline: Instant) -> Result<ChatReply, Fail>;
}

impl ChatRequest {
    /// Read the service payload (plain-data JSON mapping).
    pub fn from_payload(p: &Json) -> Result<ChatRequest, Fail> {
        let system = p.get("system").and_then(Json::as_str).unwrap_or("").to_string();
        let list = p
            .get("messages")
            .and_then(Json::as_array)
            .ok_or_else(|| Fail::invalid("chat needs /messages (an array)"))?;
        let mut messages = vec![];
        for m in list {
            let role = plain::field(m, "role").ok_or_else(|| Fail::invalid("a message needs /role"))?;
            if role != "user" && role != "assistant" {
                return Err(Fail::invalid(format!("unknown message role '{role}'")));
            }
            let content = m
                .get("content")
                .and_then(Json::as_str)
                .ok_or_else(|| Fail::invalid("a message needs /content (a string)"))?;
            messages.push((role.to_string(), content.to_string()));
        }
        if messages.is_empty() {
            return Err(Fail::invalid("chat needs at least one message"));
        }
        let max_tokens = p.get("max-tokens").and_then(Json::as_u64).unwrap_or(300).clamp(1, 8192);
        let tools = match p.get("tools") {
            None | Some(Json::Null) => None,
            Some(t) => {
                let mut t = plain::natural(t);
                let list = t.as_array_mut().ok_or_else(|| Fail::invalid("/tools must be an array"))?;
                for tool in list.iter_mut() {
                    let obj = tool.as_object_mut().ok_or_else(|| Fail::invalid("a tool must be a dict"))?;
                    if let Some(schema) = obj.remove("input-schema") {
                        obj.insert("input_schema".into(), schema);
                    }
                    if !obj.get("name").is_some_and(Json::is_string) {
                        return Err(Fail::invalid("a tool needs /name"));
                    }
                }
                (!list.is_empty()).then_some(t)
            }
        };
        Ok(ChatRequest { system, messages, max_tokens, tools })
    }
}

/// The result payload: `<< /text (...) /tool-calls [ ] /provider (...) >>`.
pub fn reply_payload(reply: &ChatReply, provider: &str) -> Json {
    json!({ "text": reply.text, "tool-calls": reply.tool_calls, "provider": provider })
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// Choose the adapter. `live` false (headless test modes) always gives the fake.
pub fn select(live: bool) -> Option<Arc<dyn ChatProvider>> {
    if !live {
        return Some(Arc::new(Fake));
    }
    // Local first: with nothing chosen, only a local endpoint is used. A cloud
    // provider is never picked silently; `GAMINGDEN_LLM=auto` opts in to detection.
    let auto = || -> String {
        if env("ANTHROPIC_API_KEY").is_some() || env("ANTHROPIC_AUTH_TOKEN").is_some() {
            "anthropic".into()
        } else if env("GAMINGDEN_LLM_URL").is_some() {
            "openai".into()
        } else if proc::which("claude").is_some() {
            "claude-cli".into()
        } else {
            "none".into()
        }
    };
    let choice = match env("GAMINGDEN_LLM").map(|c| c.to_lowercase()) {
        Some(c) if c == "auto" => auto(),
        Some(c) => c,
        None if env("GAMINGDEN_LLM_URL").is_some() => "openai".into(),
        None => "none".into(),
    };
    match choice.as_str() {
        "anthropic" => Anthropic::from_env().map(|a| Arc::new(a) as Arc<dyn ChatProvider>),
        "openai" => OpenAi::from_env().map(|a| Arc::new(a) as Arc<dyn ChatProvider>),
        "claude-cli" => proc::which("claude").map(|bin| {
            Arc::new(ClaudeCli {
                bin: bin.to_string_lossy().into_owned(),
                model: env("GAMINGDEN_LLM_MODEL").unwrap_or_else(|| "haiku".into()),
            }) as Arc<dyn ChatProvider>
        }),
        "fake" => Some(Arc::new(Fake)),
        _ => None,
    }
}

// --- fake -------------------------------------------------------------------

/// Deterministic canned reply for tests: echoes a hash of the last user message.
pub struct Fake;

pub fn fnv1a(text: &str) -> u32 {
    text.bytes().fold(0x811c9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x01000193))
}

impl ChatProvider for Fake {
    fn name(&self) -> &'static str {
        "fake"
    }
    fn chat(&self, req: &ChatRequest, _token: &Token, _deadline: Instant) -> Result<ChatReply, Fail> {
        let last = req
            .messages
            .iter()
            .rev()
            .find(|(role, _)| role == "user")
            .map(|(_, c)| c.as_str())
            .unwrap_or("");
        Ok(ChatReply { text: format!("Fake reply {:08x}.", fnv1a(last)), tool_calls: vec![] })
    }
}

// --- HTTP through curl --------------------------------------------------------

static BODY_SEQ: AtomicU64 = AtomicU64::new(0);

fn curl_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' | '\r' => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// POST JSON, returning (status, body). Secrets in `headers` go to curl on
/// stdin. Killable through the token; the deadline bounds the whole call.
fn post_json(
    url: &str,
    headers: &[(&str, String)],
    body: &Json,
    token: &Token,
    deadline: Instant,
) -> Result<(u16, String), Fail> {
    use std::os::unix::fs::OpenOptionsExt;
    let dir = proc::scratch_dir().map_err(|e| Fail::failed(format!("scratch directory: {e}")))?;
    let body_path = dir.join(format!("body-{}.json", BODY_SEQ.fetch_add(1, Ordering::SeqCst)));
    {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&body_path)
            .map_err(|e| Fail::failed(format!("request body file: {e}")))?;
        f.write_all(body.to_string().as_bytes())
            .map_err(|e| Fail::failed(format!("request body file: {e}")))?;
    }
    let left = deadline.saturating_duration_since(Instant::now()).as_secs().max(1);
    let mut config = String::new();
    config.push_str(&format!("url = {}\n", curl_quote(url)));
    config.push_str("request = \"POST\"\n");
    config.push_str("header = \"content-type: application/json\"\n");
    for (k, v) in headers {
        config.push_str(&format!("header = {}\n", curl_quote(&format!("{k}: {v}"))));
    }
    config.push_str(&format!("data-binary = {}\n", curl_quote(&format!("@{}", body_path.display()))));
    config.push_str(&format!("max-time = {left}\n"));
    config.push_str("write-out = \"\\n%{http_code}\"\n");
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "-K", "-"]);
    let result = proc::run(&mut cmd, Some(config.into_bytes()), token, Some(deadline));
    let _ = std::fs::remove_file(&body_path);
    let out = match result {
        Ok(o) => o,
        Err(RunError::Halted) => return Err(Fail::new("cancelled", "request cancelled")),
        Err(RunError::Timeout) => return Err(Fail::new("timeout", "the provider did not answer in time")),
        Err(RunError::Spawn(e)) => return Err(Fail::unavailable(format!("curl: {e}"))),
    };
    if out.code != 0 {
        let err = String::from_utf8_lossy(&out.stderr);
        let kind = if out.code == 28 { "timeout" } else { "unavailable" };
        return Err(Fail::new(kind, format!("cannot reach the provider ({})", err.trim())));
    }
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let (body, status) = text.rsplit_once('\n').unwrap_or((text.as_str(), "0"));
    Ok((status.trim().parse().unwrap_or(0), body.to_string()))
}

/// POST with one retry on 429 and 5xx when the deadline leaves room.
fn post_with_retry(
    url: &str,
    headers: &[(&str, String)],
    body: &Json,
    token: &Token,
    deadline: Instant,
) -> Result<(u16, String), Fail> {
    let first = post_json(url, headers, body, token, deadline)?;
    let retryable = first.0 == 429 || first.0 >= 500;
    if retryable && deadline.saturating_duration_since(Instant::now()) > Duration::from_secs(3) {
        if !proc::sleep(token, 1000) {
            return Err(Fail::new("cancelled", "request cancelled"));
        }
        return post_json(url, headers, body, token, deadline);
    }
    Ok(first)
}

fn api_error(provider: &str, status: u16, body: &str) -> Fail {
    let parsed: Option<Json> = serde_json::from_str(body).ok();
    let detail = parsed
        .as_ref()
        .and_then(|j| j.get("error"))
        .map(|e| {
            let kind = e.get("type").and_then(Json::as_str).unwrap_or("");
            let msg = e.get("message").and_then(Json::as_str).or_else(|| e.as_str()).unwrap_or("");
            format!("{kind} {msg}").trim().to_string()
        })
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| body.chars().take(200).collect());
    let error = if status == 429 || status >= 500 { "unavailable" } else { "failed" };
    Fail::new(error, format!("{provider} answered HTTP {status}: {detail}"))
}

// --- Anthropic Messages API ---------------------------------------------------

pub struct Anthropic {
    auth: (&'static str, String),
    model: String,
    base: String,
}

impl Anthropic {
    pub fn from_env() -> Option<Anthropic> {
        let auth = match (env("ANTHROPIC_API_KEY"), env("ANTHROPIC_AUTH_TOKEN")) {
            (Some(key), _) => ("x-api-key", key),
            (None, Some(token)) => ("authorization", format!("Bearer {token}")),
            _ => return None,
        };
        Some(Anthropic {
            auth,
            model: env("GAMINGDEN_LLM_MODEL").unwrap_or_else(|| DEFAULT_ANTHROPIC_MODEL.into()),
            base: env("ANTHROPIC_BASE_URL").unwrap_or_else(|| "https://api.anthropic.com".into()),
        })
    }
}

/// The request body for `POST /v1/messages`.
pub fn anthropic_body(model: &str, req: &ChatRequest) -> Json {
    let thinking_off = match env("GAMINGDEN_LLM_THINKING").as_deref() {
        Some("off") => true,
        Some(_) => false,
        // A table-talk reply is one to three sentences and must be quick. Haiku
        // 5.5 thinks by default and accepts `disabled`; other models keep their
        // default (several reject `disabled`) and get room to think instead.
        None => model.starts_with("claude-haiku"),
    };
    let max_tokens = if thinking_off { req.max_tokens } else { req.max_tokens.max(2048) };
    let mut body = json!({
        "model": model,
        "max_tokens": max_tokens,
        "messages": req.messages.iter().map(|(role, content)| json!({"role": role, "content": content})).collect::<Vec<_>>(),
    });
    if !req.system.is_empty() {
        body["system"] = Json::String(req.system.clone());
    }
    if thinking_off {
        body["thinking"] = json!({"type": "disabled"});
    }
    if let Some(tools) = &req.tools {
        body["tools"] = tools.clone();
    }
    body
}

/// Read a Messages API response: text blocks joined, tool_use blocks as calls.
pub fn anthropic_reply(body: &str) -> Result<ChatReply, Fail> {
    let j: Json = serde_json::from_str(body).map_err(|e| Fail::failed(format!("anthropic: unreadable response ({e})")))?;
    // Always look at stop_reason before the content.
    if j.get("stop_reason").and_then(Json::as_str) == Some("refusal") {
        let category = j
            .get("stop_details")
            .and_then(|d| d.get("category"))
            .and_then(Json::as_str)
            .unwrap_or("unspecified");
        return Err(Fail::failed(format!("anthropic: the model declined the request ({category})")));
    }
    let blocks = j
        .get("content")
        .and_then(Json::as_array)
        .ok_or_else(|| Fail::failed("anthropic: response has no content"))?;
    let mut reply = ChatReply::default();
    for b in blocks {
        match b.get("type").and_then(Json::as_str) {
            Some("text") => reply.text.push_str(b.get("text").and_then(Json::as_str).unwrap_or("")),
            Some("tool_use") => reply.tool_calls.push(json!({
                "id": b.get("id").cloned().unwrap_or(Json::Null),
                "name": b.get("name").cloned().unwrap_or(Json::Null),
                "input": b.get("input").cloned().unwrap_or_else(|| json!({})),
            })),
            _ => {} // thinking and any block type added later
        }
    }
    reply.text = reply.text.trim().to_string();
    Ok(reply)
}

impl ChatProvider for Anthropic {
    fn name(&self) -> &'static str {
        "anthropic"
    }
    fn chat(&self, req: &ChatRequest, token: &Token, deadline: Instant) -> Result<ChatReply, Fail> {
        let url = format!("{}/v1/messages", self.base.trim_end_matches('/'));
        let headers = [
            (self.auth.0, self.auth.1.clone()),
            ("anthropic-version", ANTHROPIC_VERSION.to_string()),
        ];
        let (status, body) = post_with_retry(&url, &headers, &anthropic_body(&self.model, req), token, deadline)?;
        if status != 200 {
            return Err(api_error("anthropic", status, &body));
        }
        anthropic_reply(&body)
    }
}

// --- OpenAI-compatible chat completions ---------------------------------------

pub struct OpenAi {
    url: String,
    key: Option<String>,
    model: String,
}

impl OpenAi {
    pub fn from_env() -> Option<OpenAi> {
        Some(OpenAi {
            url: env("GAMINGDEN_LLM_URL")?,
            key: env("GAMINGDEN_LLM_KEY"),
            model: env("GAMINGDEN_LLM_MODEL").unwrap_or_else(|| "default".into()),
        })
    }
}

pub fn openai_body(model: &str, req: &ChatRequest) -> Json {
    let mut messages = vec![];
    if !req.system.is_empty() {
        messages.push(json!({"role": "system", "content": req.system}));
    }
    messages.extend(req.messages.iter().map(|(role, content)| json!({"role": role, "content": content})));
    let mut body = json!({"model": model, "max_tokens": req.max_tokens, "messages": messages});
    if let Some(tools) = req.tools.as_ref().and_then(Json::as_array) {
        body["tools"] = Json::Array(
            tools
                .iter()
                .map(|t| {
                    json!({"type": "function", "function": {
                        "name": t.get("name"),
                        "description": t.get("description"),
                        "parameters": t.get("input_schema").cloned().unwrap_or_else(|| json!({"type": "object"})),
                    }})
                })
                .collect(),
        );
    }
    body
}

pub fn openai_reply(body: &str) -> Result<ChatReply, Fail> {
    let j: Json = serde_json::from_str(body).map_err(|e| Fail::failed(format!("openai: unreadable response ({e})")))?;
    let msg = j
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .ok_or_else(|| Fail::failed("openai: response has no choices"))?;
    let mut reply = ChatReply {
        text: msg.get("content").and_then(Json::as_str).unwrap_or("").trim().to_string(),
        tool_calls: vec![],
    };
    for call in msg.get("tool_calls").and_then(Json::as_array).into_iter().flatten() {
        let f = call.get("function").cloned().unwrap_or(Json::Null);
        let input = f
            .get("arguments")
            .and_then(Json::as_str)
            .and_then(|a| serde_json::from_str::<Json>(a).ok())
            .unwrap_or_else(|| json!({}));
        reply.tool_calls.push(json!({
            "id": call.get("id").cloned().unwrap_or(Json::Null),
            "name": f.get("name").cloned().unwrap_or(Json::Null),
            "input": input,
        }));
    }
    Ok(reply)
}

impl ChatProvider for OpenAi {
    fn name(&self) -> &'static str {
        "openai"
    }
    fn chat(&self, req: &ChatRequest, token: &Token, deadline: Instant) -> Result<ChatReply, Fail> {
        let base = self.url.trim_end_matches('/');
        let url = if base.ends_with("/v1") {
            format!("{base}/chat/completions")
        } else {
            format!("{base}/v1/chat/completions")
        };
        let mut headers = vec![];
        if let Some(key) = &self.key {
            headers.push(("authorization", format!("Bearer {key}")));
        }
        let (status, body) = post_with_retry(&url, &headers, &openai_body(&self.model, req), token, deadline)?;
        if status != 200 {
            return Err(api_error("openai", status, &body));
        }
        openai_reply(&body)
    }
}

// --- the claude command-line client -------------------------------------------

pub struct ClaudeCli {
    bin: String,
    model: String,
}

/// The system prompt and the conversation as one prompt for stdin.
pub fn cli_prompt(req: &ChatRequest) -> String {
    let mut p = String::new();
    if !req.system.is_empty() {
        p.push_str(&req.system);
        p.push_str("\n\n");
    }
    p.push_str("Conversation so far:\n");
    for (role, content) in &req.messages {
        p.push_str(&format!("{role}: {content}\n"));
    }
    p.push_str("\nWrite the assistant's next turn only: plain text, no preamble, no role label.\n");
    p
}

impl ChatProvider for ClaudeCli {
    fn name(&self) -> &'static str {
        "claude-cli"
    }
    fn chat(&self, req: &ChatRequest, token: &Token, deadline: Instant) -> Result<ChatReply, Fail> {
        let dir = proc::scratch_dir().map_err(|e| Fail::failed(format!("scratch directory: {e}")))?;
        let mut cmd = Command::new(&self.bin);
        // No tools, no project context, no session files: a plain completion.
        cmd.args(["-p", "--model", &self.model, "--output-format", "text", "--tools", ""])
            .args(["--no-session-persistence", "--strict-mcp-config", "--disable-slash-commands"])
            .args([
                "--system-prompt",
                "You voice a character in a conversation. Follow the instructions in the message exactly and answer with the character's words only.",
            ])
            .current_dir(&dir);
        match proc::run(&mut cmd, Some(cli_prompt(req).into_bytes()), token, Some(deadline)) {
            Ok(out) if out.code == 0 => {
                let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if text.is_empty() {
                    return Err(Fail::failed("claude-cli returned no text"));
                }
                Ok(ChatReply { text, tool_calls: vec![] })
            }
            Ok(out) => {
                let err = String::from_utf8_lossy(&out.stderr);
                let err = if err.trim().is_empty() { String::from_utf8_lossy(&out.stdout) } else { err };
                Err(Fail::unavailable(format!(
                    "claude-cli exited {}: {}",
                    out.code,
                    err.trim().chars().take(300).collect::<String>()
                )))
            }
            Err(RunError::Halted) => Err(Fail::new("cancelled", "request cancelled")),
            Err(RunError::Timeout) => Err(Fail::new("timeout", "claude-cli did not answer in time")),
            Err(RunError::Spawn(e)) => Err(Fail::unavailable(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload() -> Json {
        json!({
            "system": "You are Professor Quill.",
            "messages": [
                {"role": {"$n": "user"}, "content": "Good evening."},
                {"role": "assistant", "content": "Ah, welcome back."},
                {"role": {"$n": "user"}, "content": "Shall we play?"}
            ],
            "max-tokens": 120,
            "tools": [{"name": "recommend_action", "description": "Best move", "input-schema": {"type": "object", "properties": {}}}]
        })
    }

    #[test]
    fn payload_parses_names_and_strings() {
        let req = ChatRequest::from_payload(&payload()).unwrap();
        assert_eq!(req.messages.len(), 3);
        assert_eq!(req.messages[0].0, "user");
        assert_eq!(req.max_tokens, 120);
        assert!(req.tools.as_ref().unwrap()[0].get("input_schema").is_some());
        assert!(ChatRequest::from_payload(&json!({"messages": []})).is_err());
        assert!(ChatRequest::from_payload(&json!({"messages": [{"role": "system", "content": "x"}]})).is_err());
    }

    #[test]
    fn fake_is_deterministic_and_depends_on_the_last_user_message() {
        let req = ChatRequest::from_payload(&payload()).unwrap();
        let t = Token::new();
        let a = Fake.chat(&req, &t, Instant::now()).unwrap();
        let b = Fake.chat(&req, &t, Instant::now()).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.text, format!("Fake reply {:08x}.", fnv1a("Shall we play?")));
        let mut other = req.clone();
        other.messages.push(("user".into(), "Different.".into()));
        assert_ne!(Fake.chat(&other, &t, Instant::now()).unwrap().text, a.text);
    }

    #[test]
    fn anthropic_request_and_response_shapes() {
        let req = ChatRequest::from_payload(&payload()).unwrap();
        let body = anthropic_body(DEFAULT_ANTHROPIC_MODEL, &req);
        assert_eq!(body["model"], "claude-haiku-5-5");
        assert_eq!(body["max_tokens"], 120);
        assert_eq!(body["system"], "You are Professor Quill.");
        assert_eq!(body["messages"][2], json!({"role": "user", "content": "Shall we play?"}));
        assert_eq!(body["tools"][0]["name"], "recommend_action");
        let reply = anthropic_reply(
            r#"{"content":[{"type":"thinking","thinking":""},{"type":"text","text":"Indeed. "},
                {"type":"tool_use","id":"t1","name":"recommend_action","input":{"n":1}},
                {"type":"text","text":"Your roll."}],"stop_reason":"end_turn"}"#,
        )
        .unwrap();
        assert_eq!(reply.text, "Indeed. Your roll.");
        assert_eq!(reply.tool_calls[0]["name"], "recommend_action");
        let refused = anthropic_reply(r#"{"content":[],"stop_reason":"refusal","stop_details":{"category":"cyber"}}"#);
        assert_eq!(refused.unwrap_err().error, "failed");
        let e = api_error("anthropic", 401, r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#);
        assert_eq!(e.error, "failed");
        assert!(e.message.contains("authentication_error"));
        assert_eq!(api_error("anthropic", 529, "{}").error, "unavailable");
    }

    #[test]
    fn openai_request_and_response_shapes() {
        let req = ChatRequest::from_payload(&payload()).unwrap();
        let body = openai_body("local", &req);
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["messages"].as_array().unwrap().len(), 4);
        assert_eq!(body["tools"][0]["function"]["name"], "recommend_action");
        let reply = openai_reply(
            r#"{"choices":[{"message":{"content":" Hello. ","tool_calls":[{"id":"c1","function":{"name":"evaluate_position","arguments":"{\"x\":2}"}}]}}]}"#,
        )
        .unwrap();
        assert_eq!(reply.text, "Hello.");
        assert_eq!(reply.tool_calls[0]["input"]["x"], 2);
    }

    #[test]
    fn cli_prompt_carries_system_and_turns() {
        let req = ChatRequest::from_payload(&payload()).unwrap();
        let p = cli_prompt(&req);
        assert!(p.starts_with("You are Professor Quill."));
        assert!(p.contains("user: Shall we play?"));
        assert_eq!(curl_quote("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }
}
