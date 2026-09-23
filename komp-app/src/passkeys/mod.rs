//! Passkey flows shared by terminal and desktop. Credentials and proofs stay in Rust.
use std::time::Duration;
use anyhow::{Context, Result, ensure};
use common::proto::komp_ac::{auth::{GetServerIdentityRequest, auth_service_client::AuthServiceClient}, passkeys::{*, passkeys_client::PasskeysClient}};
use prost::Message;
use sha2::{Digest, Sha256};
use tonic::{Request, transport::Channel};
use uuid::Uuid;
use crate::transport::authenticated_request;

const PROOF_HEADER: &str = "x-komp-passkey-proof";

fn request<T>(token: Option<&str>, body: T) -> Result<Request<T>> {
    let mut request = match token {
        Some(token) => authenticated_request(Some(token), body)?,
        None => Request::new(body),
    };
    request.set_timeout(Duration::from_secs(15));
    Ok(request)
}

pub async fn list(channel: Channel, token: &str) -> Result<Vec<PasskeyInfo>> {
    Ok(PasskeysClient::new(channel).list(request(Some(token), Empty {})?).await?.into_inner().passkeys)
}

mod browser;

pub fn validate_challenge(flow: &PasskeyChallenge, server: Uuid) -> Result<serde_json::Value> {
    ensure!(!server.is_nil() && Uuid::parse_str(&flow.server_id)? == server && Uuid::parse_str(&flow.id).is_ok(), "Passkey request belongs to another server");
    ensure!(flow.completion_token.len() == 64 && flow.completion_token.bytes().all(|b| b.is_ascii_hexdigit())
        && (1..=180).contains(&flow.expires_in_seconds) && flow.options_json.len() <= 60 * 1024, "Invalid passkey request");
    let options: serde_json::Value = serde_json::from_str(&flow.options_json)?;
    let rp = format!("{}.localhost", server.simple());
    let actual = match CeremonyKind::try_from(flow.kind) {
        Ok(CeremonyKind::Registration) => options.pointer("/publicKey/rp/id"),
        Ok(CeremonyKind::Authentication) => options.pointer("/publicKey/rpId"),
        _ => anyhow::bail!("Invalid passkey ceremony"),
    };
    ensure!(actual.and_then(serde_json::Value::as_str) == Some(rp.as_str()), "Passkey relying party does not match the selected server");
    Ok(options)
}

struct Pending {
    channel: Channel,
    token: Option<String>,
    flow: FlowReference,
    complete: bool,
}
impl Drop for Pending {
    fn drop(&mut self) {
        if self.complete { return; }
        let channel = self.channel.clone();
        let token = self.token.clone();
        let body = self.flow.clone();
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                if let Ok(request) = request(token.as_deref(), body) {
                    let _ = PasskeysClient::new(channel).cancel(request).await;
                }
            });
        }
    }
}

pub async fn complete(channel: Channel, token: Option<&str>, flow: PasskeyChallenge) -> Result<FinishResponse> {
    let mut pending = Pending { channel: channel.clone(), token: token.map(str::to_string),
        flow: FlowReference { id: flow.id.clone(), completion_token: flow.completion_token.clone() }, complete: false };
    let identity = AuthServiceClient::new(channel.clone()).get_server_identity(request(None, GetServerIdentityRequest {})?).await?.into_inner();
    let server = Uuid::parse_str(&identity.instance_id)?;
    let options = validate_challenge(&flow, server)?;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(u64::from(flow.expires_in_seconds));
    let mut prompt = browser::Prompt::start(&flow, server, options).await?;
    let url = prompt.url.clone();
    let opened = tokio::time::timeout_at(deadline, tokio::task::spawn_blocking(move || webbrowser::open(&url))).await;
    ensure!(matches!(opened, Ok(Ok(Ok(())))), "Could not open a browser for passkey confirmation");
    let submission = tokio::time::timeout_at(deadline, prompt.receive()).await.context("Passkey confirmation timed out")??;
    let credential = submission.credential.context("Passkey confirmation was cancelled")?;
    let result = tokio::time::timeout_at(deadline, PasskeysClient::new(channel).finish(request(token, FinishRequest {
        flow: Some(pending.flow.clone()), credential_json: credential,
    })?)).await.context("Passkey verification timed out").and_then(|result| result.map_err(anyhow::Error::from));
    let _ = submission.reply.send(result.is_ok());
    if result.is_ok() { pending.complete = true; }
    Ok(result?.into_inner())
}

/// This produces a fresh proof for this exact request; callers send the operation once.
pub async fn authorize<T: Message>(channel: Channel, token: &str, purpose: Purpose, body: T) -> Result<Request<T>> {
    let proof = if list(channel.clone(), token).await?.is_empty() { None } else {
        let flow = PasskeysClient::new(channel.clone()).begin_verification(request(Some(token), BeginVerificationRequest {
            purpose: purpose as i32, request_hash: Sha256::digest(body.encode_to_vec()).to_vec(),
        })?).await?.into_inner();
        let response = complete(channel, Some(token), flow).await?;
        ensure!(!response.proof.is_empty() && response.session.is_none() && response.user.is_none(), "Invalid fresh-authentication result");
        Some(response.proof)
    };
    let mut result = request(Some(token), body)?;
    if let Some(proof) = proof { result.metadata_mut().insert(PROOF_HEADER, proof.parse()?); }
    Ok(result)
}

pub async fn register(channel: Channel, token: &str, label: String, current_password: String) -> Result<()> {
    let body = BeginRegistrationRequest { label, current_password };
    let request = authorize(channel.clone(), token, Purpose::AddPasskey, body).await?;
    let flow = PasskeysClient::new(channel.clone()).begin_registration(request).await?.into_inner();
    let result = complete(channel, Some(token), flow).await?;
    ensure!(result.session.is_none() && result.user.is_none() && result.proof.is_empty(), "Invalid passkey enrollment result");
    Ok(())
}

pub async fn remove(channel: Channel, token: &str, id: String) -> Result<()> {
    let request = authorize(channel.clone(), token, Purpose::RemovePasskey, RemovePasskeyRequest { id }).await?;
    PasskeysClient::new(channel).remove(request).await?;
    Ok(())
}

#[cfg(test)]
mod tests;
