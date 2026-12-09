//! Optional ERP sign-in through an external SSH agent. Private keys never enter ERP.
pub mod agent;
use crate::{connection_management::ManagedSession, transport::authenticated_request};
pub use agent::{AgentKey, AgentKeys, AgentOptions};
use anyhow::{Context, Result, ensure};
use common::{
    proto::kompress::{
        connection_management::ClientInfo,
        ssh_auth::{ssh_auth_client::SshAuthClient, *},
    },
    ssh_auth,
};
use std::time::Duration;
use tonic::{Request, transport::Channel};
use uuid::Uuid;

fn request<T>(handle: Option<&str>, body: T) -> Result<Request<T>> {
    let mut request = match handle {
        Some(handle) => authenticated_request(Some(handle), body)?,
        None => Request::new(body),
    };
    request.set_timeout(Duration::from_secs(15));
    Ok(request)
}

fn validate(
    challenge: &Challenge,
    server: Uuid,
    key: &AgentKey,
    purpose: Purpose,
    user: Option<&str>,
) -> Result<()> {
    ssh_auth::message(challenge).map_err(anyhow::Error::msg)?;
    ensure!(
        challenge.server_id == server.to_string()
            && challenge.fingerprint == key.fingerprint
            && challenge.purpose == purpose as i32
            && user.is_none_or(|u| challenge.user_id == u),
        "SSH challenge does not match the selected server, account, key or operation"
    );
    Ok(())
}

async fn complete(
    client: &mut SshAuthClient<Channel>,
    handle: Option<&str>,
    options: &AgentOptions,
    key: &AgentKey,
    challenge: Challenge,
    server: Uuid,
    purpose: Purpose,
    user: Option<&str>,
) -> Result<FinishResponse> {
    let signature = async {
        validate(&challenge, server, key, purpose, user)?;
        agent::sign(options, key, &challenge).await
    }
    .await;
    let signature = match signature {
        Ok(signature) => signature,
        Err(error) => {
            if let Ok(request) = request(
                handle,
                CancelRequest {
                    id: challenge.id.clone(),
                },
            ) {
                let _ = client.cancel(request).await;
            }
            return Err(error);
        }
    };
    let response = client
        .finish(request(
            handle,
            FinishRequest {
                id: challenge.id,
                signature,
            },
        )?)
        .await?
        .into_inner();
    if purpose == Purpose::Login {
        ensure!(
            response.user_id == challenge.user_id,
            "SSH login returned a different account"
        );
    } else {
        ensure!(
            response.session.is_none(),
            "Registration unexpectedly returned a login session"
        );
    }
    Ok(response)
}

pub(crate) async fn login(
    channel: Channel,
    server: Uuid,
    identifier: String,
    client: ClientInfo,
    options: &AgentOptions,
    fingerprint: &str,
) -> Result<FinishResponse> {
    let key = agent::selected(options, fingerprint).await?;
    let mut rpc = SshAuthClient::new(channel);
    let challenge = rpc
        .begin_login(request(
            None,
            BeginLoginRequest {
                identifier,
                fingerprint: key.fingerprint.clone(),
                client: Some(client),
                purpose: Purpose::Login as i32,
            },
        )?)
        .await?
        .into_inner();
    complete(
        &mut rpc,
        None,
        options,
        &key,
        challenge,
        server,
        Purpose::Login,
        None,
    )
    .await
}

pub async fn verify(
    session: &ManagedSession,
    options: &AgentOptions,
    fingerprint: &str,
) -> Result<()> {
    session.renew(false).await?;
    let key = agent::selected(options, fingerprint).await?;
    let mut rpc = SshAuthClient::new(session.channel.clone());
    let challenge = rpc
        .begin_login(request(
            Some(&session.handle),
            BeginLoginRequest {
                identifier: String::new(),
                fingerprint: key.fingerprint.clone(),
                client: None,
                purpose: Purpose::Verify as i32,
            },
        )?)
        .await?
        .into_inner();
    complete(
        &mut rpc,
        Some(&session.handle),
        options,
        &key,
        challenge,
        session.server,
        Purpose::Verify,
        Some(&session.view()?.user_id),
    )
    .await?;
    session.renew(true).await?;
    Ok(())
}

pub async fn register(
    session: &ManagedSession,
    options: &AgentOptions,
    fingerprint: &str,
    label: String,
    current_password: String,
) -> Result<()> {
    session.renew(false).await?;
    let key = agent::selected(options, fingerprint).await?;
    let mut rpc = SshAuthClient::new(session.channel.clone());
    let challenge = rpc
        .begin_registration(request(
            Some(&session.handle),
            BeginRegistrationRequest {
                public_key: key.public_key.clone(),
                label,
                current_password,
            },
        )?)
        .await?
        .into_inner();
    // Renew before finishing in case approval takes longer than the current access token's lifetime.
    let signed = async {
        validate(
            &challenge,
            session.server,
            &key,
            Purpose::Register,
            Some(&session.view()?.user_id),
        )?;
        agent::sign(options, &key, &challenge).await
    }
    .await;
    let signature = match signed {
        Ok(signature) => signature,
        Err(error) => {
            if let Ok(request) = request(Some(&session.handle), CancelRequest { id: challenge.id })
            {
                let _ = rpc.cancel(request).await;
            }
            return Err(error);
        }
    };
    session.renew(false).await?;
    let response = rpc
        .finish(request(
            Some(&session.handle),
            FinishRequest {
                id: challenge.id,
                signature,
            },
        )?)
        .await?
        .into_inner();
    ensure!(
        response.session.is_none(),
        "Registration unexpectedly returned a session"
    );
    Ok(())
}

pub async fn list(session: &ManagedSession, user_id: String) -> Result<Vec<KeyInfo>> {
    session.renew(false).await?;
    Ok(SshAuthClient::new(session.channel.clone())
        .list(request(Some(&session.handle), ListKeysRequest { user_id })?)
        .await?
        .into_inner()
        .keys)
}

/// Returns true when this session was revoked along with the key.
pub async fn remove(
    session: &ManagedSession,
    id: String,
    user_id: String,
    current_password: String,
) -> Result<bool> {
    session.renew(false).await?;
    let response = SshAuthClient::new(session.channel.clone())
        .remove(request(
            Some(&session.handle),
            RemoveKeyRequest {
                id,
                user_id,
                current_password,
            },
        )?)
        .await?
        .into_inner();
    if response.current_session_revoked {
        session
            .forget()
            .await
            .context("Key removed; local session cleanup failed")?;
    }
    Ok(response.current_session_revoked)
}

#[cfg(test)]
mod tests;
