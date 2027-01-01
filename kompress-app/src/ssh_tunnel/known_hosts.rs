//! OpenSSH-format host-key verification and TOFU pinning via `russh::keys::known_hosts`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use anyhow::{Context, Result, ensure};
use russh::keys::known_hosts::{known_host_keys, known_host_keys_path, learn_known_hosts_path};
use russh::keys::{HashAlg, PublicKey};

use super::endpoint::{SshEndpoint, host_key_id, parse_ssh_endpoint};
use super::{
    ensure_private_dir, invalidate_tunnels_for_host, storage_dir, write_private_file_atomic,
};

const KNOWN_HOSTS_FILENAME: &str = "ssh_known_hosts";

static KNOWN_HOSTS_LOCK: Mutex<()> = Mutex::new(());
/// Recently rejected host keys cached by `host:port` so `trust_host_key` can persist the exact
/// OpenSSH public key into `ssh_known_hosts` via `russh::keys::known_hosts::learn_known_hosts_path`.
static PENDING_HOST_KEYS: OnceLock<Mutex<HashMap<String, (String, PublicKey)>>> = OnceLock::new();

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HostKeyDecision {
    Accepted,
    Mismatch { expected: String, actual: String },
}

fn known_hosts_file(storage_dir: &Path) -> PathBuf {
    storage_dir.join(KNOWN_HOSTS_FILENAME)
}

fn pending_host_keys() -> &'static Mutex<HashMap<String, (String, PublicKey)>> {
    PENDING_HOST_KEYS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn fingerprint_sha256(pubkey: &PublicKey) -> String {
    pubkey.fingerprint(HashAlg::Sha256).to_string()
}

fn learn_private_known_host(path: &Path, host: &str, port: u16, pubkey: &PublicKey) -> Result<()> {
    if let Some(parent) = path.parent() {
        ensure_private_dir(parent)?;
    }
    #[cfg(unix)]
    if !path.exists() {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
    }
    learn_known_hosts_path(host, port, pubkey, path)
        .context("Failed to record SSH host key in ssh_known_hosts")?;
    Ok(())
}

/// Remove the 1-based non-comment line indices reported by `russh::keys::known_hosts::known_host_keys_path`.
fn remove_matching_lines(path: &Path, lines_to_remove: &HashSet<usize>) -> Result<bool> {
    if lines_to_remove.is_empty() {
        return Ok(false);
    }
    let contents = match std::fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(err.into()),
    };
    let mut kept = String::with_capacity(contents.len());
    let mut non_comment_line = 0usize;
    let mut removed = false;
    for raw_line in contents.lines() {
        if raw_line.starts_with('#') {
            kept.push_str(raw_line);
            kept.push('\n');
            continue;
        }
        non_comment_line += 1;
        if lines_to_remove.contains(&non_comment_line) {
            removed = true;
            continue;
        }
        kept.push_str(raw_line);
        kept.push('\n');
    }
    if removed {
        write_private_file_atomic(path, kept.as_bytes())?;
    }
    Ok(removed)
}

pub(crate) fn verify_and_pin_host_key_in_dir(
    storage_dir: &Path,
    host: &str,
    port: u16,
    pubkey: &PublicKey,
    check_system_known_hosts: bool,
) -> Result<HostKeyDecision> {
    let actual = fingerprint_sha256(pubkey);
    let _guard = KNOWN_HOSTS_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let path = known_hosts_file(storage_dir);

    let recorded =
        known_host_keys_path(host, port, &path).context("Failed to read ssh_known_hosts")?;
    if !recorded.is_empty() {
        if recorded.iter().any(|(_, key)| key == pubkey) {
            return Ok(HostKeyDecision::Accepted);
        }
        let expected = fingerprint_sha256(&recorded[0].1);
        record_pending_host_key(host, port, &actual, pubkey);
        return Ok(HostKeyDecision::Mismatch { expected, actual });
    }

    if check_system_known_hosts
        && let Ok(system_keys) = known_host_keys(host, port)
        && !system_keys.is_empty()
    {
        if system_keys.iter().any(|(_, key)| key == pubkey) {
            learn_private_known_host(&path, host, port, pubkey)?;
            return Ok(HostKeyDecision::Accepted);
        }
        let expected = fingerprint_sha256(&system_keys[0].1);
        record_pending_host_key(host, port, &actual, pubkey);
        return Ok(HostKeyDecision::Mismatch { expected, actual });
    }

    learn_private_known_host(&path, host, port, pubkey)?;
    Ok(HostKeyDecision::Accepted)
}

fn record_pending_host_key(host: &str, port: u16, fingerprint: &str, pubkey: &PublicKey) {
    let mut pending = pending_host_keys()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    pending.insert(
        host_key_id(host, port),
        (fingerprint.to_owned(), pubkey.clone()),
    );
}

fn take_pending_host_key(host: &str, port: u16, fingerprint: &str) -> Option<PublicKey> {
    let mut pending = pending_host_keys()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let key_id = host_key_id(host, port);
    let matches = pending
        .get(&key_id)
        .is_some_and(|(recorded_fp, _)| recorded_fp == fingerprint);
    if matches {
        pending.remove(&key_id).map(|(_, key)| key)
    } else {
        None
    }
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
    let path = known_hosts_file(storage_dir);
    let recorded =
        known_host_keys_path(&ep.host, ep.port, &path).context("Failed to read ssh_known_hosts")?;

    if let Some(expected) = expected_fingerprint {
        let expected = expected.trim();
        if !recorded.is_empty()
            && !recorded
                .iter()
                .any(|(_, key)| fingerprint_sha256(key) == expected)
        {
            anyhow::bail!("Pinned SSH host key changed before trust update");
        }
    }

    let lines: HashSet<usize> = recorded.iter().map(|(line, _)| *line).collect();
    remove_matching_lines(&path, &lines)?;

    if let Some(pubkey) = take_pending_host_key(&ep.host, ep.port, trimmed_new) {
        learn_private_known_host(&path, &ep.host, ep.port, &pubkey)?;
    }
    Ok(ep)
}

fn forget_host_key_in_dir(storage_dir: &Path, endpoint: &str) -> Result<SshEndpoint> {
    let ep = parse_ssh_endpoint(endpoint)?;
    let _guard = KNOWN_HOSTS_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let path = known_hosts_file(storage_dir);
    let recorded =
        known_host_keys_path(&ep.host, ep.port, &path).context("Failed to read ssh_known_hosts")?;
    let lines: HashSet<usize> = recorded.iter().map(|(line, _)| *line).collect();
    remove_matching_lines(&path, &lines)?;
    let mut pending = pending_host_keys()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    pending.remove(&host_key_id(&ep.host, ep.port));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hashed_known_hosts_entry_is_matched() {
        let temp = TempDirGuard::new("kompress-ssh-hashed-known-hosts");
        let recorded = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAILIG2T/B0l0gaqj3puu510tu9N1OkQ4znY3LYuEm5zCF";
        // `example.com` as OpenSSH writes it with `HashKnownHosts yes`.
        std::fs::write(
            known_hosts_file(temp.path()),
            format!("|1|O33ESRMWPVkMYIwJ1Uw+n877jTo=|nuuC5vEqXlEZ/8BXQR7m619W6Ak= {recorded}\n"),
        )
        .unwrap();
        let verify = |key: &str| {
            let key = PublicKey::from_openssh(key).unwrap();
            verify_and_pin_host_key_in_dir(temp.path(), "example.com", 22, &key, false).unwrap()
        };
        assert_eq!(verify(recorded), HostKeyDecision::Accepted);
        // An unread entry would count as a host without a key and pin this one.
        assert!(matches!(
            verify(
                "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIA6rWI3G2sz07DnfFlrouTcysQlj2P+jpNSOEWD9OJ3X"
            ),
            HostKeyDecision::Mismatch { .. }
        ));
    }

    #[test]
    fn host_key_tofu_pin_mismatch_trust_and_forget() {
        let temp = tempfile::tempdir().unwrap();
        let first_key = PublicKey::from_openssh(
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJdD7y3aLq454yWBdwLWbieU1ebz9/cu7/QEXn9OIeZJ",
        )
        .unwrap();
        let second_key = PublicKey::from_openssh(
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIA6rWI3G2sz07DnfFlrouTcysQlj2P+jpNSOEWD9OJ3X",
        )
        .unwrap();
        let fp1 = fingerprint_sha256(&first_key);
        let fp2 = fingerprint_sha256(&second_key);
        assert_ne!(fp1, fp2);

        // First connection performs TOFU pin using OpenSSH known_hosts format.
        let decision =
            verify_and_pin_host_key_in_dir(temp.path(), "erp.example", 2222, &first_key, false)
                .unwrap();
        assert_eq!(decision, HostKeyDecision::Accepted);

        // Matching key is accepted.
        let decision =
            verify_and_pin_host_key_in_dir(temp.path(), "erp.example", 2222, &first_key, false)
                .unwrap();
        assert_eq!(decision, HostKeyDecision::Accepted);

        // Different key triggers mismatch and caches the candidate PublicKey.
        let decision =
            verify_and_pin_host_key_in_dir(temp.path(), "erp.example", 2222, &second_key, false)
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

        // Trust update accepts matching expected fingerprint and pins the new OpenSSH key.
        trust_host_key_in_dir(
            temp.path(),
            "ssh://alice@erp.example:2222",
            Some(&fp1),
            &fp2,
        )
        .unwrap();

        let decision =
            verify_and_pin_host_key_in_dir(temp.path(), "erp.example", 2222, &second_key, false)
                .unwrap();
        assert_eq!(decision, HostKeyDecision::Accepted);

        // Forgetting removes the pin so TOFU accepts the first key again.
        forget_host_key_in_dir(temp.path(), "ssh://alice@erp.example:2222").unwrap();
        let decision =
            verify_and_pin_host_key_in_dir(temp.path(), "erp.example", 2222, &first_key, false)
                .unwrap();
        assert_eq!(decision, HostKeyDecision::Accepted);
    }

    #[cfg(unix)]
    #[test]
    fn forgetting_a_host_key_replaces_a_link_and_leaves_the_file_behind_it() {
        let temp = tempfile::tempdir().unwrap();
        let key = PublicKey::from_openssh(
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJdD7y3aLq454yWBdwLWbieU1ebz9/cu7/QEXn9OIeZJ",
        )
        .unwrap();
        verify_and_pin_host_key_in_dir(temp.path(), "erp.example", 2222, &key, false).unwrap();
        let path = known_hosts_file(temp.path());
        let target = temp.path().join("elsewhere");
        std::fs::rename(&path, &target).unwrap();
        std::os::unix::fs::symlink(&target, &path).unwrap();
        let before = std::fs::read(&target).unwrap();

        forget_host_key_in_dir(temp.path(), "ssh://alice@erp.example:2222").unwrap();
        assert!(path.is_file() && !path.is_symlink());
        assert_eq!(std::fs::read(&target).unwrap(), before);
        assert!(known_host_keys_path("erp.example", 2222, &path).unwrap().is_empty());
    }
}
