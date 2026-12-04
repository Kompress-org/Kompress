//! Native gRPC-over-SSH tunneling via an in-process ephemeral loopback forwarder.
//!
//! Endpoint syntax:
//! `ssh://user@host[:ssh_port][/remote_host:remote_port]`
//!
//! Defaults: `ssh_port = 22`, `remote_host = 127.0.0.1`, `remote_port = 50051`.

use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::net::Ipv6Addr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail, ensure};
use russh::keys::agent::AgentIdentity;
use russh::keys::agent::client::{AgentClient, AgentStream};
use russh::keys::{HashAlg, PrivateKeyWithHashAlg, PublicKey, PublicKeyOrCertificate};
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tokio::sync::Mutex as AsyncMutex;
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tonic::transport::{Channel, Endpoint};
use url::{Host, Url};
use uuid::Uuid;

const DEFAULT_SSH_PORT: u16 = 22;
const DEFAULT_REMOTE_HOST: &str = "127.0.0.1";
const DEFAULT_REMOTE_PORT: u16 = 50051;
const KEYRING_SERVICE: &str = "komp_ac.ssh_tunnel";
const KNOWN_HOSTS_FILENAME: &str = "ssh_known_hosts.json";
const AUTH_FALLBACK_DIR: &str = "ssh_tunnel_auth";

static STORAGE_DIR: RwLock<Option<PathBuf>> = RwLock::new(None);
static KNOWN_HOSTS_LOCK: Mutex<()> = Mutex::new(());
static AUTH_STORE_LOCK: Mutex<()> = Mutex::new(());
static POOL: OnceLock<Mutex<HashMap<String, PooledTunnel>>> = OnceLock::new();
static CONNECT_LOCKS: OnceLock<Mutex<HashMap<String, Arc<AsyncMutex<()>>>>> = OnceLock::new();

type SshAgentClient = AgentClient<Box<dyn AgentStream + Send + Unpin>>;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SshEndpoint {
    pub username: String,
    pub host: String,
    pub port: u16,
    pub remote_host: String,
    pub remote_port: u16,
}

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

struct PooledTunnel {
    handle: Arc<russh::client::Handle<TunnelHandler>>,
    forwarder: JoinHandle<()>,
    channel: Channel,
}

struct TunnelHandler {
    host: String,
    port: u16,
    storage_dir: PathBuf,
    mismatch: Arc<Mutex<Option<(String, String)>>>,
}

#[derive(Debug, PartialEq, Eq)]
enum HostKeyDecision {
    Accepted,
    Mismatch { expected: String, actual: String },
}

impl russh::client::Handler for TunnelHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> std::result::Result<bool, Self::Error> {
        let pubkey = server_public_key.public_key();
        let actual = pubkey.fingerprint(HashAlg::Sha256).to_string();
        match verify_and_pin_host_key_in_dir(
            &self.storage_dir,
            &self.host,
            self.port,
            &pubkey,
            &actual,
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

/// Configure the process-wide storage directory for `ssh_known_hosts.json`
/// and fallback mode-0600 SSH tunnel authentication files.
pub fn configure_storage_dir(dir: PathBuf) {
    match STORAGE_DIR.write() {
        Ok(mut guard) => *guard = Some(dir),
        Err(poisoned) => *poisoned.into_inner() = Some(dir),
    }
}

fn storage_dir() -> PathBuf {
    let configured = match STORAGE_DIR.read() {
        Ok(guard) => guard.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    };
    if let Some(dir) = configured {
        return dir;
    }
    if let Some(home) = home_dir() {
        return home
            .join(".config")
            .join("komp_ac")
            .join("connection_management");
    }
    std::env::temp_dir()
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// Returns true if the endpoint starts with `ssh://` (case-insensitive, ignoring outer whitespace).
pub fn is_ssh_endpoint(endpoint: &str) -> bool {
    endpoint
        .trim()
        .get(..6)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("ssh://"))
}

/// Parse an SSH tunnel endpoint of the form
/// `ssh://user@host[:ssh_port][/remote_host:remote_port]`.
pub fn parse_ssh_endpoint(value: &str) -> Result<SshEndpoint> {
    let trimmed = value.trim();
    let url = Url::parse(trimmed)
        .map_err(|_| anyhow!("Enter an SSH server address like ssh://user@host"))?;
    ensure!(
        url.scheme() == "ssh",
        "Enter an SSH server address like ssh://user@host"
    );
    ensure!(
        url.password().is_none(),
        "SSH server addresses must not embed a password; configure tunnel credentials separately"
    );
    ensure!(
        url.query().is_none() && url.fragment().is_none(),
        "SSH server addresses must not contain query parameters or fragments"
    );
    ensure!(
        url.port() != Some(0),
        "SSH port must be between 1 and 65535"
    );

    let username = decode_and_validate_username(url.username())?;
    let host = extract_and_validate_host(&url)?;
    let port = url.port().unwrap_or(DEFAULT_SSH_PORT);
    let (remote_host, remote_port) = parse_remote_target(url.path())?;

    Ok(SshEndpoint {
        username,
        host,
        port,
        remote_host,
        remote_port,
    })
}

/// Parse and return the canonical string representation of an SSH tunnel endpoint.
///
/// Omits `:22`, omits `/127.0.0.1:50051`, lowercases domain hosts, and wraps IPv6
/// addresses in brackets.
pub fn normalize_ssh_endpoint(value: &str) -> Result<String> {
    let endpoint = parse_ssh_endpoint(value)?;
    Ok(format_ssh_endpoint(&endpoint))
}

fn format_ssh_endpoint(ep: &SshEndpoint) -> String {
    let host_fmt = format_host(&ep.host);
    let mut out = if ep.port == DEFAULT_SSH_PORT {
        format!("ssh://{}@{host_fmt}", ep.username)
    } else {
        format!("ssh://{}@{host_fmt}:{}", ep.username, ep.port)
    };
    if (ep.remote_host.as_str(), ep.remote_port) != (DEFAULT_REMOTE_HOST, DEFAULT_REMOTE_PORT) {
        let remote_fmt = format_host(&ep.remote_host);
        out.push('/');
        out.push_str(&remote_fmt);
        out.push(':');
        out.push_str(&ep.remote_port.to_string());
    }
    out
}

fn format_host(host: &str) -> String {
    if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_owned()
    }
}

fn host_key_id(host: &str, port: u16) -> String {
    format!("{host}:{port}")
}

fn decode_and_validate_username(raw: &str) -> Result<String> {
    let decoded = percent_decode_utf8(raw)?;
    ensure!(
        !decoded.is_empty(),
        "SSH server address must include a username (for example ssh://user@host)"
    );
    ensure!(
        !decoded.chars().any(|c| {
            c.is_control()
                || c.is_whitespace()
                || matches!(c, '@' | ':' | '/' | '?' | '#' | '\\' | '%')
        }),
        "SSH username contains invalid characters"
    );
    Ok(decoded)
}

fn percent_decode_utf8(input: &str) -> Result<String> {
    if !input.contains('%') {
        return Ok(input.to_owned());
    }
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            ensure!(
                i + 2 < bytes.len(),
                "Invalid percent-encoding in SSH username"
            );
            let hi = decode_hex_nibble(bytes[i + 1])?;
            let lo = decode_hex_nibble(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| anyhow!("SSH username is not valid UTF-8"))
}

fn decode_hex_nibble(byte: u8) -> Result<u8> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => bail!("Invalid percent-encoding in SSH username"),
    }
}

fn extract_and_validate_host(url: &Url) -> Result<String> {
    match url.host() {
        Some(Host::Domain(domain)) => {
            ensure!(!domain.is_empty(), "SSH server address must include a host");
            ensure!(
                !domain
                    .chars()
                    .any(|c| c.is_control() || c.is_whitespace() || c == '%'),
                "SSH server host contains invalid characters"
            );
            Ok(domain.to_ascii_lowercase())
        }
        Some(Host::Ipv4(ip)) => Ok(ip.to_string()),
        Some(Host::Ipv6(ip)) => Ok(ip.to_string()),
        None => bail!("SSH server address must include a host"),
    }
}

fn parse_remote_target(path: &str) -> Result<(String, u16)> {
    if path.is_empty() || path == "/" {
        return Ok((DEFAULT_REMOTE_HOST.to_owned(), DEFAULT_REMOTE_PORT));
    }
    let rest = path
        .strip_prefix('/')
        .ok_or_else(|| anyhow!("Invalid SSH remote target path"))?;
    ensure!(
        !rest.is_empty() && !rest.contains('/'),
        "SSH remote target must be /remote_host:remote_port without extra path segments"
    );
    ensure!(
        !rest.chars().any(|c| c.is_control() || c.is_whitespace()),
        "SSH remote target contains invalid characters"
    );

    let (remote_host, port_str) = if let Some(after_open) = rest.strip_prefix('[') {
        let (ipv6_str, port_str) = after_open
            .split_once("]:")
            .ok_or_else(|| anyhow!("SSH remote IPv6 target must use /[ipv6]:port syntax"))?;
        let ipv6: Ipv6Addr = ipv6_str
            .parse()
            .map_err(|_| anyhow!("SSH remote target has an invalid IPv6 address"))?;
        (ipv6.to_string(), port_str)
    } else {
        let (host_str, port_str) = rest
            .rsplit_once(':')
            .ok_or_else(|| anyhow!("SSH remote target must specify host:port"))?;
        ensure!(
            !host_str.is_empty()
                && !host_str.contains(':')
                && !host_str.contains('[')
                && !host_str.contains(']')
                && !host_str.contains('@')
                && !host_str.contains('%'),
            "SSH remote target host is invalid"
        );
        (host_str.to_ascii_lowercase(), port_str)
    };

    let remote_port: u16 = port_str
        .parse()
        .map_err(|_| anyhow!("SSH remote port must be a valid port number"))?;
    ensure!(
        remote_port != 0,
        "SSH remote port must be between 1 and 65535"
    );
    Ok((remote_host, remote_port))
}

fn ensure_private_dir(dir: &Path) -> Result<()> {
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

fn write_private_file_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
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

fn read_known_hosts_map(storage_dir: &Path) -> Result<BTreeMap<String, String>> {
    let path = storage_dir.join(KNOWN_HOSTS_FILENAME);
    match std::fs::read(&path) {
        Ok(bytes) => {
            let map: BTreeMap<String, String> =
                serde_json::from_slice(&bytes).context("Failed to parse ssh_known_hosts.json")?;
            Ok(map)
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(err) => Err(err.into()),
    }
}

fn write_known_hosts_map(storage_dir: &Path, map: &BTreeMap<String, String>) -> Result<()> {
    let path = storage_dir.join(KNOWN_HOSTS_FILENAME);
    let bytes = serde_json::to_vec_pretty(map)?;
    write_private_file_atomic(&path, &bytes)
}

fn verify_and_pin_host_key_in_dir(
    storage_dir: &Path,
    host: &str,
    port: u16,
    pubkey: &PublicKey,
    actual: &str,
    check_system_known_hosts: bool,
) -> Result<HostKeyDecision> {
    let _guard = KNOWN_HOSTS_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut known = read_known_hosts_map(storage_dir)?;
    let key_id = host_key_id(host, port);

    if let Some(expected) = known.get(&key_id) {
        if expected == actual {
            return Ok(HostKeyDecision::Accepted);
        }
        return Ok(HostKeyDecision::Mismatch {
            expected: expected.clone(),
            actual: actual.to_owned(),
        });
    }

    if check_system_known_hosts {
        match russh::keys::known_hosts::check_known_hosts(host, port, pubkey) {
            Ok(true) => {
                known.insert(key_id, actual.to_owned());
                write_known_hosts_map(storage_dir, &known)?;
                return Ok(HostKeyDecision::Accepted);
            }
            Err(russh::keys::Error::KeyChanged { .. }) => {
                return Ok(HostKeyDecision::Mismatch {
                    expected: "known_hosts".to_owned(),
                    actual: actual.to_owned(),
                });
            }
            Ok(false) | Err(_) => {
                // Fall through to TOFU pinning when ~/.ssh/known_hosts is absent or has no match.
            }
        }
    }

    known.insert(key_id, actual.to_owned());
    write_known_hosts_map(storage_dir, &known)?;
    Ok(HostKeyDecision::Accepted)
}

fn trust_host_key_in_dir(
    storage_dir: &Path,
    endpoint: &str,
    expected_fingerprint: Option<&str>,
    new_fingerprint: &str,
) -> Result<SshEndpoint> {
    let ep = parse_ssh_endpoint(endpoint)?;
    let trimmed_new = new_fingerprint.trim();
    ensure!(
        !trimmed_new.is_empty() && !trimmed_new.chars().any(char::is_control),
        "SSH host key fingerprint cannot be empty"
    );

    let _guard = KNOWN_HOSTS_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut known = read_known_hosts_map(storage_dir)?;
    let key_id = host_key_id(&ep.host, ep.port);

    if let Some(expected) = expected_fingerprint {
        let expected = expected.trim();
        if expected != "known_hosts"
            && let Some(current) = known.get(&key_id)
        {
            ensure!(
                current == expected,
                "Pinned SSH host key changed before trust update"
            );
        }
    }

    known.insert(key_id, trimmed_new.to_owned());
    write_known_hosts_map(storage_dir, &known)?;
    Ok(ep)
}

fn forget_host_key_in_dir(storage_dir: &Path, endpoint: &str) -> Result<SshEndpoint> {
    let ep = parse_ssh_endpoint(endpoint)?;
    let _guard = KNOWN_HOSTS_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut known = read_known_hosts_map(storage_dir)?;
    let key_id = host_key_id(&ep.host, ep.port);
    if known.remove(&key_id).is_some() {
        write_known_hosts_map(storage_dir, &known)?;
    }
    Ok(ep)
}

/// Pin or update the trusted host key fingerprint for an SSH endpoint.
pub fn trust_host_key(
    endpoint: &str,
    expected_fingerprint: Option<&str>,
    new_fingerprint: &str,
) -> Result<()> {
    let dir = storage_dir();
    let ep = trust_host_key_in_dir(&dir, endpoint, expected_fingerprint, new_fingerprint)?;
    invalidate_tunnels_for_host(&ep.host, ep.port);
    Ok(())
}

/// Remove the pinned host key for an SSH endpoint so the next connection performs TOFU again.
pub fn forget_host_key(endpoint: &str) -> Result<()> {
    let dir = storage_dir();
    let ep = forget_host_key_in_dir(&dir, endpoint)?;
    invalidate_tunnels_for_host(&ep.host, ep.port);
    Ok(())
}

fn auth_storage_key(normalized_endpoint: &str) -> String {
    Uuid::new_v5(&Uuid::NAMESPACE_URL, normalized_endpoint.as_bytes()).to_string()
}

fn auth_fallback_path(storage_dir: &Path, key: &str) -> PathBuf {
    storage_dir
        .join(AUTH_FALLBACK_DIR)
        .join(format!("{key}.json"))
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "macos",
    target_os = "ios",
    target_os = "windows"
))]
fn try_keyring_save(key: &str, payload: &[u8]) -> Result<()> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, key)?;
    entry.set_secret(payload)?;
    Ok(())
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "macos",
    target_os = "ios",
    target_os = "windows"
)))]
fn try_keyring_save(_key: &str, _payload: &[u8]) -> Result<()> {
    bail!("OS keyring unavailable on this platform")
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "macos",
    target_os = "ios",
    target_os = "windows"
))]
fn try_keyring_load(key: &str) -> Option<Vec<u8>> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, key).ok()?;
    entry.get_secret().ok()
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "macos",
    target_os = "ios",
    target_os = "windows"
)))]
fn try_keyring_load(_key: &str) -> Option<Vec<u8>> {
    None
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "macos",
    target_os = "ios",
    target_os = "windows"
))]
fn try_keyring_delete(key: &str) {
    if let Ok(entry) = keyring::Entry::new(KEYRING_SERVICE, key) {
        let _ = entry.delete_credential();
    }
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "macos",
    target_os = "ios",
    target_os = "windows"
)))]
fn try_keyring_delete(_key: &str) {}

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

fn load_auth_record(storage_dir: &Path, normalized_endpoint: &str) -> Result<SshTunnelAuth> {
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
        if !entry.handle.is_closed() && !entry.forwarder.is_finished() {
            return Some(entry.channel.clone());
        }
        if let Some(stale) = guard.remove(normalized_endpoint) {
            stale.forwarder.abort();
        }
    }
    None
}

fn pool_insert(normalized_endpoint: String, tunnel: PooledTunnel) {
    let mut guard = pool()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(old) = guard.insert(normalized_endpoint, tunnel) {
        old.forwarder.abort();
    }
}

/// Synchronously close and remove any pooled SSH tunnel for the given endpoint.
pub fn invalidate_tunnel_sync(endpoint: &str) {
    let key = normalize_ssh_endpoint(endpoint).unwrap_or_else(|_| endpoint.trim().to_owned());
    let mut guard = pool()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(old) = guard.remove(&key) {
        old.forwarder.abort();
    }
}

fn invalidate_tunnels_for_host(host: &str, port: u16) {
    let mut guard = pool()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let matching_keys: Vec<String> = guard
        .keys()
        .filter(|key| parse_ssh_endpoint(key).is_ok_and(|ep| ep.host == host && ep.port == port))
        .cloned()
        .collect();
    for key in matching_keys {
        if let Some(old) = guard.remove(&key) {
            old.forwarder.abort();
        }
    }
}

/// Close and remove any pooled SSH tunnel for the given endpoint.
pub async fn invalidate_tunnel(endpoint: &str) {
    invalidate_tunnel_sync(endpoint);
}

async fn connect_ssh_agent(socket: Option<&str>) -> Result<SshAgentClient> {
    let socket = socket.map(str::trim).filter(|s| !s.is_empty());
    #[cfg(unix)]
    let connection = async {
        let path = match socket {
            Some(path) => path.to_owned(),
            None => std::env::var("SSH_AUTH_SOCK").context(
                "SSH_AUTH_SOCK is unavailable; start your SSH agent or configure its socket path",
            )?,
        };
        Ok::<_, anyhow::Error>(AgentClient::connect_uds(&path).await?.dynamic())
    };
    #[cfg(windows)]
    let connection = async {
        let path = socket.unwrap_or(r"\\.\pipe\openssh-ssh-agent");
        ensure!(
            path.starts_with(r"\\.\pipe\"),
            "Use a local Windows SSH-agent named pipe"
        );
        Ok::<_, anyhow::Error>(AgentClient::connect_named_pipe(path).await?.dynamic())
    };
    #[cfg(not(any(unix, windows)))]
    let connection = async { bail!("SSH agent authentication is unavailable on this platform") };

    timeout(Duration::from_secs(5), connection)
        .await
        .context("SSH agent connection timed out")?
        .context("Cannot connect to SSH agent")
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
    let mut agent = connect_ssh_agent(socket).await?;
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

async fn authenticate_ssh_session(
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

            if let Some(home) = home_dir() {
                let ssh_dir = home.join(".ssh");
                for filename in ["id_ed25519", "id_ecdsa", "id_rsa"] {
                    if handle.is_closed() {
                        break;
                    }
                    let path = ssh_dir.join(filename);
                    let Ok(pem) = std::fs::read_to_string(&path) else {
                        continue;
                    };
                    let Ok(key) = russh::keys::decode_secret_key(&pem, None) else {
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
        keepalive_interval: Some(Duration::from_secs(15)),
        keepalive_max: 3,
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
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .context("Failed to bind local loopback port for SSH tunnel")?;
    let local_port = listener
        .local_addr()
        .context("Failed to inspect local loopback port for SSH tunnel")?
        .port();

    let forward_handle = Arc::clone(&handle);
    let remote_host = ep.remote_host.clone();
    let remote_port = ep.remote_port as u32;
    let forwarder = tokio::spawn(async move {
        loop {
            let Ok((mut tcp, peer_addr)) = listener.accept().await else {
                break;
            };
            if forward_handle.is_closed() {
                break;
            }
            let _ = tcp.set_nodelay(true);
            let session = Arc::clone(&forward_handle);
            let target_host = remote_host.clone();
            let originator_port = peer_addr.port() as u32;
            tokio::spawn(async move {
                let Ok(ssh_channel) = session
                    .channel_open_direct_tcpip(
                        target_host,
                        remote_port,
                        "127.0.0.1",
                        originator_port,
                    )
                    .await
                else {
                    return;
                };
                let mut ssh_stream = ssh_channel.into_stream();
                let _ = tokio::io::copy_bidirectional(&mut tcp, &mut ssh_stream).await;
            });
        }
    });

    let endpoint = match Endpoint::new(format!("http://127.0.0.1:{local_port}")) {
        Ok(endpoint) => endpoint
            .connect_timeout(Duration::from_secs(5))
            .tcp_keepalive(Some(Duration::from_secs(30)))
            .keep_alive_while_idle(true)
            .http2_keep_alive_interval(Duration::from_secs(15))
            .keep_alive_timeout(Duration::from_secs(5)),
        Err(err) => {
            forwarder.abort();
            return Err(anyhow::Error::new(err))
                .context("Local SSH tunnel endpoint is not a valid URI");
        }
    };

    let channel = match endpoint.connect().await {
        Ok(channel) => channel,
        Err(err) => {
            forwarder.abort();
            return Err(anyhow::Error::new(err)).with_context(|| {
                format!(
                    "Failed to connect to gRPC server {}:{} over SSH tunnel {}@{}:{}",
                    ep.remote_host, ep.remote_port, ep.username, ep.host, ep.port
                )
            });
        }
    };

    pool_insert(
        normalized,
        PooledTunnel {
            handle,
            forwarder,
            channel: channel.clone(),
        },
    );

    Ok(channel)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(prefix: &str) -> Self {
            let path = std::env::temp_dir().join(format!("{prefix}-{}", Uuid::new_v4()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn detects_ssh_endpoints_case_insensitively() {
        assert!(is_ssh_endpoint("ssh://alice@erp.example"));
        assert!(is_ssh_endpoint("  SSH://alice@erp.example:2222  "));
        assert!(!is_ssh_endpoint("https://erp.example"));
        assert!(!is_ssh_endpoint("http://127.0.0.1:50051"));
        assert!(!is_ssh_endpoint(""));
        assert!(!is_ssh_endpoint("š"));
    }

    #[test]
    fn parses_and_normalizes_valid_ssh_endpoints() {
        let ep = parse_ssh_endpoint(" SSH://alice@ERP.Example:22/ ").unwrap();
        assert_eq!(
            ep,
            SshEndpoint {
                username: "alice".into(),
                host: "erp.example".into(),
                port: 22,
                remote_host: "127.0.0.1".into(),
                remote_port: 50051,
            }
        );
        assert_eq!(
            normalize_ssh_endpoint(" SSH://alice@ERP.Example:22/ ").unwrap(),
            "ssh://alice@erp.example"
        );
        assert_eq!(
            normalize_ssh_endpoint("ssh://alice@erp.example/127.0.0.1:50051").unwrap(),
            "ssh://alice@erp.example"
        );
        assert_eq!(
            normalize_ssh_endpoint("ssh://alice@erp.example:2222").unwrap(),
            "ssh://alice@erp.example:2222"
        );
        assert_eq!(
            normalize_ssh_endpoint("ssh://alice@erp.example/127.0.0.1:50052").unwrap(),
            "ssh://alice@erp.example/127.0.0.1:50052"
        );
        assert_eq!(
            normalize_ssh_endpoint("ssh://alice@erp.example:2222/LOCALHOST:50051").unwrap(),
            "ssh://alice@erp.example:2222/localhost:50051"
        );

        let ipv6 = parse_ssh_endpoint("ssh://alice@[0:0::1]:22/[0:0::1]:50052").unwrap();
        assert_eq!(ipv6.host, "::1");
        assert_eq!(ipv6.port, 22);
        assert_eq!(ipv6.remote_host, "::1");
        assert_eq!(ipv6.remote_port, 50052);
        assert_eq!(
            normalize_ssh_endpoint("ssh://alice@[0:0::1]:22/[0:0::1]:50052").unwrap(),
            "ssh://alice@[::1]/[::1]:50052"
        );
        assert_eq!(
            normalize_ssh_endpoint("ssh://alice@[2001:db8::1]:2222").unwrap(),
            "ssh://alice@[2001:db8::1]:2222"
        );
    }

    #[test]
    fn rejects_invalid_ssh_endpoints() {
        for invalid in [
            "https://alice@erp.example",
            "ssh://erp.example",
            "ssh://@erp.example",
            "ssh://alice:secret@erp.example",
            "ssh://alice:@erp.example",
            "ssh://alice@erp.example:0",
            "ssh://alice@erp.example/127.0.0.1:0",
            "ssh://alice@erp.example/127.0.0.1",
            "ssh://alice@erp.example/:50051",
            "ssh://alice@erp.example/a/b",
            "ssh://alice@erp.example?token=1",
            "ssh://alice@erp.example#section",
            "ssh://alice@",
            "ssh://alice%0a@erp.example",
        ] {
            assert!(
                parse_ssh_endpoint(invalid).is_err(),
                "expected invalid SSH endpoint to be rejected: {invalid}"
            );
        }
    }

    #[test]
    fn host_key_tofu_pin_mismatch_trust_and_forget() {
        let temp = TempDirGuard::new("komp-ssh-known-hosts");
        let first_key = PublicKey::from_openssh(
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJdD7y3aLq454yWBdwLWbieU1ebz9/cu7/QEXn9OIeZJ",
        )
        .unwrap();
        let second_key = PublicKey::from_openssh(
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIA6rWI3G2sz07DnfFlrouTcysQlj2P+jpNSOEWD9OJ3X",
        )
        .unwrap();
        let fp1 = first_key.fingerprint(HashAlg::Sha256).to_string();
        let fp2 = second_key.fingerprint(HashAlg::Sha256).to_string();
        assert_ne!(fp1, fp2);

        // First connection performs TOFU pin.
        let decision = verify_and_pin_host_key_in_dir(
            temp.path(),
            "erp.example",
            2222,
            &first_key,
            &fp1,
            false,
        )
        .unwrap();
        assert_eq!(decision, HostKeyDecision::Accepted);

        // Matching key is accepted.
        let decision = verify_and_pin_host_key_in_dir(
            temp.path(),
            "erp.example",
            2222,
            &first_key,
            &fp1,
            false,
        )
        .unwrap();
        assert_eq!(decision, HostKeyDecision::Accepted);

        // Different key triggers mismatch with expected & actual fingerprints.
        let decision = verify_and_pin_host_key_in_dir(
            temp.path(),
            "erp.example",
            2222,
            &second_key,
            &fp2,
            false,
        )
        .unwrap();
        assert_eq!(
            decision,
            HostKeyDecision::Mismatch {
                expected: fp1.clone(),
                actual: fp2.clone(),
            }
        );

        // Trust update rejects stale expected fingerprint.
        assert!(
            trust_host_key_in_dir(
                temp.path(),
                "ssh://alice@erp.example:2222",
                Some("SHA256:wrong"),
                &fp2,
            )
            .is_err()
        );

        // Trust update accepts matching expected fingerprint and updates the pin.
        trust_host_key_in_dir(
            temp.path(),
            "ssh://alice@erp.example:2222",
            Some(&fp1),
            &fp2,
        )
        .unwrap();

        let decision = verify_and_pin_host_key_in_dir(
            temp.path(),
            "erp.example",
            2222,
            &second_key,
            &fp2,
            false,
        )
        .unwrap();
        assert_eq!(decision, HostKeyDecision::Accepted);

        // Forgetting removes the pin so TOFU accepts the first key again.
        forget_host_key_in_dir(temp.path(), "ssh://alice@erp.example:2222").unwrap();
        let decision = verify_and_pin_host_key_in_dir(
            temp.path(),
            "erp.example",
            2222,
            &first_key,
            &fp1,
            false,
        )
        .unwrap();
        assert_eq!(decision, HostKeyDecision::Accepted);
    }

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
}
