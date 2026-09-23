use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use common::proto::komp_ac::connection_management::SessionCredentials;
use super::runtime::SessionView;

#[derive(Clone, Serialize, Deserialize)]
pub struct RememberedSession {
    pub credentials: SessionCredentials,
    pub view: SessionView,
}

fn entry(connection: Uuid, server: Uuid) -> Result<keyring::Entry> {
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos", target_os = "freebsd", target_os = "openbsd")))]
    anyhow::bail!("Persistent sign-in is unavailable on this platform");
    keyring::Entry::new("komp-ac.connection-management", &format!("{connection}:{server}"))
        .map_err(|_| anyhow!("Secure credential storage is unavailable; use sign-in for this session only"))
}

pub fn save(connection: Uuid, server: Uuid, session: &RememberedSession) -> Result<()> {
    entry(connection, server)?.set_password(&serde_json::to_string(session)?)
        .map_err(|_| anyhow!("Could not save credentials in the operating system credential store"))
}
pub fn load(connection: Uuid, server: Uuid) -> Result<Option<RememberedSession>> {
    match entry(connection, server)?.get_password() {
        Ok(value) => serde_json::from_str(&value).map(Some).map_err(|_| anyhow!("Saved session is invalid; sign in again")),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(anyhow!("Secure credential storage is locked or unavailable")),
    }
}
pub fn remove(connection: Uuid, server: Uuid) -> Result<()> {
    match entry(connection, server)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err(anyhow!("Could not remove the saved credential")),
    }
}
