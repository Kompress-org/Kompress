//! HTTP calls to AI providers for the in-app helper: OpenAI-compatible, Anthropic
//! Messages and Gemini. Every error that leaves this module went through
//! `sanitize_error_text`, so it is short, printable, and never holds the API key.
use super::config::{AiHelperConfig, WireProtocol};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use ui_guide::tools::ToolSpec;

const ANTHROPIC_VERSION: &str = "2023-06-01";
const TURN_MAX_TOKENS: u32 = 2048;
const PING_MAX_TOKENS: u32 = 16;
const ERROR_TEXT_LIMIT: usize = 300;
const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;
const MAX_ERROR_BODY_BYTES: usize = 64 * 1024;
const MAX_SCHEMA_DEPTH: usize = 32;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ConnectionTestResult {
    pub ok: bool,
    pub message: String,
    pub model: String,
    pub latency_ms: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ModelInfo {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProviderToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Option<Map<String, Value>>,
    /// Gemini only: must go back with the call, or later turns are rejected.
    pub thought_signature: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProviderMessage {
    User(String),
    Assistant {
        text: String,
        tool_calls: Vec<ProviderToolCall>,
        /// OpenAI-compatible reasoning models (e.g. GLM, DeepSeek): preserve
        /// across tool rounds within one turn so chain-of-thought is not lost.
        reasoning_content: Option<String>,
    },
    ToolResult {
        call_id: String,
        name: String,
        content: String,
        is_error: bool,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProviderTurnOutput {
    pub text: String,
    pub tool_calls: Vec<ProviderToolCall>,
    pub reasoning_content: Option<String>,
}

/// Whether the model may call the tools it is shown on this turn.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ToolChoice {
    Auto,
    /// The tools stay declared, since earlier turns used them, but none may be called.
    None,
}

fn client() -> Result<reqwest::Client, String> {
    common::http_client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|_| "Could not start the HTTP client.".to_string())
}

fn key_of(api_key: Option<&str>) -> &str {
    api_key.map(str::trim).unwrap_or_default()
}

/// The config is valid and a key is there when the provider needs one.
pub fn ensure_ready(config: &AiHelperConfig, api_key: Option<&str>) -> Result<(), String> {
    config.validate()?;
    let preset = config.preset();
    if preset.requires_api_key && key_of(api_key).is_empty() {
        return Err(format!("Save an API key for {} first.", preset.label));
    }
    Ok(())
}

/// Short, printable, and without the key, whatever the provider sent.
pub fn sanitize_error_text(text: &str, secret: Option<&str>) -> String {
    let secret = secret.map(str::trim).filter(|secret| !secret.is_empty());
    let redact = |text: String| match secret {
        Some(secret) => text.replace(secret, "[redacted]"),
        None => text,
    };
    let text = redact(text.to_string());
    let text: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let text = redact(text.split_whitespace().collect::<Vec<_>>().join(" "));
    if text.chars().count() > ERROR_TEXT_LIMIT {
        let mut short: String = text.chars().take(ERROR_TEXT_LIMIT).collect();
        short.push('…');
        short
    } else {
        text
    }
}

fn transport_error(error: reqwest::Error) -> String {
    // reqwest's own text holds the URL; say only what kind of failure it was.
    if error.is_timeout() {
        "The provider did not answer in time.".to_string()
    } else if error.is_connect() {
        "Could not connect to the provider. Check the base URL and that it is running.".to_string()
    } else if error.is_builder() {
        "The request could not be built. Check the base URL and API key.".to_string()
    } else if error.is_body() || error.is_decode() {
        "The provider's answer was cut off.".to_string()
    } else {
        "The request to the provider failed.".to_string()
    }
}

fn error_message(value: &Value) -> Option<String> {
    match value.get("error")? {
        Value::String(message) => Some(message.clone()),
        Value::Object(error) => Some(
            error
                .get("message")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| Value::Object(error.clone()).to_string()),
        ),
        _ => None,
    }
}

fn http_error(status: reqwest::StatusCode, body: &[u8]) -> String {
    let detail = serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|value| error_message(&value))
        .unwrap_or_else(|| String::from_utf8_lossy(body).into_owned());
    let hint = match status.as_u16() {
        401 | 403 => " Check the API key.",
        404 => " Check the base URL and model.",
        429 => " The provider is limiting requests; try again later.",
        _ => "",
    };
    let reason = status.canonical_reason().unwrap_or("error");
    let detail = detail.trim();
    if detail.is_empty() {
        format!("The provider answered {} {reason}.{hint}", status.as_u16())
    } else {
        format!(
            "The provider answered {} {reason}.{hint} {detail}",
            status.as_u16()
        )
    }
}

fn unreadable() -> String {
    "The provider sent an answer that could not be read.".to_string()
}

fn headers(protocol: WireProtocol, key: &str) -> Result<HeaderMap, String> {
    let secret = |value: String| {
        let mut value = HeaderValue::from_str(&value)
            .map_err(|_| "The API key contains characters that cannot be sent.".to_string())?;
        value.set_sensitive(true);
        Ok::<_, String>(value)
    };
    let mut headers = HeaderMap::new();
    match protocol {
        WireProtocol::OpenAiCompatible => {
            if !key.is_empty() {
                headers.insert(AUTHORIZATION, secret(format!("Bearer {key}"))?);
            }
        }
        WireProtocol::AnthropicMessages => {
            if !key.is_empty() {
                headers.insert(HeaderName::from_static("x-api-key"), secret(key.into())?);
            }
            headers.insert(
                HeaderName::from_static("anthropic-version"),
                HeaderValue::from_static(ANTHROPIC_VERSION),
            );
        }
        WireProtocol::GeminiNative => {
            if !key.is_empty() {
                headers.insert(
                    HeaderName::from_static("x-goog-api-key"),
                    secret(key.into())?,
                );
            }
        }
    }
    Ok(headers)
}

fn endpoint(config: &AiHelperConfig, path: &str) -> String {
    format!("{}/{path}", config.effective_base_url())
}

/// The key goes in a header, never here, so this URL is safe to show.
fn gemini_stream_url(config: &AiHelperConfig, model: &str) -> Result<String, String> {
    let model = model.strip_prefix("models/").unwrap_or(model);
    let mut url = url::Url::parse(&config.effective_base_url())
        .map_err(|_| "The base URL is not a valid URL.".to_string())?;
    url.path_segments_mut()
        .map_err(|_| "The base URL cannot take a path.".to_string())?
        .pop_if_empty()
        .push("models")
        .push(&format!("{model}:streamGenerateContent"));
    url.set_query(Some("alt=sse"));
    Ok(url.into())
}

async fn read_body(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
        if body.len() + chunk.len() > limit {
            return Err("The provider's answer is too large.".to_string());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

async fn ensure_success(response: reqwest::Response) -> Result<reqwest::Response, String> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body = read_body(response, MAX_ERROR_BODY_BYTES)
        .await
        .unwrap_or_default();
    Err(http_error(status, &body))
}

fn is_json(response: &reqwest::Response) -> bool {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("application/json"))
}

// ---------------------------------------------------------------------------
// Server-sent events

#[derive(Clone, Debug, PartialEq, Eq)]
struct SseEvent {
    event: Option<String>,
    data: String,
}

/// Lines are split on the `\n` byte, which never occurs inside a UTF-8 character,
/// so a character cut by a chunk boundary is completed before it is decoded.
#[derive(Default)]
struct SseDecoder {
    buffer: Vec<u8>,
    event: Option<String>,
    data: Vec<String>,
}

impl SseDecoder {
    fn push(&mut self, bytes: &[u8]) -> Vec<SseEvent> {
        self.buffer.extend_from_slice(bytes);
        let mut events = Vec::new();
        let mut start = 0;
        while let Some(offset) = self.buffer[start..].iter().position(|byte| *byte == b'\n') {
            let end = start + offset;
            let line = String::from_utf8_lossy(&self.buffer[start..end]).into_owned();
            self.line(line.trim_end_matches('\r'), &mut events);
            start = end + 1;
        }
        self.buffer.drain(..start);
        events
    }

    fn finish(&mut self) -> Vec<SseEvent> {
        let mut events = Vec::new();
        if !self.buffer.is_empty() {
            let rest = std::mem::take(&mut self.buffer);
            let line = String::from_utf8_lossy(&rest).into_owned();
            self.line(line.trim_end_matches('\r'), &mut events);
        }
        self.dispatch(&mut events);
        events
    }

    fn line(&mut self, line: &str, events: &mut Vec<SseEvent>) {
        if line.is_empty() {
            self.dispatch(events);
            return;
        }
        if line.starts_with(':') {
            return;
        }
        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (line, ""),
        };
        match field {
            "event" => self.event = Some(value.to_string()),
            "data" => self.data.push(value.to_string()),
            _ => {}
        }
    }

    fn dispatch(&mut self, events: &mut Vec<SseEvent>) {
        if self.data.is_empty() {
            self.event = None;
            return;
        }
        events.push(SseEvent {
            event: self.event.take(),
            data: std::mem::take(&mut self.data).join("\n"),
        });
    }
}

/// Feeds events until `on_event` says the turn is over or the stream ends.
async fn read_events<F>(mut response: reqwest::Response, mut on_event: F) -> Result<(), String>
where
    F: FnMut(&SseEvent) -> Result<bool, String>,
{
    let mut decoder = SseDecoder::default();
    let mut total = 0;
    while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
        total += chunk.len();
        if total > MAX_RESPONSE_BYTES {
            return Err("The provider's answer is too large.".to_string());
        }
        for event in decoder.push(&chunk) {
            if !on_event(&event)? {
                return Ok(());
            }
        }
    }
    for event in decoder.finish() {
        if !on_event(&event)? {
            return Ok(());
        }
    }
    Ok(())
}

type OnDelta<'a, 'b> = &'a mut (dyn FnMut(&str) + Send + 'b);

fn parse_event(data: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(data).map_err(|_| unreadable())?;
    if let Some(message) = error_message(&value) {
        return Err(format!("The provider reported an error: {message}"));
    }
    Ok(value)
}

fn parse_arguments(text: &str) -> Option<Map<String, Value>> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    match serde_json::from_str(text) {
        Ok(Value::Object(arguments)) => Some(arguments),
        _ => None,
    }
}

fn arguments_value(arguments: &Option<Map<String, Value>>) -> Value {
    Value::Object(arguments.clone().unwrap_or_default())
}

#[derive(Default)]
struct PartialCall {
    id: String,
    name: String,
    arguments: String,
}

impl PartialCall {
    fn finish(self, fallback_id: String) -> Option<ProviderToolCall> {
        if self.name.is_empty() {
            return None;
        }
        Some(ProviderToolCall {
            id: if self.id.is_empty() {
                fallback_id
            } else {
                self.id
            },
            name: self.name,
            arguments: parse_arguments(&self.arguments),
            thought_signature: None,
        })
    }
}

fn emit_text(text: &mut String, delta: &str, on_delta: OnDelta<'_, '_>) {
    if !delta.is_empty() {
        text.push_str(delta);
        on_delta(delta);
    }
}

// ---------------------------------------------------------------------------
// OpenAI-compatible

#[derive(Default)]
struct OpenAiStream {
    text: String,
    reasoning_content: String,
    calls: BTreeMap<u64, PartialCall>,
}

impl OpenAiStream {
    fn data(&mut self, data: &str, on_delta: OnDelta<'_, '_>) -> Result<bool, String> {
        let data = data.trim();
        if data == "[DONE]" {
            return Ok(false);
        }
        if data.is_empty() {
            return Ok(true);
        }
        let value = parse_event(data)?;
        let Some(delta) = value.pointer("/choices/0/delta") else {
            return Ok(true);
        };
        if let Some(content) = delta.get("content").and_then(Value::as_str) {
            emit_text(&mut self.text, content, on_delta);
        }
        if let Some(reasoning) = delta.get("reasoning_content").and_then(Value::as_str) {
            self.reasoning_content.push_str(reasoning);
        }
        for (position, call) in delta
            .get("tool_calls")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let incoming_id = call
                .get("id")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty());
            let mut index = call
                .get("index")
                .and_then(Value::as_u64)
                .unwrap_or(position as u64);
            // Some OpenAI-compatible servers omit or reuse `index` across distinct
            // streamed tool calls; never merge two different call ids into one slot.
            if let Some(id) = incoming_id
                && self
                    .calls
                    .get(&index)
                    .is_some_and(|existing| !existing.id.is_empty() && existing.id != id)
            {
                index = self.calls.keys().next_back().map_or(0, |last| last + 1);
            }
            let partial = self.calls.entry(index).or_default();
            if let Some(id) = incoming_id {
                partial.id = id.to_string();
            }
            let Some(function) = call.get("function") else {
                continue;
            };
            if let Some(name) = function.get("name").and_then(Value::as_str)
                && partial.name.is_empty()
            {
                partial.name = name.to_string();
            }
            match function.get("arguments") {
                Some(Value::String(arguments)) => partial.arguments.push_str(arguments),
                Some(arguments @ Value::Object(_)) => partial.arguments = arguments.to_string(),
                _ => {}
            }
        }
        Ok(true)
    }

    fn finish(self) -> ProviderTurnOutput {
        ProviderTurnOutput {
            text: self.text,
            tool_calls: self
                .calls
                .into_iter()
                .filter_map(|(index, call)| call.finish(format!("call_{index}")))
                .collect(),
            reasoning_content: (!self.reasoning_content.is_empty())
                .then_some(self.reasoning_content),
        }
    }
}

/// Some proxies ignore `stream: true` and answer with one JSON body.
fn openai_message(value: &Value, on_delta: OnDelta<'_, '_>) -> ProviderTurnOutput {
    let mut output = ProviderTurnOutput::default();
    let Some(message) = value.pointer("/choices/0/message") else {
        return output;
    };
    if let Some(content) = message.get("content").and_then(Value::as_str) {
        emit_text(&mut output.text, content, on_delta);
    }
    if let Some(reasoning) = message
        .get("reasoning_content")
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
    {
        output.reasoning_content = Some(reasoning.to_string());
    }
    for (index, call) in message
        .get("tool_calls")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let text = |pointer: &str| {
            call.pointer(pointer)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let arguments = match call.pointer("/function/arguments") {
            Some(Value::String(arguments)) => arguments.clone(),
            Some(arguments @ Value::Object(_)) => arguments.to_string(),
            _ => String::new(),
        };
        let partial = PartialCall {
            id: text("/id"),
            name: text("/function/name"),
            arguments,
        };
        output
            .tool_calls
            .extend(partial.finish(format!("call_{index}")));
    }
    output
}

fn inline_schema_refs(value: Value, defs: &Map<String, Value>, depth: usize) -> Value {
    let mut map = match value {
        Value::Object(map) => map,
        Value::Array(items) => {
            return Value::Array(
                items
                    .into_iter()
                    .map(|item| inline_schema_refs(item, defs, depth + 1))
                    .collect(),
            );
        }
        other => return other,
    };
    if depth > MAX_SCHEMA_DEPTH {
        return Value::Object(map);
    }
    if let Some(reference) = map.remove("$ref") {
        let target = reference
            .as_str()
            .and_then(|reference| {
                reference
                    .strip_prefix("#/$defs/")
                    .or_else(|| reference.strip_prefix("#/definitions/"))
            })
            .and_then(|name| defs.get(name))
            .and_then(Value::as_object);
        if let Some(target) = target {
            let mut resolved = target.clone();
            // Siblings such as a description win over the definition's own.
            resolved.extend(map);
            return inline_schema_refs(Value::Object(resolved), defs, depth + 1);
        }
    }
    map.remove("$schema");
    map.remove("$defs");
    map.remove("definitions");
    map.into_iter()
        .map(|(key, child)| {
            let child = match (key.as_str(), child) {
                // Property names are names, not keywords: keep every one.
                ("properties", Value::Object(properties)) => Value::Object(
                    properties
                        .into_iter()
                        .map(|(name, schema)| {
                            (name, inline_schema_refs(schema, defs, depth + 1))
                        })
                        .collect(),
                ),
                ("items" | "anyOf" | "oneOf" | "allOf", child) => {
                    inline_schema_refs(child, defs, depth + 1)
                }
                ("additionalProperties", child @ Value::Object(_)) => {
                    inline_schema_refs(child, defs, depth + 1)
                }
                (_, child) => child,
            };
            (key, child)
        })
        .collect::<Map<String, Value>>()
        .into()
}

/// Strips `$schema` and inlines local `$defs`/`definitions` so providers whose
/// tool templates do not resolve `$ref` still see every nested property and enum.
fn plain_schema(parameters: &Map<String, Value>) -> Value {
    let defs = parameters
        .get("$defs")
        .or_else(|| parameters.get("definitions"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut schema = match inline_schema_refs(Value::Object(parameters.clone()), &defs, 0) {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    schema
        .entry("properties")
        .or_insert_with(|| Value::Object(Map::new()));
    Value::Object(schema)
}

fn openai_body(
    model: &str,
    system: &str,
    messages: &[ProviderMessage],
    tools: &[ToolSpec],
    tool_choice: ToolChoice,
) -> Value {
    let mut wire = vec![json!({"role": "system", "content": system})];
    for message in messages {
        wire.push(match message {
            ProviderMessage::User(text) => json!({"role": "user", "content": text}),
            ProviderMessage::Assistant {
                text,
                tool_calls,
                reasoning_content,
            } => {
                let mut message = json!({
                    "role": "assistant",
                    "content": if text.is_empty() && !tool_calls.is_empty() {
                        Value::Null
                    } else {
                        Value::String(text.clone())
                    },
                });
                if let Some(reasoning) = reasoning_content
                    && !reasoning.is_empty()
                {
                    message["reasoning_content"] = Value::String(reasoning.clone());
                }
                if !tool_calls.is_empty() {
                    message["tool_calls"] = tool_calls
                        .iter()
                        .map(|call| {
                            json!({
                                "id": call.id,
                                "type": "function",
                                "function": {
                                    "name": call.name,
                                    "arguments": arguments_value(&call.arguments).to_string(),
                                },
                            })
                        })
                        .collect();
                }
                message
            }
            ProviderMessage::ToolResult {
                call_id, content, ..
            } => json!({"role": "tool", "tool_call_id": call_id, "content": content}),
        });
    }
    let mut body = json!({"model": model, "stream": true, "messages": wire});
    if !tools.is_empty() {
        body["tools"] = tools
            .iter()
            .map(|tool| {
                json!({
                    "type": "function",
                    "function": {
                        "name": tool.name,
                        "description": tool.description,
                        "parameters": plain_schema(&tool.parameters),
                    },
                })
            })
            .collect();
        if tool_choice == ToolChoice::None {
            body["tool_choice"] = json!("none");
        }
    }
    body
}

// ---------------------------------------------------------------------------
// Anthropic Messages

#[derive(Default)]
struct AnthropicStream {
    text: String,
    blocks: BTreeMap<u64, PartialCall>,
    calls: Vec<ProviderToolCall>,
}

impl AnthropicStream {
    fn event(&mut self, event: &SseEvent, on_delta: OnDelta<'_, '_>) -> Result<bool, String> {
        let value = parse_event(&event.data)?;
        let kind = value
            .get("type")
            .and_then(Value::as_str)
            .or(event.event.as_deref())
            .unwrap_or_default();
        let index = value
            .get("index")
            .and_then(Value::as_u64)
            .unwrap_or_default();
        match kind {
            "content_block_start" => {
                let block = value.get("content_block").unwrap_or(&Value::Null);
                match block.get("type").and_then(Value::as_str) {
                    Some("tool_use") => {
                        let text = |field: &str| {
                            block
                                .get(field)
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_string()
                        };
                        let arguments = match block.get("input") {
                            Some(Value::Object(input)) if !input.is_empty() => {
                                Value::Object(input.clone()).to_string()
                            }
                            _ => String::new(),
                        };
                        self.blocks.insert(
                            index,
                            PartialCall {
                                id: text("id"),
                                name: text("name"),
                                arguments,
                            },
                        );
                    }
                    Some("text") => {
                        if let Some(text) = block.get("text").and_then(Value::as_str) {
                            emit_text(&mut self.text, text, on_delta);
                        }
                    }
                    _ => {}
                }
            }
            "content_block_delta" => {
                let delta = value.get("delta").unwrap_or(&Value::Null);
                let field = |name: &str| delta.get(name).and_then(Value::as_str);
                match field("type") {
                    Some("text_delta") => {
                        emit_text(&mut self.text, field("text").unwrap_or_default(), on_delta);
                    }
                    Some("input_json_delta") => {
                        if let Some(block) = self.blocks.get_mut(&index) {
                            block
                                .arguments
                                .push_str(field("partial_json").unwrap_or_default());
                        }
                    }
                    _ => {}
                }
            }
            "content_block_stop" => {
                if let Some(block) = self.blocks.remove(&index) {
                    self.calls.extend(block.finish(format!("toolu_{index}")));
                }
            }
            "message_stop" => return Ok(false),
            _ => {}
        }
        Ok(true)
    }

    fn finish(mut self) -> ProviderTurnOutput {
        for (index, block) in std::mem::take(&mut self.blocks) {
            self.calls.extend(block.finish(format!("toolu_{index}")));
        }
        ProviderTurnOutput {
            text: self.text,
            tool_calls: self.calls,
            reasoning_content: None,
        }
    }
}

fn anthropic_body(
    model: &str,
    system: &str,
    messages: &[ProviderMessage],
    tools: &[ToolSpec],
    tool_choice: ToolChoice,
    max_tokens: u32,
) -> Value {
    let mut wire = Vec::new();
    let mut results: Vec<Value> = Vec::new();
    let flush = |wire: &mut Vec<Value>, results: &mut Vec<Value>| {
        if !results.is_empty() {
            wire.push(json!({"role": "user", "content": std::mem::take(results)}));
        }
    };
    for message in messages {
        match message {
            ProviderMessage::ToolResult {
                call_id,
                content,
                is_error,
                ..
            } => {
                results.push(json!({
                    "type": "tool_result",
                    "tool_use_id": call_id,
                    "content": content,
                    "is_error": is_error,
                }));
            }
            ProviderMessage::User(text) => {
                flush(&mut wire, &mut results);
                wire.push(json!({"role": "user", "content": text}));
            }
            ProviderMessage::Assistant {
                text, tool_calls, ..
            } => {
                flush(&mut wire, &mut results);
                let mut content = Vec::new();
                if !text.is_empty() {
                    content.push(json!({"type": "text", "text": text}));
                }
                for call in tool_calls {
                    content.push(json!({
                        "type": "tool_use",
                        "id": call.id,
                        "name": call.name,
                        "input": arguments_value(&call.arguments),
                    }));
                }
                if !content.is_empty() {
                    wire.push(json!({"role": "assistant", "content": content}));
                }
            }
        }
    }
    flush(&mut wire, &mut results);
    let mut body = json!({
        "model": model,
        "max_tokens": max_tokens,
        "system": system,
        "stream": true,
        "messages": wire,
    });
    if !tools.is_empty() {
        body["tools"] = tools
            .iter()
            .map(|tool| {
                json!({
                    "name": tool.name,
                    "description": tool.description,
                    "input_schema": plain_schema(&tool.parameters),
                })
            })
            .collect();
        if tool_choice == ToolChoice::None {
            body["tool_choice"] = json!({"type": "none"});
        }
    }
    body
}

// ---------------------------------------------------------------------------
// Gemini

#[derive(Default)]
struct GeminiStream {
    text: String,
    calls: Vec<ProviderToolCall>,
}

impl GeminiStream {
    fn data(&mut self, data: &str, on_delta: OnDelta<'_, '_>) -> Result<bool, String> {
        let data = data.trim();
        if data.is_empty() {
            return Ok(true);
        }
        let value = parse_event(data)?;
        let parts = value
            .pointer("/candidates/0/content/parts")
            .and_then(Value::as_array);
        for part in parts.into_iter().flatten() {
            if part.get("thought").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            if let Some(text) = part.get("text").and_then(Value::as_str) {
                emit_text(&mut self.text, text, on_delta);
            }
            let Some(call) = part.get("functionCall") else {
                continue;
            };
            let Some(name) = call.get("name").and_then(Value::as_str) else {
                continue;
            };
            let id = call
                .get("id")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("gemini_call_{}", self.calls.len()));
            self.calls.push(ProviderToolCall {
                id,
                name: name.to_string(),
                arguments: call.get("args").and_then(Value::as_object).cloned(),
                thought_signature: part
                    .get("thoughtSignature")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            });
        }
        Ok(true)
    }

    fn finish(self) -> ProviderTurnOutput {
        ProviderTurnOutput {
            text: self.text,
            tool_calls: self.calls,
            reasoning_content: None,
        }
    }
}

/// Gemini takes an OpenAPI subset: no `$schema`, `$ref`, `additionalProperties`,
/// `title`, `const` or type lists. `None` when there are no parameters, since Gemini
/// rejects an object without properties.
fn gemini_schema(parameters: &Map<String, Value>) -> Option<Value> {
    let defs = parameters
        .get("$defs")
        .or_else(|| parameters.get("definitions"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let schema = gemini_node(Value::Object(parameters.clone()), &defs, 0);
    let has_properties = schema
        .get("properties")
        .and_then(Value::as_object)
        .is_some_and(|properties| !properties.is_empty());
    has_properties.then_some(schema)
}

fn is_null_schema(schema: &Value) -> bool {
    schema.get("type").and_then(Value::as_str) == Some("null")
}

fn gemini_node(value: Value, defs: &Map<String, Value>, depth: usize) -> Value {
    let mut map = match value {
        Value::Object(map) => map,
        Value::Array(items) => {
            return Value::Array(
                items
                    .into_iter()
                    .map(|item| gemini_node(item, defs, depth + 1))
                    .collect(),
            );
        }
        other => return other,
    };
    if depth > MAX_SCHEMA_DEPTH {
        return Value::Object(Map::new());
    }
    if let Some(reference) = map.remove("$ref") {
        let target = reference
            .as_str()
            .and_then(|reference| {
                reference
                    .strip_prefix("#/$defs/")
                    .or_else(|| reference.strip_prefix("#/definitions/"))
            })
            .and_then(|name| defs.get(name))
            .and_then(Value::as_object);
        if let Some(target) = target {
            let mut resolved = target.clone();
            // Siblings such as a description win over the definition's own.
            resolved.extend(map);
            return gemini_node(Value::Object(resolved), defs, depth + 1);
        }
    }
    for keyword in [
        "$schema",
        "$id",
        "$comment",
        "$defs",
        "definitions",
        "additionalProperties",
        "title",
    ] {
        map.remove(keyword);
    }
    if let Some(constant) = map.remove("const") {
        map.entry("enum").or_insert_with(|| json!([constant]));
    }
    if let Some(one_of) = map.remove("oneOf") {
        map.entry("anyOf").or_insert(one_of);
    }
    if let Some(format) = map.get("format").and_then(Value::as_str)
        && !["enum", "date-time", "int32", "int64", "float", "double"].contains(&format)
    {
        map.remove("format");
    }
    if let Some(Value::Array(types)) = map.get("type").cloned() {
        let kept: Vec<Value> = types
            .iter()
            .filter(|kind| kind.as_str() != Some("null"))
            .cloned()
            .collect();
        if kept.len() < types.len() {
            map.insert("nullable".into(), Value::Bool(true));
        }
        match <[Value; 1]>::try_from(kept) {
            Ok([kind]) => {
                map.insert("type".into(), kind);
            }
            Err(_) => {
                map.remove("type");
            }
        }
    }
    if let Some(Value::Array(options)) = map.remove("anyOf") {
        let count = options.len();
        let kept: Vec<Value> = options
            .into_iter()
            .filter(|option| !is_null_schema(option))
            .collect();
        if kept.len() < count {
            map.insert("nullable".into(), Value::Bool(true));
        }
        match <[Value; 1]>::try_from(kept) {
            Ok([only]) => {
                if let Value::Object(only) = gemini_node(only, defs, depth + 1) {
                    for (key, value) in only {
                        map.entry(key).or_insert(value);
                    }
                }
            }
            Err(kept) if !kept.is_empty() => {
                map.insert("anyOf".into(), Value::Array(kept));
            }
            Err(_) => {}
        }
    }
    map.into_iter()
        .map(|(key, child)| {
            let child = match (key.as_str(), child) {
                // Property names are names, not keywords: keep every one.
                ("properties", Value::Object(properties)) => Value::Object(
                    properties
                        .into_iter()
                        .map(|(name, schema)| (name, gemini_node(schema, defs, depth + 1)))
                        .collect(),
                ),
                ("items" | "anyOf", child) => gemini_node(child, defs, depth + 1),
                (_, child) => child,
            };
            (key, child)
        })
        .collect::<Map<String, Value>>()
        .into()
}

fn gemini_body(
    system: &str,
    messages: &[ProviderMessage],
    tools: &[ToolSpec],
    tool_choice: ToolChoice,
) -> Value {
    let mut contents = Vec::new();
    let mut results: Vec<Value> = Vec::new();
    let flush = |contents: &mut Vec<Value>, results: &mut Vec<Value>| {
        if !results.is_empty() {
            contents.push(json!({"role": "user", "parts": std::mem::take(results)}));
        }
    };
    for message in messages {
        match message {
            ProviderMessage::ToolResult {
                name,
                content,
                is_error,
                ..
            } => {
                let response = if *is_error {
                    json!({"error": content})
                } else {
                    let result = serde_json::from_str::<Value>(content)
                        .unwrap_or_else(|_| Value::String(content.clone()));
                    json!({"result": result})
                };
                results.push(json!({"functionResponse": {"name": name, "response": response}}));
            }
            ProviderMessage::User(text) => {
                flush(&mut contents, &mut results);
                contents.push(json!({"role": "user", "parts": [{"text": text}]}));
            }
            ProviderMessage::Assistant {
                text, tool_calls, ..
            } => {
                flush(&mut contents, &mut results);
                let mut parts = Vec::new();
                if !text.is_empty() {
                    parts.push(json!({"text": text}));
                }
                for call in tool_calls {
                    let mut part = json!({
                        "functionCall": {
                            "name": call.name,
                            "args": arguments_value(&call.arguments),
                        },
                    });
                    if let Some(signature) = &call.thought_signature {
                        part["thoughtSignature"] = json!(signature);
                    }
                    parts.push(part);
                }
                if !parts.is_empty() {
                    contents.push(json!({"role": "model", "parts": parts}));
                }
            }
        }
    }
    flush(&mut contents, &mut results);
    let mut body = json!({
        "systemInstruction": {"parts": [{"text": system}]},
        "contents": contents,
    });
    if !tools.is_empty() {
        let declarations: Vec<Value> = tools
            .iter()
            .map(|tool| {
                let mut declaration = json!({"name": tool.name, "description": tool.description});
                if let Some(parameters) = gemini_schema(&tool.parameters) {
                    declaration["parameters"] = parameters;
                }
                declaration
            })
            .collect();
        body["tools"] = json!([{"functionDeclarations": declarations}]);
        if tool_choice == ToolChoice::None {
            body["toolConfig"] = json!({"functionCallingConfig": {"mode": "NONE"}});
        }
    }
    body
}

// ---------------------------------------------------------------------------
// Turns

/// One model turn, streamed. Text arrives through `on_delta` as it comes.
pub async fn stream_turn<F>(
    config: &AiHelperConfig,
    api_key: Option<&str>,
    system: &str,
    messages: &[ProviderMessage],
    tools: &[ToolSpec],
    tool_choice: ToolChoice,
    mut on_delta: F,
) -> Result<ProviderTurnOutput, String>
where
    F: FnMut(&str) + Send,
{
    let key = key_of(api_key);
    turn(
        config,
        key,
        system,
        messages,
        tools,
        tool_choice,
        TURN_MAX_TOKENS,
        &mut on_delta,
    )
    .await
    .map_err(|error| sanitize_error_text(&error, Some(key)))
}

#[allow(clippy::too_many_arguments)]
async fn turn(
    config: &AiHelperConfig,
    key: &str,
    system: &str,
    messages: &[ProviderMessage],
    tools: &[ToolSpec],
    tool_choice: ToolChoice,
    max_tokens: u32,
    on_delta: OnDelta<'_, '_>,
) -> Result<ProviderTurnOutput, String> {
    let protocol = config.preset().wire_protocol;
    let model = config.effective_model();
    let (url, body) = match protocol {
        WireProtocol::OpenAiCompatible => (
            endpoint(config, "chat/completions"),
            openai_body(&model, system, messages, tools, tool_choice),
        ),
        WireProtocol::AnthropicMessages => (
            endpoint(config, "messages"),
            anthropic_body(&model, system, messages, tools, tool_choice, max_tokens),
        ),
        WireProtocol::GeminiNative => (
            gemini_stream_url(config, &model)?,
            gemini_body(system, messages, tools, tool_choice),
        ),
    };
    let body =
        serde_json::to_vec(&body).map_err(|_| "Could not encode the request.".to_string())?;
    let response = client()?
        .post(url)
        .headers(headers(protocol, key)?)
        .header(CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .await
        .map_err(transport_error)?;
    let response = ensure_success(response).await?;
    match protocol {
        WireProtocol::OpenAiCompatible => {
            if is_json(&response) {
                let body = read_body(response, MAX_RESPONSE_BYTES).await?;
                let value = parse_event(&String::from_utf8_lossy(&body))?;
                return Ok(openai_message(&value, on_delta));
            }
            let mut stream = OpenAiStream::default();
            read_events(response, |event| stream.data(&event.data, &mut *on_delta)).await?;
            Ok(stream.finish())
        }
        WireProtocol::AnthropicMessages => {
            let mut stream = AnthropicStream::default();
            read_events(response, |event| stream.event(event, &mut *on_delta)).await?;
            Ok(stream.finish())
        }
        WireProtocol::GeminiNative => {
            let mut stream = GeminiStream::default();
            read_events(response, |event| stream.data(&event.data, &mut *on_delta)).await?;
            Ok(stream.finish())
        }
    }
}

/// A one-line ping without tools. Provider failures come back as `ok: false`;
/// a config that cannot be tried at all is an `Err`.
pub async fn test_connection(
    config: &AiHelperConfig,
    api_key: Option<&str>,
) -> Result<ConnectionTestResult, String> {
    ensure_ready(config, api_key)?;
    let key = key_of(api_key);
    let model = config.effective_model();
    let started = Instant::now();
    let messages = [ProviderMessage::User("Reply with OK.".to_string())];
    let result = turn(
        config,
        key,
        "This is a connection test. Reply with OK.",
        &messages,
        &[],
        ToolChoice::Auto,
        PING_MAX_TOKENS,
        &mut |_: &str| {},
    )
    .await;
    let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(match result {
        Ok(_) => ConnectionTestResult {
            ok: true,
            message: format!("Connected. {model} answered."),
            model,
            latency_ms,
        },
        Err(error) => ConnectionTestResult {
            ok: false,
            message: sanitize_error_text(&error, Some(key)),
            model,
            latency_ms,
        },
    })
}

pub async fn list_models(
    config: &AiHelperConfig,
    api_key: Option<&str>,
) -> Result<Vec<ModelInfo>, String> {
    // No model is needed yet: listing is how one gets picked.
    config.validate_base_url()?;
    let key = key_of(api_key);
    if config.preset().requires_api_key && key.is_empty() {
        return Err(format!(
            "Save an API key for {} first.",
            config.preset().label
        ));
    }
    fetch_models(config, key)
        .await
        .map_err(|error| sanitize_error_text(&error, Some(key)))
}

async fn fetch_models(config: &AiHelperConfig, key: &str) -> Result<Vec<ModelInfo>, String> {
    let protocol = config.preset().wire_protocol;
    let url = match protocol {
        WireProtocol::OpenAiCompatible => endpoint(config, "models"),
        WireProtocol::AnthropicMessages => endpoint(config, "models?limit=1000"),
        WireProtocol::GeminiNative => endpoint(config, "models?pageSize=1000"),
    };
    let response = client()?
        .get(url)
        .headers(headers(protocol, key)?)
        .send()
        .await
        .map_err(transport_error)?;
    let response = ensure_success(response).await?;
    let body = read_body(response, MAX_RESPONSE_BYTES).await?;
    let value: Value = serde_json::from_slice(&body).map_err(|_| unreadable())?;
    Ok(parse_models(protocol, &value))
}

fn parse_models(protocol: WireProtocol, value: &Value) -> Vec<ModelInfo> {
    let text = |entry: &Value, field: &str| {
        entry
            .get(field)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    };
    let list = |field: &str| {
        value
            .get(field)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let mut models: Vec<ModelInfo> = match protocol {
        WireProtocol::OpenAiCompatible => list("data")
            .iter()
            .filter_map(|entry| text(entry, "id"))
            .map(|id| ModelInfo {
                label: id.clone(),
                id,
            })
            .collect(),
        WireProtocol::AnthropicMessages => list("data")
            .iter()
            .filter_map(|entry| {
                let id = text(entry, "id")?;
                let label = text(entry, "display_name").unwrap_or_else(|| id.clone());
                Some(ModelInfo { id, label })
            })
            .collect(),
        WireProtocol::GeminiNative => list("models")
            .iter()
            .filter(|entry| {
                entry
                    .get("supportedGenerationMethods")
                    .and_then(Value::as_array)
                    .is_some_and(|methods| {
                        methods
                            .iter()
                            .any(|method| method.as_str() == Some("generateContent"))
                    })
            })
            .filter_map(|entry| {
                let name = text(entry, "name")?;
                let id = name.strip_prefix("models/").unwrap_or(&name).to_string();
                let label = text(entry, "displayName").unwrap_or_else(|| id.clone());
                Some(ModelInfo { id, label })
            })
            .collect(),
    };
    models.sort_by(|a, b| a.id.cmp(&b.id));
    models.dedup_by(|a, b| a.id == b.id);
    models
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ai_helper::config::AiProviderKind;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// A one-request-per-connection HTTP server on a thread, answering in order.
    /// Returns the base URL and the request heads and bodies it saw.
    pub(crate) fn serve(
        responses: Vec<(u16, &'static str, String)>,
    ) -> (String, Arc<Mutex<Vec<(String, String)>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = seen.clone();
        std::thread::spawn(move || {
            for (status, content_type, body) in responses {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut request = Vec::new();
                let mut buffer = [0u8; 4096];
                let (head, body_start) = loop {
                    let read = stream.read(&mut buffer).unwrap();
                    request.extend_from_slice(&buffer[..read]);
                    if let Some(end) = request.windows(4).position(|w| w == b"\r\n\r\n") {
                        break (
                            String::from_utf8_lossy(&request[..end]).into_owned(),
                            end + 4,
                        );
                    }
                    if read == 0 {
                        return;
                    }
                };
                let length = head
                    .lines()
                    .find_map(|line| {
                        let (name, value) = line.split_once(':')?;
                        name.eq_ignore_ascii_case("content-length")
                            .then(|| value.trim().parse::<usize>().ok())?
                    })
                    .unwrap_or(0);
                while request.len() < body_start + length {
                    let read = stream.read(&mut buffer).unwrap();
                    if read == 0 {
                        break;
                    }
                    request.extend_from_slice(&buffer[..read]);
                }
                let request_body = String::from_utf8_lossy(&request[body_start..]).into_owned();
                record.lock().unwrap().push((head, request_body));
                let response = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(response.as_bytes()).unwrap();
            }
        });
        (format!("http://{address}/v1"), seen)
    }

    fn feed<S>(state: &mut S, chunks: &[&[u8]], mut step: impl FnMut(&mut S, &SseEvent) -> bool) {
        let mut decoder = SseDecoder::default();
        for chunk in chunks {
            for event in decoder.push(chunk) {
                if !step(state, &event) {
                    return;
                }
            }
        }
        for event in decoder.finish() {
            if !step(state, &event) {
                return;
            }
        }
    }

    /// Splits text into chunks of one byte, so every line and character is cut.
    fn bytes(text: &str) -> Vec<&[u8]> {
        text.as_bytes().chunks(1).collect()
    }

    #[test]
    fn sse_decoder_survives_cut_lines_and_characters() {
        let text = "event: x\ndata: čšž\r\n\n: comment\ndata: a\ndata: b\n\ndata: tail";
        let mut decoder = SseDecoder::default();
        let mut events = Vec::new();
        for chunk in bytes(text) {
            events.extend(decoder.push(chunk));
        }
        events.extend(decoder.finish());
        assert_eq!(
            events,
            vec![
                SseEvent {
                    event: Some("x".into()),
                    data: "čšž".into()
                },
                SseEvent {
                    event: None,
                    data: "a\nb".into()
                },
                SseEvent {
                    event: None,
                    data: "tail".into()
                },
            ]
        );
    }

    #[test]
    fn openai_stream_collects_text_and_tool_calls() {
        let text = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"Ahoj \"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"svet\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_a\",\"function\":{\"name\":\"route_to\",\"arguments\":\"{\\\"destination\\\":\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"{\\\"id\\\":\\\"intro\\\"}}\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":1,\"id\":\"call_b\",\"function\":{\"name\":\"where_am_i\",\"arguments\":\"\"}}]}}]}\n\n",
            "data: [DONE]\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"ignored\"}}]}\n\n",
        );
        let mut deltas = Vec::new();
        let mut stream = OpenAiStream::default();
        feed(&mut stream, &bytes(text), |stream, event| {
            stream
                .data(&event.data, &mut |delta: &str| {
                    deltas.push(delta.to_string())
                })
                .unwrap()
        });
        let output = stream.finish();
        assert_eq!(deltas, ["Ahoj ", "svet"]);
        assert_eq!(output.text, "Ahoj svet");
        assert_eq!(output.tool_calls.len(), 2);
        assert_eq!(output.tool_calls[0].id, "call_a");
        assert_eq!(output.tool_calls[0].name, "route_to");
        assert_eq!(
            Value::Object(output.tool_calls[0].arguments.clone().unwrap()),
            json!({"destination": {"id": "intro"}})
        );
        assert_eq!(output.tool_calls[1].name, "where_am_i");
        assert!(output.tool_calls[1].arguments.is_none());
    }

    #[test]
    fn openai_plain_json_answers_are_read_too() {
        let value = json!({"choices": [{"message": {
            "content": "Hi",
            "tool_calls": [{"id": "c1", "function": {"name": "how_to", "arguments": "{\"workflow\":\"x\"}"}}],
        }}]});
        let mut seen = String::new();
        let output = openai_message(&value, &mut |delta: &str| seen.push_str(delta));
        assert_eq!(seen, "Hi");
        assert_eq!(output.tool_calls[0].id, "c1");
        assert_eq!(
            output.tool_calls[0].arguments.as_ref().unwrap()["workflow"],
            "x"
        );
    }

    #[test]
    fn openai_stream_errors_stop_the_turn() {
        let mut stream = OpenAiStream::default();
        let error = stream
            .data("{\"error\":{\"message\":\"quota\"}}", &mut |_: &str| {})
            .unwrap_err();
        assert!(error.contains("quota"));
    }

    #[test]
    fn anthropic_stream_collects_text_and_tool_use() {
        let text = concat!(
            "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{}}\n\n",
            "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
            "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Pozriem \"}}\n\n",
            "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
            "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_1\",\"name\":\"how_to\",\"input\":{}}}\n\n",
            "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"workflow\\\":\"}}\n\n",
            "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"\\\"print\\\"}\"}}\n\n",
            "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":1}\n\n",
            "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":2,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_2\",\"name\":\"where_am_i\",\"input\":{}}}\n\n",
            "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":2}\n\n",
            "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n",
        );
        let mut deltas = String::new();
        let mut stream = AnthropicStream::default();
        feed(&mut stream, &bytes(text), |stream, event| {
            stream
                .event(event, &mut |delta: &str| deltas.push_str(delta))
                .unwrap()
        });
        let output = stream.finish();
        assert_eq!(deltas, "Pozriem ");
        assert_eq!(output.text, "Pozriem ");
        assert_eq!(output.tool_calls.len(), 2);
        assert_eq!(output.tool_calls[0].id, "toolu_1");
        assert_eq!(
            output.tool_calls[0].arguments.as_ref().unwrap()["workflow"],
            "print"
        );
        assert_eq!(output.tool_calls[1].name, "where_am_i");
        assert!(output.tool_calls[1].arguments.is_none());
    }

    #[test]
    fn anthropic_stream_error_event_fails() {
        let mut stream = AnthropicStream::default();
        let event = SseEvent {
            event: Some("error".into()),
            data: "{\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}".into(),
        };
        assert!(
            stream
                .event(&event, &mut |_: &str| {})
                .unwrap_err()
                .contains("Overloaded")
        );
    }

    #[test]
    fn gemini_stream_collects_text_and_function_calls() {
        let text = concat!(
            "data: {\"candidates\":[{\"content\":{\"role\":\"model\",\"parts\":[{\"text\":\"Hľadám\"},{\"text\":\"thinking\",\"thought\":true}]}}]}\r\n\r\n",
            "data: {\"candidates\":[{\"content\":{\"role\":\"model\",\"parts\":[{\"functionCall\":{\"name\":\"find_destination\",\"args\":{\"query\":\"faktúry\"}},\"thoughtSignature\":\"sig1\"}]}}]}\r\n\r\n",
        );
        let mut deltas = String::new();
        let mut stream = GeminiStream::default();
        feed(&mut stream, &bytes(text), |stream, event| {
            stream
                .data(&event.data, &mut |delta: &str| deltas.push_str(delta))
                .unwrap()
        });
        let output = stream.finish();
        assert_eq!(deltas, "Hľadám");
        assert_eq!(output.tool_calls.len(), 1);
        let call = &output.tool_calls[0];
        assert_eq!(call.name, "find_destination");
        assert_eq!(call.arguments.as_ref().unwrap()["query"], "faktúry");
        assert_eq!(call.thought_signature.as_deref(), Some("sig1"));
    }

    #[test]
    fn gemini_schema_drops_what_gemini_rejects() {
        let parameters = json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "Request",
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "title": {"type": "string", "title": "Title"},
                "target": {"$ref": "#/$defs/Target", "description": "Where"},
                "maybe": {"type": ["string", "null"]},
                "module": {"anyOf": [{"$ref": "#/$defs/Module"}, {"type": "null"}]},
                "count": {"type": "integer", "format": "uint8", "minimum": 0},
            },
            "required": ["title", "target"],
            "$defs": {
                "Target": {
                    "title": "Target",
                    "type": "object",
                    "additionalProperties": false,
                    "properties": {"kind": {"type": "string", "const": "action"}},
                },
                "Module": {"type": "string", "enum": ["sales", "eshop"]},
            },
        });
        let schema = gemini_schema(parameters.as_object().unwrap()).unwrap();
        let text = schema.to_string();
        for banned in [
            "$schema",
            "$defs",
            "$ref",
            "additionalProperties",
            "const",
            "uint8",
        ] {
            assert!(!text.contains(banned), "{banned} in {text}");
        }
        assert!(schema.get("title").is_none());
        // A property named like a keyword is still a property.
        assert_eq!(schema["properties"]["title"], json!({"type": "string"}));
        assert_eq!(schema["properties"]["target"]["description"], "Where");
        assert_eq!(
            schema["properties"]["target"]["properties"]["kind"]["enum"],
            json!(["action"])
        );
        assert_eq!(
            schema["properties"]["maybe"],
            json!({"type": "string", "nullable": true})
        );
        assert_eq!(schema["properties"]["module"]["type"], "string");
        assert_eq!(schema["properties"]["module"]["nullable"], true);
        assert_eq!(schema["required"], json!(["title", "target"]));

        let empty = json!({"$schema": "x", "title": "Empty", "type": "object", "additionalProperties": false});
        assert!(gemini_schema(empty.as_object().unwrap()).is_none());
    }

    fn call(id: &str, name: &str) -> ProviderToolCall {
        ProviderToolCall {
            id: id.into(),
            name: name.into(),
            arguments: None,
            thought_signature: Some("sig".into()),
        }
    }

    fn conversation() -> Vec<ProviderMessage> {
        let result = |id: &str, name: &str, is_error| ProviderMessage::ToolResult {
            call_id: id.into(),
            name: name.into(),
            content: "{\"tool\":\"x\"}".into(),
            is_error,
        };
        vec![
            ProviderMessage::User("Where?".into()),
            ProviderMessage::Assistant {
                text: String::new(),
                tool_calls: vec![call("a", "where_am_i"), call("b", "active_keys")],
                reasoning_content: Some("Need to inspect screen first.".into()),
            },
            result("a", "where_am_i", false),
            result("b", "active_keys", true),
        ]
    }

    #[test]
    fn anthropic_groups_tool_results_into_one_user_message() {
        let body = anthropic_body("m", "sys", &conversation(), &[], ToolChoice::Auto, 99);
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[1]["content"][1]["type"], "tool_use");
        assert_eq!(messages[1]["content"][1]["input"], json!({}));
        assert_eq!(messages[2]["role"], "user");
        let results = messages[2]["content"].as_array().unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0]["tool_use_id"], "a");
        assert_eq!(results[1]["is_error"], true);
        assert_eq!(body["max_tokens"], 99);
        assert_eq!(body["system"], "sys");
        assert!(body.get("tools").is_none());
    }

    #[test]
    fn gemini_maps_calls_and_responses() {
        let body = gemini_body("sys", &conversation(), &[], ToolChoice::Auto);
        let contents = body["contents"].as_array().unwrap();
        assert_eq!(contents.len(), 3);
        assert_eq!(contents[1]["role"], "model");
        assert_eq!(
            contents[1]["parts"][0]["functionCall"]["name"],
            "where_am_i"
        );
        assert_eq!(contents[1]["parts"][0]["thoughtSignature"], "sig");
        let parts = contents[2]["parts"].as_array().unwrap();
        assert_eq!(
            parts[0]["functionResponse"]["response"]["result"]["tool"],
            "x"
        );
        assert!(
            parts[1]["functionResponse"]["response"]
                .get("error")
                .is_some()
        );
        assert_eq!(body["systemInstruction"]["parts"][0]["text"], "sys");
    }

    #[test]
    fn openai_body_lists_tools_and_results() {
        let tools = ui_guide::tools::tool_specs();
        let body = openai_body("m", "sys", &conversation(), &tools, ToolChoice::None);
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(
            body["messages"][2]["reasoning_content"],
            "Need to inspect screen first."
        );
        assert_eq!(
            body["messages"][2]["tool_calls"][0]["function"]["arguments"],
            "{}"
        );
        assert_eq!(body["messages"][3]["role"], "tool");
        assert_eq!(body["messages"][3]["tool_call_id"], "a");
        assert_eq!(body["tools"][0]["type"], "function");
        assert!(
            body["tools"][0]["function"]["parameters"]
                .get("$schema")
                .is_none()
        );
        assert_eq!(body["tool_choice"], "none");
        let bare = openai_body("m", "sys", &[], &[], ToolChoice::None);
        assert!(bare.get("tools").is_none() && bare.get("tool_choice").is_none());
    }

    #[test]
    fn every_guide_tool_plain_schema_inlines_refs() {
        for tool in ui_guide::tools::tool_specs() {
            let schema = plain_schema(&tool.parameters);
            let text = schema.to_string();
            assert!(
                !text.contains("$ref") && !text.contains("$defs") && !text.contains("$schema"),
                "{}: {text}",
                tool.name
            );
            if tool.name == "explain_field" {
                assert!(
                    text.contains("untrusted_user_text"),
                    "explain_field should inline UserText: {text}"
                );
            }
        }
    }

    #[test]
    fn openai_stream_preserves_reasoning_and_distinct_call_ids() {
        let text = concat!(
            "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"Step 1. \"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"Call tools.\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"function\":{\"name\":\"find_destination\",\"arguments\":\"{\\\"query\\\":\\\"firmy\\\"}\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_2\",\"function\":{\"name\":\"list_tables\",\"arguments\":\"{}\"}}]}}]}\n\n",
            "data: [DONE]\n\n",
        );
        let mut deltas = Vec::new();
        let mut stream = OpenAiStream::default();
        feed(&mut stream, &bytes(text), |stream, event| {
            stream
                .data(&event.data, &mut |delta: &str| deltas.push(delta.to_string()))
                .unwrap()
        });
        let output = stream.finish();
        assert!(deltas.is_empty(), "reasoning must not stream into reply text");
        assert_eq!(
            output.reasoning_content.as_deref(),
            Some("Step 1. Call tools.")
        );
        assert_eq!(output.tool_calls.len(), 2);
        assert_eq!(output.tool_calls[0].id, "call_1");
        assert_eq!(output.tool_calls[0].name, "find_destination");
        assert_eq!(
            output.tool_calls[0].arguments.as_ref().unwrap()["query"],
            "firmy"
        );
        assert_eq!(output.tool_calls[1].id, "call_2");
        assert_eq!(output.tool_calls[1].name, "list_tables");
    }

    #[test]
    fn every_guide_tool_schema_fits_gemini() {
        for tool in ui_guide::tools::tool_specs() {
            if let Some(schema) = gemini_schema(&tool.parameters) {
                let text = schema.to_string();
                assert!(
                    !text.contains("$ref") && !text.contains("$defs"),
                    "{}",
                    tool.name
                );
            }
        }
    }

    #[test]
    fn gemini_key_never_goes_in_the_url() {
        let config = AiHelperConfig {
            provider: AiProviderKind::Gemini,
            ..AiHelperConfig::default()
        };
        let url = gemini_stream_url(&config, "models/gemini-2.5-flash").unwrap();
        assert_eq!(
            url,
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:streamGenerateContent?alt=sse"
        );
        let headers = headers(WireProtocol::GeminiNative, "AIza-SECRET").unwrap();
        assert!(headers["x-goog-api-key"].is_sensitive());
        // A model name cannot add path segments.
        let odd = gemini_stream_url(&config, "a/../b").unwrap();
        assert!(odd.contains("a%2F..%2Fb"), "{odd}");
    }

    #[test]
    fn error_text_is_short_printable_and_keyless() {
        let key = "sk-SECRET-123456";
        let text = format!("bad key {key}\n\u{1b}[31m{}", "x".repeat(1000));
        let clean = sanitize_error_text(&text, Some(key));
        assert!(!clean.contains("SECRET"));
        assert!(!clean.chars().any(char::is_control));
        assert!(clean.chars().count() <= ERROR_TEXT_LIMIT + 1);
    }

    #[tokio::test]
    async fn http_errors_never_echo_the_key() {
        let key = "sk-SECRET-abcdef";
        let body = format!("{{\"error\":{{\"message\":\"Incorrect API key provided: {key}\"}}}}");
        let (base_url, seen) = serve(vec![(401, "application/json", body)]);
        let config = AiHelperConfig {
            provider: AiProviderKind::OpenAi,
            base_url,
            ..AiHelperConfig::default()
        };
        let result = test_connection(&config, Some(key)).await.unwrap();
        assert!(!result.ok);
        assert!(result.message.contains("401"), "{}", result.message);
        assert!(!result.message.contains("SECRET"), "{}", result.message);
        let (head, _) = seen.lock().unwrap()[0].clone();
        assert!(
            head.to_ascii_lowercase()
                .contains(&format!("authorization: bearer {key}").to_ascii_lowercase())
        );
    }

    #[tokio::test]
    async fn models_are_listed_sorted_and_unique() {
        let body = json!({"data": [{"id": "b"}, {"id": "a"}, {"id": "b"}]}).to_string();
        let (base_url, seen) = serve(vec![(200, "application/json", body)]);
        let config = AiHelperConfig {
            provider: AiProviderKind::Ollama,
            base_url,
            ..AiHelperConfig::default()
        };
        let models = list_models(&config, None).await.unwrap();
        let ids: Vec<&str> = models.iter().map(|model| model.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        let (head, _) = seen.lock().unwrap()[0].clone();
        assert!(head.starts_with("GET /v1/models "), "{head}");
        assert!(!head.to_ascii_lowercase().contains("authorization"));
    }

    #[test]
    fn model_lists_parse_per_protocol() {
        let anthropic = json!({"data": [{"id": "claude-x", "display_name": "Claude X"}]});
        assert_eq!(
            parse_models(WireProtocol::AnthropicMessages, &anthropic),
            [ModelInfo {
                id: "claude-x".into(),
                label: "Claude X".into()
            }]
        );
        let gemini = json!({"models": [
            {"name": "models/gemini-2.5-flash", "displayName": "Flash", "supportedGenerationMethods": ["generateContent"]},
            {"name": "models/embedding", "supportedGenerationMethods": ["embedContent"]},
        ]});
        assert_eq!(
            parse_models(WireProtocol::GeminiNative, &gemini),
            [ModelInfo {
                id: "gemini-2.5-flash".into(),
                label: "Flash".into()
            }]
        );
    }

    #[tokio::test]
    async fn missing_key_is_refused_before_any_request() {
        let config = AiHelperConfig {
            provider: AiProviderKind::Anthropic,
            ..AiHelperConfig::default()
        };
        assert!(test_connection(&config, Some("  ")).await.is_err());
        assert!(list_models(&config, None).await.is_err());
    }
}
