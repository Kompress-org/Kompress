//! SSH tunnel authentication storage (OS keyring + Android/headless private file)
//! and session authentication (reusing `crate::ssh_auth::agent`).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use russh::keys::agent::AgentIdentity;
use russh::keys::{HashAlg, PrivateKeyWithHashAlg};
use serde::{Deserialize, Serialize};
use tokio::time::timeout;
use uuid::Uuid;

use crate::ssh_auth::agent::{self, AgentOptions};

use super::endpoint::{SshEndpoint, normalize_ssh_endpoint};
use super::{TunnelHandler, invalidate_tunnel_sync, storage_dir, write_private_file_atomic};

const KEYRING_SERVICE: &str = "kompress.ssh_tunnel";
const AUTH_FALLBACK_DIR: &str = "ssh_tunnel_auth";

static AUTH_STORE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SshTunnelAuth {
    Auto,
    PrivateKey {
        private_key_pem: String,
        passphrase: Option<String>,
    },
    Password {
        password: String,
    },
    Agent {
        socket: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SshTunnelAuthKind {
    Auto,
    PrivateKey,
    Password,
    Agent,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SshTunnelAuthStatus {
    pub kind: SshTunnelAuthKind,
    pub has_passphrase: bool,
    pub agent_socket: Option<String>,
    pub key_fingerprint: Option<String>,
}

fn auth_storage_key(normalized_endpoint: &str) -> String {
    Uuid::new_v5(&Uuid::NAMESPACE_URL, normalized_endpoint.as_bytes()).to_string()
}

fn auth_fallback_path(storage_dir: &Path, key: &str) -> PathBuf {
    storage_dir
        .join(AUTH_FALLBACK_DIR)
        .join(format!("{key}.json"))
}

fn try_keyring_save(key: &str, payload: &[u8]) -> Result<()> {
    let entry = crate::keyring_store::entry(KEYRING_SERVICE, key)?;
    entry.set_secret(payload)?;
    Ok(())
}

fn try_keyring_load(key: &str) -> Option<Vec<u8>> {
    let entry = crate::keyring_store::entry(KEYRING_SERVICE, key).ok()?;
    entry.get_secret().ok()
}

fn try_keyring_delete(key: &str) {
    if let Ok(entry) = crate::keyring_store::entry(KEYRING_SERVICE, key) {
        let _ = entry.delete_credential();
    }
}

fn store_auth_record(
    storage_dir: &Path,
    normalized_endpoint: &str,
    auth: &SshTunnelAuth,
) -> Result<()> {
    let key = auth_storage_key(normalized_endpoint);
    let payload = serde_json::to_vec(auth)?;
    let fallback_path = auth_fallback_path(storage_dir, &key);

    let _guard = AUTH_STORE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    match try_keyring_save(&key, &payload) {
        Ok(()) => {
            if let Err(err) = std::fs::remove_file(&fallback_path)
                && err.kind() != std::io::ErrorKind::NotFound
            {
                tracing::debug!("Failed to remove fallback SSH tunnel auth file: {err}");
            }
            Ok(())
        }
        Err(err) => {
            tracing::debug!(
                "OS keyring unavailable for SSH tunnel auth ({err}); using private file"
            );
            try_keyring_delete(&key);
            write_private_file_atomic(&fallback_path, &payload)
        }
    }
}

pub(crate) fn load_auth_record(
    storage_dir: &Path,
    normalized_endpoint: &str,
) -> Result<SshTunnelAuth> {
    let key = auth_storage_key(normalized_endpoint);
    let fallback_path = auth_fallback_path(storage_dir, &key);

    let _guard = AUTH_STORE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(bytes) = try_keyring_load(&key) {
        let auth: SshTunnelAuth =
            serde_json::from_slice(&bytes).context("Failed to decode stored SSH tunnel auth")?;
        return Ok(auth);
    }

    match std::fs::read(&fallback_path) {
        Ok(bytes) => {
            let auth: SshTunnelAuth = serde_json::from_slice(&bytes)
                .context("Failed to decode stored SSH tunnel auth file")?;
            Ok(auth)
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(SshTunnelAuth::Auto),
        Err(err) => Err(err.into()),
    }
}

fn delete_auth_record(storage_dir: &Path, normalized_endpoint: &str) -> Result<()> {
    let key = auth_storage_key(normalized_endpoint);
    let fallback_path = auth_fallback_path(storage_dir, &key);

    let _guard = AUTH_STORE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    try_keyring_delete(&key);
    match std::fs::remove_file(&fallback_path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

fn auth_status_from_record(auth: &SshTunnelAuth) -> SshTunnelAuthStatus {
    match auth {
        SshTunnelAuth::Auto => SshTunnelAuthStatus {
            kind: SshTunnelAuthKind::Auto,
            has_passphrase: false,
            agent_socket: None,
            key_fingerprint: None,
        },
        SshTunnelAuth::PrivateKey {
            private_key_pem,
            passphrase,
        } => {
            let non_empty_passphrase = passphrase.as_deref().filter(|s| !s.is_empty());
            let key_fingerprint =
                russh::keys::decode_secret_key(private_key_pem, non_empty_passphrase)
                    .ok()
                    .map(|key| key.public_key().fingerprint(HashAlg::Sha256).to_string());
            SshTunnelAuthStatus {
                kind: SshTunnelAuthKind::PrivateKey,
                has_passphrase: non_empty_passphrase.is_some(),
                agent_socket: None,
                key_fingerprint,
            }
        }
        SshTunnelAuth::Password { .. } => SshTunnelAuthStatus {
            kind: SshTunnelAuthKind::Password,
            has_passphrase: false,
            agent_socket: None,
            key_fingerprint: None,
        },
        SshTunnelAuth::Agent { socket } => SshTunnelAuthStatus {
            kind: SshTunnelAuthKind::Agent,
            has_passphrase: false,
            agent_socket: socket
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            key_fingerprint: None,
        },
    }
}

/// Save SSH tunnel authentication settings for an endpoint and return their non-secret status.
pub fn save_tunnel_auth(endpoint: &str, auth: SshTunnelAuth) -> Result<SshTunnelAuthStatus> {
    let normalized = normalize_ssh_endpoint(endpoint)?;
    let dir = storage_dir();

    match auth {
        SshTunnelAuth::Auto => {
            delete_auth_record(&dir, &normalized)?;
            invalidate_tunnel_sync(&normalized);
            Ok(auth_status_from_record(&SshTunnelAuth::Auto))
        }
        SshTunnelAuth::PrivateKey {
            private_key_pem,
            passphrase,
        } => {
            ensure!(
                !private_key_pem.trim().is_empty(),
                "SSH private key cannot be empty"
            );
            let clean_passphrase = passphrase.filter(|s| !s.is_empty());
            let decoded =
                russh::keys::decode_secret_key(&private_key_pem, clean_passphrase.as_deref())
                    .context("Invalid SSH private key or passphrase")?;
            let fingerprint = decoded
                .public_key()
                .fingerprint(HashAlg::Sha256)
                .to_string();
            let has_passphrase = clean_passphrase.is_some();
            let record = SshTunnelAuth::PrivateKey {
                private_key_pem,
                passphrase: clean_passphrase,
            };
            store_auth_record(&dir, &normalized, &record)?;
            invalidate_tunnel_sync(&normalized);
            Ok(SshTunnelAuthStatus {
                kind: SshTunnelAuthKind::PrivateKey,
                has_passphrase,
                agent_socket: None,
                key_fingerprint: Some(fingerprint),
            })
        }
        SshTunnelAuth::Password { password } => {
            ensure!(!password.is_empty(), "SSH password cannot be empty");
            let record = SshTunnelAuth::Password { password };
            store_auth_record(&dir, &normalized, &record)?;
            invalidate_tunnel_sync(&normalized);
            Ok(SshTunnelAuthStatus {
                kind: SshTunnelAuthKind::Password,
                has_passphrase: false,
                agent_socket: None,
                key_fingerprint: None,
            })
        }
        SshTunnelAuth::Agent { socket } => {
            let clean_socket = socket
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let record = SshTunnelAuth::Agent {
                socket: clean_socket.clone(),
            };
            store_auth_record(&dir, &normalized, &record)?;
            invalidate_tunnel_sync(&normalized);
            Ok(SshTunnelAuthStatus {
                kind: SshTunnelAuthKind::Agent,
                has_passphrase: false,
                agent_socket: clean_socket,
                key_fingerprint: None,
            })
        }
    }
}

/// Remove any saved SSH tunnel authentication credentials for an endpoint (reverts to `Auto`).
pub fn clear_tunnel_auth(endpoint: &str) -> Result<()> {
    let normalized = normalize_ssh_endpoint(endpoint)?;
    let dir = storage_dir();
    delete_auth_record(&dir, &normalized)?;
    invalidate_tunnel_sync(&normalized);
    Ok(())
}

/// Read the non-secret authentication status configured for an SSH endpoint.
pub fn tunnel_auth_status(endpoint: &str) -> Result<SshTunnelAuthStatus> {
    let normalized = normalize_ssh_endpoint(endpoint)?;
    let dir = storage_dir();
    let auth = load_auth_record(&dir, &normalized)?;
    Ok(auth_status_from_record(&auth))
}

async fn negotiate_rsa_hash(handle: &russh::client::Handle<TunnelHandler>) -> Option<HashAlg> {
    handle
        .best_supported_rsa_hash()
        .await
        .ok()
        .flatten()
        .flatten()
}

async fn authenticate_with_agent(
    handle: &mut russh::client::Handle<TunnelHandler>,
    username: &str,
    socket: Option<&str>,
    rsa_hash: Option<HashAlg>,
) -> Result<bool> {
    let options = AgentOptions {
        socket: socket
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
    };
    let (mut agent, _) = agent::connect(&options).await?;
    let identities = timeout(Duration::from_secs(10), agent.request_identities())
        .await
        .context("SSH agent did not return its keys in time")??;

    for identity in identities {
        if handle.is_closed() {
            break;
        }
        let auth_res = match identity {
            AgentIdentity::PublicKey { key, .. } => {
                let key_hash = key.algorithm().is_rsa().then_some(rsa_hash).flatten();
                handle
                    .authenticate_publickey_with(username, key, key_hash, &mut agent)
                    .await
            }
            AgentIdentity::Certificate { certificate, .. } => {
                let key_hash = certificate
                    .algorithm()
                    .is_rsa()
                    .then_some(rsa_hash)
                    .flatten();
                handle
                    .authenticate_certificate_with(username, certificate, key_hash, &mut agent)
                    .await
            }
        };
        if matches!(auth_res, Ok(ref res) if res.success()) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) async fn authenticate_ssh_session(
    handle: &mut russh::client::Handle<TunnelHandler>,
    ep: &SshEndpoint,
    auth: SshTunnelAuth,
) -> Result<()> {
    match auth {
        SshTunnelAuth::PrivateKey {
            private_key_pem,
            passphrase,
        } => {
            let key = russh::keys::decode_secret_key(
                &private_key_pem,
                passphrase.as_deref().filter(|s| !s.is_empty()),
            )
            .context("Failed to decode configured SSH private key")?;
            let rsa_hash = negotiate_rsa_hash(handle).await;
            let res = handle
                .authenticate_publickey(
                    &ep.username,
                    PrivateKeyWithHashAlg::new(Arc::new(key), rsa_hash),
                )
                .await
                .context("SSH public-key authentication failed")?;
            ensure!(
                res.success(),
                "SSH private key authentication was rejected for {}@{}:{}",
                ep.username,
                ep.host,
                ep.port
            );
            Ok(())
        }
        SshTunnelAuth::Password { password } => {
            let res = handle
                .authenticate_password(&ep.username, &password)
                .await
                .context("SSH password authentication failed")?;
            ensure!(
                res.success(),
                "SSH password authentication was rejected for {}@{}:{}",
                ep.username,
                ep.host,
                ep.port
            );
            Ok(())
        }
        SshTunnelAuth::Agent { socket } => {
            let rsa_hash = negotiate_rsa_hash(handle).await;
            let ok =
                authenticate_with_agent(handle, &ep.username, socket.as_deref(), rsa_hash).await?;
            ensure!(
                ok,
                "SSH agent authentication failed for {}@{}:{}",
                ep.username,
                ep.host,
                ep.port
            );
            Ok(())
        }
        SshTunnelAuth::Auto => {
            let rsa_hash = negotiate_rsa_hash(handle).await;
            if matches!(
                authenticate_with_agent(handle, &ep.username, None, rsa_hash).await,
                Ok(true)
            ) {
                return Ok(());
            }

            if let Some(home) = dirs::home_dir() {
                let ssh_dir = home.join(".ssh");
                for filename in ["id_ed25519", "id_ecdsa", "id_rsa"] {
                    if handle.is_closed() {
                        break;
                    }
                    let path = ssh_dir.join(filename);
                    let Ok(key) = russh::keys::load_secret_key(&path, None) else {
                        continue;
                    };
                    let res = handle
                        .authenticate_publickey(
                            &ep.username,
                            PrivateKeyWithHashAlg::new(Arc::new(key), rsa_hash),
                        )
                        .await;
                    if matches!(res, Ok(ref auth_res) if auth_res.success()) {
                        return Ok(());
                    }
                }
            }

            bail!(
                "SSH authentication failed for {}@{}:{}. Start your SSH agent or configure a private key or password for this server.",
                ep.username,
                ep.host,
                ep.port
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssh_tunnel_auth_serializes_with_kind_tag() {
        let value = serde_json::to_value(SshTunnelAuth::Auto).unwrap();
        assert_eq!(value, serde_json::json!({ "kind": "auto" }));

        let value = serde_json::to_value(SshTunnelAuth::Agent {
            socket: Some("/tmp/agent.sock".into()),
        })
        .unwrap();
        assert_eq!(
            value,
            serde_json::json!({ "kind": "agent", "socket": "/tmp/agent.sock" })
        );
    }

    #[test]
    fn auth_status_never_leaks_password() {
        let status = auth_status_from_record(&SshTunnelAuth::Password {
            password: "top-secret-password".into(),
        });
        assert_eq!(status.kind, SshTunnelAuthKind::Password);
        assert!(!status.has_passphrase);
        assert!(status.key_fingerprint.is_none());
        assert!(status.agent_socket.is_none());
    }

    #[test]
    fn the_client_offers_the_algorithms_of_common_ssh_servers() {
        let offered = russh::Preferred::DEFAULT;
        let ciphers: Vec<&str> = offered.cipher.iter().map(AsRef::as_ref).collect();
        for cipher in [
            "chacha20-poly1305@openssh.com",
            "aes256-gcm@openssh.com",
            "aes256-ctr",
        ] {
            assert!(ciphers.contains(&cipher), "{cipher}");
        }
        let exchanges: Vec<&str> = offered.kex.iter().map(AsRef::as_ref).collect();
        for exchange in [
            "mlkem768x25519-sha256",
            "curve25519-sha256",
            "diffie-hellman-group-exchange-sha256",
            "diffie-hellman-group14-sha256",
        ] {
            assert!(exchanges.contains(&exchange), "{exchange}");
        }
        for key in [
            "ssh-ed25519",
            "ecdsa-sha2-nistp256",
            "ecdsa-sha2-nistp384",
            "ecdsa-sha2-nistp521",
            "rsa-sha2-512",
        ] {
            assert!(offered.key.iter().any(|offered| offered.as_str() == key), "{key}");
        }
    }

    #[test]
    fn private_keys_open_only_with_their_passphrase() {
        use russh::keys::{Algorithm, EcdsaCurve, PrivateKey, decode_secret_key, key::safe_rng};

        let mut rng = safe_rng();
        for algorithm in [
            Algorithm::Ed25519,
            Algorithm::Ecdsa {
                curve: EcdsaCurve::NistP256,
            },
        ] {
            let key = PrivateKey::random(&mut rng, algorithm).unwrap();
            let pem = key
                .encrypt(&mut rng, "passphrase")
                .unwrap()
                .to_openssh(russh::keys::ssh_key::LineEnding::LF)
                .unwrap();
            assert!(decode_secret_key(&pem, None).is_err());
            let opened = decode_secret_key(&pem, Some("passphrase")).unwrap();
            assert_eq!(opened.public_key(), key.public_key());
        }
    }
}
