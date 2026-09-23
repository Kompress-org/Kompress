//! A short-lived loopback browser adapter, owned by the native client process.
//! Only WebAuthn public options/responses cross this boundary. ERP tokens never do.
use std::{sync::{Arc, Mutex}, time::Duration};
use anyhow::{Context, Result};
use axum::{Router, Json, extract::{State, DefaultBodyLimit, Request}, http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response}, routing::{get, post}, middleware::{self, Next}};
use common::proto::komp_ac::passkeys::{PasskeyChallenge, CeremonyKind};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::sync::oneshot;
use uuid::Uuid;

pub struct Submission {
    pub credential: Option<String>,
    pub reply: oneshot::Sender<bool>,
}

struct BrowserState {
    origin: String,
    host: String,
    token_hash: Vec<u8>,
    options: Value,
    sender: Mutex<Option<oneshot::Sender<Submission>>>,
}

pub struct Prompt {
    pub url: String,
    receiver: Option<oneshot::Receiver<Submission>>,
    shutdown: Option<oneshot::Sender<()>>,
    task: tokio::task::AbortHandle,
}
impl Prompt {
    pub async fn start(flow: &PasskeyChallenge, server: Uuid, options: Value) -> Result<Self> {
        let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
        let host = format!("{}.localhost:{}", server.simple(), listener.local_addr()?.port());
        let origin = format!("http://{host}");
        let secret = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let (sender, receiver) = oneshot::channel();
        let state = Arc::new(BrowserState { host, origin: origin.clone(), token_hash: Sha256::digest(secret.as_bytes()).to_vec(),
            options: serde_json::json!({ "kind": if flow.kind == CeremonyKind::Registration as i32 { "register" } else { "authenticate" },
                "action": flow.action, "username": flow.username, "options": options }),
            sender: Mutex::new(Some(sender)) });
        let router = Router::new().route("/passkeys", get(page)).route("/passkeys/app.js", get(script))
            .route("/passkeys/options", post(challenge)).route("/passkeys/finish", post(finish)).route("/passkeys/fail", post(fail))
            .layer(DefaultBodyLimit::max(64 * 1024))
            .layer(middleware::from_fn_with_state(state.clone(), headers)).with_state(state);
        let (shutdown, stopped) = oneshot::channel();
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, router).with_graceful_shutdown(async { let _ = stopped.await; }).await;
        });
        Ok(Self { url: format!("{origin}/passkeys#{secret}"), receiver: Some(receiver), shutdown: Some(shutdown), task: task.abort_handle() })
    }
    pub async fn receive(&mut self) -> Result<Submission> {
        self.receiver.take().context("Passkey response was already consumed")?.await.context("Passkey browser closed")
    }
}
impl Drop for Prompt {
    fn drop(&mut self) {
        if let Some(shutdown) = self.shutdown.take() { let _ = shutdown.send(()); }
        let task = self.task.clone();
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move { tokio::time::sleep(Duration::from_secs(3)).await; task.abort(); });
        } else { task.abort(); }
    }
}

async fn headers(State(state): State<Arc<BrowserState>>, request: Request, next: Next) -> Response {
    let actual = request.headers().get("host").and_then(|value| value.to_str().ok());
    let mut response = if actual != Some(state.host.as_str()) { StatusCode::BAD_REQUEST.into_response() }
        else { next.run(request).await };
    let headers = response.headers_mut();
    headers.insert("cache-control", HeaderValue::from_static("no-store"));
    headers.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    headers.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    headers.insert("x-frame-options", HeaderValue::from_static("DENY"));
    headers.insert("content-security-policy", HeaderValue::from_static(
        "default-src 'none'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"));
    response
}
async fn page() -> impl IntoResponse { axum::response::Html(include_str!("browser.html")) }
async fn script() -> impl IntoResponse { ([("content-type", "text/javascript; charset=utf-8")], include_str!("browser.js")) }

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BrowserRequest { token: String, #[serde(default)] credential: Value }

fn validate(state: &BrowserState, headers: &HeaderMap, request: &BrowserRequest) -> Result<(), StatusCode> {
    if headers.get("origin").and_then(|value| value.to_str().ok()) != Some(state.origin.as_str())
        || request.token.len() != 64 || Sha256::digest(request.token.as_bytes()).as_slice() != state.token_hash.as_slice() {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(())
}
async fn challenge(State(state): State<Arc<BrowserState>>, headers: HeaderMap, Json(request): Json<BrowserRequest>) -> Result<Json<Value>, StatusCode> {
    validate(&state, &headers, &request)?;
    Ok(Json(state.options.clone()))
}
async fn finish(State(state): State<Arc<BrowserState>>, headers: HeaderMap, Json(request): Json<BrowserRequest>) -> Result<StatusCode, StatusCode> {
    validate(&state, &headers, &request)?;
    if !request.credential.is_object() { return Err(StatusCode::BAD_REQUEST); }
    submit(&state, Some(request.credential.to_string())).await
}
async fn fail(State(state): State<Arc<BrowserState>>, headers: HeaderMap, Json(request): Json<BrowserRequest>) -> Result<StatusCode, StatusCode> {
    validate(&state, &headers, &request)?;
    submit(&state, None).await
}
async fn submit(state: &BrowserState, credential: Option<String>) -> Result<StatusCode, StatusCode> {
    let sender = state.sender.lock().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?.take().ok_or(StatusCode::GONE)?;
    let (reply, response) = oneshot::channel();
    sender.send(Submission { credential, reply }).map_err(|_| StatusCode::GONE)?;
    if response.await.unwrap_or(false) { Ok(StatusCode::NO_CONTENT) } else { Err(StatusCode::UNAUTHORIZED) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callback_requires_both_exact_origin_and_per_prompt_capability() {
        let secret = "a".repeat(64);
        let state = BrowserState { origin: "http://server.localhost:2345".into(), host: "server.localhost:2345".into(),
            token_hash: Sha256::digest(secret.as_bytes()).to_vec(), options: Value::Null, sender: Mutex::new(None) };
        let request = BrowserRequest { token: secret, credential: Value::Null };
        let mut headers = HeaderMap::new();
        assert!(validate(&state, &headers, &request).is_err());
        headers.insert("origin", "http://evil.localhost:2345".parse().unwrap());
        assert!(validate(&state, &headers, &request).is_err());
        headers.insert("origin", state.origin.parse().unwrap());
        assert!(validate(&state, &headers, &request).is_ok());
        let wrong = BrowserRequest { token: "b".repeat(64), credential: Value::Null };
        assert!(validate(&state, &headers, &wrong).is_err());
    }
    #[tokio::test]
    async fn a_browser_response_can_only_be_submitted_once() {
        let (sender, receiver) = oneshot::channel();
        let state = BrowserState { origin: String::new(), host: String::new(), token_hash: Vec::new(),
            options: Value::Null, sender: Mutex::new(Some(sender)) };
        let (first, _) = tokio::join!(submit(&state, Some("{}".into())), async {
            let submission = receiver.await.unwrap();
            submission.reply.send(true).unwrap();
        });
        assert_eq!(first.unwrap(), StatusCode::NO_CONTENT);
        assert_eq!(submit(&state, Some("{}".into())).await.unwrap_err(), StatusCode::GONE);
    }
}
