//! Native gRPC-over-SSH tunneling via `russh`.
//!
//! Endpoint syntax:
//! `ssh://user@host[:ssh_port][/remote_host:remote_port]`
//!
//! Defaults: `ssh_port = 22`, `remote_host = 127.0.0.1`, `remote_port = 50051`.

mod auth;
mod endpoint;
mod known_hosts;

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use hyper_util::rt::TokioIo;
use russh::keys::PublicKeyOrCertificate;
use tokio::sync::Mutex as AsyncMutex;
use tokio::time::timeout;
use tonic::transport::{Channel, Endpoint, Uri};
use tower::service_fn;
use uuid::Uuid;

pub use auth::{
    SshTunnelAuth, SshTunnelAuthKind, SshTunnelAuthStatus, clear_tunnel_auth, save_tunnel_auth,
    tunnel_auth_status,
};
pub use endpoint::{SshEndpoint, is_ssh_endpoint, normalize_ssh_endpoint, parse_ssh_endpoint};
pub use known_hosts::{forget_host_key, trust_host_key};

use auth::{authenticate_ssh_session, load_auth_record};
use endpoint::format_ssh_endpoint;
use known_hosts::{HostKeyDecision, verify_and_pin_host_key_in_dir};

static STORAGE_DIR: RwLock<Option<PathBuf>> = RwLock::new(None);
static POOL: OnceLock<Mutex<HashMap<String, PooledTunnel>>> = OnceLock::new();
static CONNECT_LOCKS: OnceLock<Mutex<HashMap<String, Arc<AsyncMutex<()>>>>> = OnceLock::new();

struct PooledTunnel {
    handle: Arc<russh::client::Handle<TunnelHandler>>,
    channel: Channel,
}

pub(crate) struct TunnelHandler {
    host: String,
    port: u16,
    storage_dir: PathBuf,
    mismatch: Arc<Mutex<Option<(String, String)>>>,
}

impl russh::client::Handler for TunnelHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> std::result::Result<bool, Self::Error> {
        let pubkey = server_public_key.public_key();
        match verify_and_pin_host_key_in_dir(
            &self.storage_dir,
            &self.host,
            self.port,
            &pubkey,
            true,
        ) {
            Ok(HostKeyDecision::Accepted) => Ok(true),
            Ok(HostKeyDecision::Mismatch { expected, actual }) => {
                if let Ok(mut slot) = self.mismatch.lock() {
                    *slot = Some((expected, actual));
                }
                Ok(false)
            }
            Err(err) => {
                tracing::warn!("Failed to verify or store SSH host key: {err}");
                Err(russh::Error::IO(std::io::Error::other(err.to_string())))
            }
        }
    }
}

/// Configure the process-wide storage directory for `ssh_known_hosts`
/// and fallback mode-0600 SSH tunnel authentication files.
pub fn configure_storage_dir(dir: PathBuf) {
    match STORAGE_DIR.write() {
        Ok(mut guard) => *guard = Some(dir),
        Err(poisoned) => *poisoned.into_inner() = Some(dir),
    }
}

pub(crate) fn storage_dir() -> PathBuf {
    let configured = match STORAGE_DIR.read() {
        Ok(guard) => guard.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    };
    if let Some(dir) = configured {
        return dir;
    }
    if let Some(home) = dirs::home_dir() {
        return home
            .join(".config")
            .join("kompress")
            .join("connection_management");
    }
    std::env::temp_dir()
}

pub(crate) fn ensure_private_dir(dir: &Path) -> Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)?;
    Ok(())
}

pub(crate) fn write_private_file_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .context("Target file path has no parent directory")?;
    ensure_private_dir(parent)?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .context("Target file path has invalid file name")?;
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        #[cfg(windows)]
        if path.exists() {
            let _ = std::fs::remove_file(path);
        }
        std::fs::rename(&tmp_path, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }
    result
}

fn pool() -> &'static Mutex<HashMap<String, PooledTunnel>> {
    POOL.get_or_init(|| Mutex::new(HashMap::new()))
}

fn connect_lock_for(normalized_endpoint: &str) -> Arc<AsyncMutex<()>> {
    let locks = CONNECT_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = locks
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Arc::clone(
        guard
            .entry(normalized_endpoint.to_owned())
            .or_insert_with(|| Arc::new(AsyncMutex::new(()))),
    )
}

fn pool_get_healthy(normalized_endpoint: &str) -> Option<Channel> {
    let mut guard = pool()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(entry) = guard.get(normalized_endpoint) {
        if !entry.handle.is_closed() {
            return Some(entry.channel.clone());
        }
        guard.remove(normalized_endpoint);
    }
    None
}

fn pool_insert(normalized_endpoint: String, tunnel: PooledTunnel) {
    let mut guard = pool()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.insert(normalized_endpoint, tunnel);
}

/// Synchronously close and remove any pooled SSH tunnel for the given endpoint.
pub fn invalidate_tunnel_sync(endpoint: &str) {
    let key = normalize_ssh_endpoint(endpoint).unwrap_or_else(|_| endpoint.trim().to_owned());
    let mut guard = pool()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.remove(&key);
}

pub(crate) fn invalidate_tunnels_for_host(host: &str, port: u16) {
    let mut guard = pool()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let matching_keys: Vec<String> = guard
        .keys()
        .filter(|key| parse_ssh_endpoint(key).is_ok_and(|ep| ep.host == host && ep.port == port))
        .cloned()
        .collect();
    for key in matching_keys {
        guard.remove(&key);
    }
}

/// Close and remove any pooled SSH tunnel for the given endpoint.
pub async fn invalidate_tunnel(endpoint: &str) {
    invalidate_tunnel_sync(endpoint);
}

/// Open (or reuse from the pool) a gRPC `Channel` tunneled over SSH to the remote gRPC endpoint.
pub async fn connect_channel(endpoint_url: &str) -> Result<Channel> {
    let ep = parse_ssh_endpoint(endpoint_url)?;
    let normalized = format_ssh_endpoint(&ep);

    if let Some(channel) = pool_get_healthy(&normalized) {
        return Ok(channel);
    }

    let endpoint_lock = connect_lock_for(&normalized);
    let _connect_guard = endpoint_lock.lock().await;

    if let Some(channel) = pool_get_healthy(&normalized) {
        return Ok(channel);
    }

    let dir = storage_dir();
    let auth = load_auth_record(&dir, &normalized)?;
    let mismatch: Arc<Mutex<Option<(String, String)>>> = Arc::new(Mutex::new(None));
    let handler = TunnelHandler {
        host: ep.host.clone(),
        port: ep.port,
        storage_dir: dir,
        mismatch: Arc::clone(&mismatch),
    };
    let config = Arc::new(russh::client::Config {
        keepalive_interval: Some(Duration::from_secs(10)),
        keepalive_max: 2,
        nodelay: true,
        ..Default::default()
    });

    let mut handle = match timeout(
        Duration::from_secs(10),
        russh::client::connect(config, (ep.host.as_str(), ep.port), handler),
    )
    .await
    {
        Ok(Ok(handle)) => handle,
        Ok(Err(err)) => {
            if let Some((expected, actual)) = mismatch.lock().ok().and_then(|mut slot| slot.take())
            {
                bail!(
                    "SSH host key changed for {}:{}: expected {}, got {}",
                    ep.host,
                    ep.port,
                    expected,
                    actual
                );
            }
            return Err(anyhow::Error::new(err)).with_context(|| {
                format!(
                    "Failed to establish SSH connection to {}:{}",
                    ep.host, ep.port
                )
            });
        }
        Err(_) => {
            bail!(
                "Timed out establishing SSH connection to {}:{}",
                ep.host,
                ep.port
            );
        }
    };

    authenticate_ssh_session(&mut handle, &ep, auth).await?;

    let handle = Arc::new(handle);
    let connector_handle = Arc::clone(&handle);
    let target_host = ep.remote_host.clone();
    let target_port = ep.remote_port as u32;
    let connector = service_fn(move |_: Uri| {
        let session = Arc::clone(&connector_handle);
        let host = target_host.clone();
        async move {
            let ssh_channel = session
                .channel_open_direct_tcpip(host, target_port, "127.0.0.1", 0)
                .await
                .map_err(std::io::Error::other)?;
            Ok::<_, std::io::Error>(TokioIo::new(ssh_channel.into_stream()))
        }
    });

    // The static URI supplies HTTP/2 authority metadata only; traffic flows in-memory over `connector`.
    let channel = Endpoint::from_static("http://127.0.0.1:50051")
        .connect_timeout(Duration::from_secs(5))
        .keep_alive_while_idle(true)
        .http2_keep_alive_interval(Duration::from_secs(10))
        .keep_alive_timeout(Duration::from_secs(5))
        .connect_with_connector(connector)
        .await
        .with_context(|| {
            format!(
                "Failed to connect to gRPC server {}:{} over SSH tunnel {}@{}:{}",
                ep.remote_host, ep.remote_port, ep.username, ep.host, ep.port
            )
        })?;

    pool_insert(
        normalized,
        PooledTunnel {
            handle,
            channel: channel.clone(),
        },
    );

    Ok(channel)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Trusted host keys and saved tunnel sign-ins are found only at this path.
    #[test]
    fn default_storage_stays_in_the_home_directory() {
        let home = std::env::home_dir().unwrap();
        assert_eq!(
            storage_dir(),
            home.join(".config")
                .join("kompress")
                .join("connection_management")
        );
    }
}
