use super::{Store, runtime::SessionView};
use anyhow::{Result, anyhow, ensure};
use common::proto::kompress::connection_management::SessionCredentials;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use uuid::Uuid;

// Credential APIs are synchronous; callers run them on blocking workers. Keep
// operations ordered within this process, including on Windows.
static VAULT: Mutex<()> = Mutex::new(());
const MAX_RECORD_BYTES: usize = 2400;

#[derive(Clone)]
pub struct RememberedSession {
    pub credentials: SessionCredentials,
    pub view: SessionView,
}

// Access tokens are process-local. Binary secret APIs avoid Windows' password
// UTF-16 expansion; enforce a limit below its 2560-byte credential blob limit.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VaultRecord {
    version: u8,
    generation: Uuid,
    server: Uuid,
    session: Uuid,
    refresh: String,
    // RFC 3339 timestamps.
    expires: String,
    idle: Option<u32>,
    idle_expires: Option<String>,
    view: SessionView,
}
impl VaultRecord {
    fn encode(generation: Uuid, server: Uuid, saved: &RememberedSession) -> Result<Vec<u8>> {
        ensure!(
            saved.credentials.persistent,
            "Session-only credentials cannot be saved"
        );
        let record = Self {
            version: 3,
            generation,
            server,
            session: Uuid::parse_str(&saved.credentials.session_id)
                .map_err(|_| anyhow!("Invalid session identity"))?,
            refresh: saved.credentials.refresh_token.clone(),
            expires: saved.credentials.session_expires_at.clone(),
            idle: saved.credentials.idle_timeout_seconds,
            idle_expires: saved.credentials.idle_expires_at.clone(),
            view: saved.view.clone(),
        };
        ensure!(
            saved.credentials.server_id == server.to_string(),
            "Saved session belongs to another server"
        );
        record.validate(server, generation)?;
        let bytes = serde_json::to_vec(&record)?;
        ensure!(
            bytes.len() <= MAX_RECORD_BYTES,
            "Session metadata exceeds the secure storage limit"
        );
        Ok(bytes)
    }
    fn decode(bytes: &[u8], server: Uuid, generation: Uuid) -> Result<RememberedSession> {
        ensure!(
            bytes.len() <= MAX_RECORD_BYTES,
            "Saved session is too large; sign in again"
        );
        let record: Self = serde_json::from_slice(bytes)
            .map_err(|_| anyhow!("Saved session format is invalid; sign in again"))?;
        record.validate(server, generation)?;
        Ok(RememberedSession {
            credentials: SessionCredentials {
                session_id: record.session.to_string(),
                server_id: server.to_string(),
                refresh_token: record.refresh,
                session_expires_at: record.expires,
                access_token: String::new(),
                access_expires_at: String::new(),
                idle_timeout_seconds: record.idle,
                idle_expires_at: record.idle_expires,
                persistent: true,
                requires_security_setup: record.view.requires_security_setup,
            },
            view: record.view,
        })
    }
    fn validate(&self, server: Uuid, generation: Uuid) -> Result<()> {
        ensure!(
            self.version == 3,
            "Saved session format is unsupported; sign in again"
        );
        ensure!(
            !self.generation.is_nil() && self.generation == generation,
            "Saved session was invalidated; sign in again"
        );
        ensure!(
            !server.is_nil() && self.server == server && self.view.server_id == server.to_string(),
            "Saved session belongs to another server"
        );
        ensure!(
            !self.session.is_nil() && self.view.session_id == self.session.to_string(),
            "Saved session identity is invalid"
        );
        ensure!(
            Uuid::parse_str(&self.view.user_id).is_ok_and(|id| !id.is_nil()),
            "Saved account identity is invalid"
        );
        ensure!(
            self.refresh.len() == 64 && self.refresh.bytes().all(|b| b.is_ascii_hexdigit()),
            "Saved session credential is invalid"
        );
        ensure!(
            match (self.idle, &self.idle_expires) {
                (None, None) => true,
                (Some(seconds), Some(deadline)) => {
                    seconds > 0 && deadline.parse::<jiff::Timestamp>().is_ok()
                }
                _ => false,
            },
            "Saved session idle policy is invalid; sign in again"
        );
        ensure!(
            self.expires.parse::<jiff::Timestamp>().is_ok(),
            "Saved session expiry is invalid; sign in again"
        );
        Ok(())
    }
}

fn entry(connection: Uuid, server: Uuid, account: Uuid) -> Result<keyring::Entry> {
    vault_entry(
        "kompress.connection-management",
        &format!("{connection}:{server}:{account}"),
    )
}
fn storage_error(message: &str) -> anyhow::Error {
    let help = if cfg!(any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "openbsd"
    )) {
        "Enable a Secret Service keyring service, such as GNOME Keyring. Open Seahorse (Passwords and Keys) or a similar keyring manager, create a password keyring if needed, set it as default, and unlock it."
    } else if cfg!(target_os = "macos") {
        "Open Keychain Access, unlock your login keychain, and allow the client access when prompted."
    } else if cfg!(target_os = "windows") {
        "Check that Windows Credential Manager is available for your Windows user account. If access is restricted by your organization, contact your administrator."
    } else {
        "Secure credential storage is not supported on this operating system."
    };
    anyhow!(
        "{message}. Keep signed in is set to yes, but secure credential storage is unavailable or cannot be accessed on this system. {help}"
    )
}
pub(super) fn vault_entry(service: &str, account: &str) -> Result<keyring::Entry> {
    #[cfg(target_os = "windows")]
    let builder = keyring::windows::default_credential_builder();
    #[cfg(target_os = "macos")]
    let builder = keyring::macos::default_credential_builder();
    #[cfg(any(target_os = "linux", target_os = "freebsd", target_os = "openbsd"))]
    let builder = keyring::secret_service::default_credential_builder();
    #[cfg(any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos",
        target_os = "freebsd",
        target_os = "openbsd"
    ))]
    {
        let credential = builder
            .build(None, service, account)
            .map_err(|_| storage_error("Secure credential storage is unavailable"))?;
        Ok(keyring::Entry::new_with_credential(credential))
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos",
        target_os = "freebsd",
        target_os = "openbsd"
    )))]
    {
        let _ = (service, account);
        Err(storage_error(
            "Persistent sign-in is unavailable on this platform",
        ))
    }
}

pub fn save(
    store: &Store,
    connection: Uuid,
    server: Uuid,
    account: Uuid,
    generation: Uuid,
    session: &RememberedSession,
) -> Result<()> {
    ensure!(
        Uuid::parse_str(&session.view.user_id).is_ok_and(|id| id == account),
        "Saved session belongs to another account"
    );
    let _serialized = VAULT
        .lock()
        .map_err(|_| anyhow!("Secure storage is unavailable; restart the client"))?;
    ensure!(
        store.saved_session_generation(connection, server, account)? == Some(generation),
        "Session changed while saving credentials"
    );
    let bytes = VaultRecord::encode(generation, server, session)?;
    let entry = entry(connection, server, account)?;
    entry.set_secret(&bytes).map_err(|_| {
        storage_error("Could not save your sign-in in the operating system credential store")
    })?;
    let stored = entry.get_secret().map_err(|_| {
        storage_error(
            "Could not verify your saved sign-in in the operating system credential store",
        )
    })?;
    if bytes != stored {
        return Err(storage_error(
            "The operating system credential store did not preserve your sign-in",
        ));
    }
    store.commit_saved_session(connection, server, account, generation)?;
    Ok(())
}
pub fn load(
    store: &Store,
    connection: Uuid,
    server: Uuid,
    account: Uuid,
) -> Result<Option<RememberedSession>> {
    let _serialized = VAULT
        .lock()
        .map_err(|_| anyhow!("Secure storage is unavailable; restart the client"))?;
    let Some(generation) = store.restorable_session_generation(connection, server, account)? else {
        return Ok(None);
    };
    match entry(connection, server, account)?.get_secret() {
        Ok(bytes) => {
            let saved = VaultRecord::decode(&bytes, server, generation)?;
            ensure!(
                Uuid::parse_str(&saved.view.user_id).is_ok_and(|id| id == account),
                "Saved session belongs to another account"
            );
            ensure!(
                store.restorable_session_generation(connection, server, account)? == Some(generation),
                "Saved session changed during restoration"
            );
            Ok(Some(saved))
        }
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(storage_error(
            "Could not read your saved sign-in; secure credential storage is locked, ambiguous, or unavailable",
        )),
    }
}
pub fn forget(store: &Store, connection: Uuid, server: Uuid, account: Uuid) -> Result<()> {
    store.invalidate_saved_session(connection, server, account)?;
    remove(connection, server, account)
}
// Callers must hold the connection exclusively, so no account is signed in elsewhere.
pub fn forget_all(store: &Store, connection: Uuid, server: Uuid) -> Result<()> {
    for account in store.saved_accounts(connection, server)? {
        forget(store, connection, server, account)?;
    }
    Ok(())
}
fn remove(connection: Uuid, server: Uuid, account: Uuid) -> Result<()> {
    let _serialized = VAULT
        .lock()
        .map_err(|_| anyhow!("Secure storage is unavailable; restart the client"))?;
    match entry(connection, server, account)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err(anyhow!(
            "Could not remove the saved credential from the operating system store"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::super::runtime::now;
    use super::*;
    fn later(seconds: i64) -> String {
        (now() + jiff::SignedDuration::from_secs(seconds)).to_string()
    }
    fn fixture() -> (Uuid, Uuid, RememberedSession) {
        let (server, session, generation) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        (
            server,
            generation,
            RememberedSession {
                credentials: SessionCredentials {
                    server_id: server.to_string(),
                    session_id: session.to_string(),
                    persistent: true,
                    access_token: "must-not-be-persisted".into(),
                    refresh_token: "a".repeat(64),
                    session_expires_at: later(3600),
                    access_expires_at: later(60),
                    idle_timeout_seconds: Some(1800),
                    idle_expires_at: Some(later(1800)),
                    ..Default::default()
                },
                view: SessionView {
                    user_id: Uuid::new_v4().to_string(),
                    username: "Accountant".into(),
                    role: "user".into(),
                    timezone: "Europe/Bratislava".into(),
                    phone_country: "SK".into(),
                    server_id: server.to_string(),
                    session_id: session.to_string(),
                    requires_security_setup: false,
                },
            },
        )
    }
    #[test]
    fn saved_payload_is_bounded_and_contains_no_access_token() {
        let (server, generation, mut saved) = fixture();
        let bytes = VaultRecord::encode(generation, server, &saved).unwrap();
        assert!(bytes.len() < 2560);
        assert!(!String::from_utf8_lossy(&bytes).contains("must-not-be-persisted"));
        let restored = VaultRecord::decode(&bytes, server, generation).unwrap();
        assert!(restored.credentials.access_token.is_empty());
        assert_eq!(
            restored.credentials.refresh_token,
            saved.credentials.refresh_token
        );
        saved.view.username = "€".repeat(2400);
        assert!(VaultRecord::encode(generation, server, &saved).is_err());
    }
    #[test]
    fn session_only_credentials_cannot_be_saved() {
        let (server, generation, mut saved) = fixture();
        saved.credentials.persistent = false;
        assert!(VaultRecord::encode(generation, server, &saved).is_err());
    }
    #[test]
    fn stale_wrong_server_and_corrupt_credentials_cannot_restore() {
        let (server, generation, mut saved) = fixture();
        let bytes = VaultRecord::encode(generation, server, &saved).unwrap();
        assert!(VaultRecord::decode(&bytes, server, Uuid::new_v4()).is_err());
        assert!(VaultRecord::decode(&bytes, Uuid::new_v4(), generation).is_err());
        assert!(VaultRecord::decode(b"invalid", server, generation).is_err());
        saved.credentials.refresh_token = "invalid".into();
        assert!(VaultRecord::encode(generation, server, &saved).is_err());
    }
    #[test]
    fn failed_vault_deletion_cannot_restore_the_previous_record() {
        let (server, _, saved) = fixture();
        let connection = Uuid::new_v4();
        let account = Uuid::parse_str(&saved.view.user_id).unwrap();
        let path = std::env::temp_dir().join(format!("kompress-vault-generation-{}", Uuid::new_v4()));
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(path.clone());
        let store = Store::new(path);
        let old = store
            .invalidate_saved_session(connection, server, account)
            .unwrap();
        let retained_vault_record = VaultRecord::encode(old, server, &saved).unwrap();
        store
            .invalidate_saved_session(connection, server, account)
            .unwrap();
        // Deliberately retain the secret, as a locked OS vault would do.
        let current = store
            .saved_session_generation(connection, server, account)
            .unwrap()
            .unwrap();
        assert!(VaultRecord::decode(&retained_vault_record, server, current).is_err());
    }

    #[test]
    #[ignore = "Run explicitly with an unlocked native OS credential store on each release platform"]
    fn native_vault_round_trip_uses_fresh_entries_and_cleans_up() {
        let (server, _, saved) = fixture();
        let connection = Uuid::new_v4();
        let account = Uuid::parse_str(&saved.view.user_id).unwrap();
        let root = std::env::temp_dir().join(format!("kompress-native-vault-{}", Uuid::new_v4()));
        let store = Store::new(&root);
        struct Cleanup {
            store: Store,
            connection: Uuid,
            server: Uuid,
            account: Uuid,
        }
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = forget(&self.store, self.connection, self.server, self.account);
                let _ = std::fs::remove_dir_all(self.store.root());
            }
        }
        let _cleanup = Cleanup {
            store: store.clone(),
            connection,
            server,
            account,
        };
        let _lease = store.lease(connection).unwrap();
        let generation = store
            .invalidate_saved_session(connection, server, account)
            .unwrap();
        save(&store, connection, server, account, generation, &saved).unwrap();
        let restored = load(&store, connection, server, account)
            .unwrap()
            .unwrap();
        assert_eq!(
            restored.credentials.refresh_token,
            saved.credentials.refresh_token
        );
        assert!(restored.credentials.access_token.is_empty());
        forget(&store, connection, server, account).unwrap();
        assert!(load(&store, connection, server, account).unwrap().is_none());
    }

    #[test]
    fn restoring_cannot_restart_the_idle_timeout() {
        let (server, generation, mut saved) = fixture();
        let bytes = VaultRecord::encode(generation, server, &saved).unwrap();
        let restored = VaultRecord::decode(&bytes, server, generation).unwrap();
        assert_eq!(
            restored.credentials.idle_expires_at,
            saved.credentials.idle_expires_at
        );
        saved.credentials.idle_expires_at = Some(later(-1));
        let bytes = VaultRecord::encode(generation, server, &saved).unwrap();
        let restored = VaultRecord::decode(&bytes, server, generation).unwrap();
        assert_eq!(
            restored.credentials.idle_expires_at,
            saved.credentials.idle_expires_at
        );
    }
}
