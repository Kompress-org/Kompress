use anyhow::{Context, Result, ensure};
use common::ssh_auth::{self, Algorithm, EcdsaCurve, HashAlg, NAMESPACE, Signature, SshSig};
use russh::keys::agent::{
    AgentIdentity,
    client::{AgentClient, AgentStream},
};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::time::timeout;

pub(crate) type Client = AgentClient<Box<dyn AgentStream + Send + Unpin>>;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentOptions {
    pub socket: Option<String>,
}
#[derive(Clone, Deserialize, Serialize)]
pub struct AgentKey {
    pub fingerprint: String,
    pub public_key: String,
}
#[derive(Clone, Deserialize, Serialize)]
pub struct AgentKeys {
    pub socket: String,
    pub keys: Vec<AgentKey>,
}

pub(crate) async fn connect(options: &AgentOptions) -> Result<(Client, String)> {
    let socket = options.socket.as_deref().filter(|s| !s.is_empty());
    #[cfg(unix)]
    let connection = async {
        let path = match socket {
            Some(path) => path.to_owned(),
            None => std::env::var("SSH_AUTH_SOCK").context(
                "SSH_AUTH_SOCK is unavailable; start your SSH agent or enter its socket path",
            )?,
        };
        Ok::<_, anyhow::Error>((AgentClient::connect_uds(&path).await?.dynamic(), path))
    };
    #[cfg(windows)]
    let connection = async {
        let path = socket.unwrap_or(r"\\.\pipe\openssh-ssh-agent");
        ensure!(
            path.starts_with(r"\\.\pipe\"),
            "Use a local Windows SSH-agent named pipe"
        );
        Ok::<_, anyhow::Error>((
            AgentClient::connect_named_pipe(path).await?.dynamic(),
            path.to_owned(),
        ))
    };
    #[cfg(not(any(unix, windows)))]
    let connection =
        async { anyhow::bail!("SSH-agent authentication is unavailable on this platform") };
    timeout(Duration::from_secs(5), connection).await.context("SSH agent connection timed out")?
        .context("Cannot connect to SSH agent. Start/unlock your agent and check its socket or named pipe")
}

pub async fn keys(options: &AgentOptions) -> Result<AgentKeys> {
    let (mut agent, socket) = connect(options).await?;
    let identities = timeout(Duration::from_secs(10), agent.request_identities())
        .await
        .context("SSH agent did not return its keys")??;
    ensure!(identities.len() <= 100, "SSH agent returned too many keys");
    let mut keys = Vec::new();
    for identity in identities {
        let AgentIdentity::PublicKey { key, .. } = identity else {
            continue;
        };
        let text = key.to_openssh()?;
        let Ok(key) = ssh_auth::public_key(&text) else {
            continue;
        };
        let fingerprint = ssh_auth::fingerprint(&key);
        if !keys.iter().any(|k: &AgentKey| k.fingerprint == fingerprint) {
            keys.push(AgentKey {
                fingerprint,
                public_key: key.to_openssh()?,
            });
        }
    }
    Ok(AgentKeys { socket, keys })
}

pub async fn selected(options: &AgentOptions, fingerprint: &str) -> Result<AgentKey> {
    keys(options)
        .await?
        .keys
        .into_iter()
        .find(|k| k.fingerprint == fingerprint)
        .context("Selected key is not available in the SSH agent; unlock it and reload keys")
}

pub(crate) async fn sign(
    options: &AgentOptions,
    key: &AgentKey,
    challenge: &common::proto::kompress::ssh_auth::Challenge,
) -> Result<String> {
    let (mut agent, _) = connect(options).await?;
    sign_with_agent(&mut agent, key, challenge).await
}

pub(super) async fn sign_with_agent<S: AgentStream + Unpin>(
    agent: &mut AgentClient<S>,
    key: &AgentKey,
    challenge: &common::proto::kompress::ssh_auth::Challenge,
) -> Result<String> {
    let public = ssh_auth::public_key(&key.public_key).map_err(anyhow::Error::msg)?;
    let message = ssh_auth::message(challenge).map_err(anyhow::Error::msg)?;
    let payload = SshSig::signed_data(NAMESPACE, HashAlg::Sha512, &message)?;
    let agent_key = russh::keys::PublicKey::from_openssh(&key.public_key)?;
    let rsa_hash =
        matches!(public.algorithm(), Algorithm::Rsa { .. }).then_some(russh::keys::HashAlg::Sha512);
    // No retry: approval is owned by the agent, and a timeout is a cancelled attempt.
    let signature = timeout(
        Duration::from_secs(120),
        agent.sign_request_signature(&agent_key, rsa_hash, &payload),
    )
    .await
    .context("SSH signing timed out; approve the request in your agent and try again")?
    .context("The SSH agent refused or could not sign the challenge")?;
    let algorithm = match signature.algorithm() {
        russh::keys::Algorithm::Ed25519 => Algorithm::Ed25519,
        russh::keys::Algorithm::Ecdsa {
            curve: russh::keys::EcdsaCurve::NistP256,
        } => Algorithm::Ecdsa {
            curve: EcdsaCurve::NistP256,
        },
        russh::keys::Algorithm::Ecdsa {
            curve: russh::keys::EcdsaCurve::NistP384,
        } => Algorithm::Ecdsa {
            curve: EcdsaCurve::NistP384,
        },
        russh::keys::Algorithm::Ecdsa {
            curve: russh::keys::EcdsaCurve::NistP521,
        } => Algorithm::Ecdsa {
            curve: EcdsaCurve::NistP521,
        },
        russh::keys::Algorithm::Rsa {
            hash: Some(russh::keys::HashAlg::Sha512),
        } => Algorithm::Rsa {
            hash: Some(HashAlg::Sha512),
        },
        russh::keys::Algorithm::Rsa {
            hash: Some(russh::keys::HashAlg::Sha256),
        } => Algorithm::Rsa {
            hash: Some(HashAlg::Sha256),
        },
        _ => anyhow::bail!("SSH agent returned an unsupported signature algorithm"),
    };
    let signature = Signature::new(algorithm, signature.as_bytes().to_vec())?;
    let pem = SshSig::new(
        public.key_data().clone(),
        NAMESPACE,
        HashAlg::Sha512,
        signature,
    )?
    .to_pem(ssh_auth::LineEnding::LF)?;
    ssh_auth::verify(&public, challenge, &pem).map_err(anyhow::Error::msg)?;
    Ok(pem)
}
