use super::{credentials::vault_entry, runtime::now};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    token: String,
    expires: i64,
    server: Uuid,
}
fn entry(connection: Uuid, server: Uuid, identifier: &str) -> Result<keyring::Entry> {
    let account = Uuid::new_v5(&server, identifier.as_bytes());
    vault_entry(
        "komp-ac.trusted-device",
        &format!("{connection}:{server}:{account}"),
    )
}
pub async fn load(connection: Uuid, server: Uuid, identifier: String) -> Result<String> {
    tokio::task::spawn_blocking(move || {
        let entry = entry(connection, server, &identifier)?;
        let bytes = match entry.get_secret() {
            Ok(bytes) => bytes,
            Err(keyring::Error::NoEntry) => return Ok(String::new()),
            Err(_) => anyhow::bail!(
                "Secure storage is unavailable; unlock it or turn off Remember this device"
            ),
        };
        ensure!(bytes.len() < 1024, "Invalid remembered-device credential");
        let record: Record =
            serde_json::from_slice(&bytes).context("Invalid remembered-device credential")?;
        ensure!(
            record.server == server
                && record.token.len() == 64
                && record.token.bytes().all(|b| b.is_ascii_hexdigit()),
            "Invalid remembered-device credential"
        );
        if record.expires <= now() {
            let _ = entry.delete_credential();
            return Ok(String::new());
        }
        Ok(record.token)
    })
    .await?
}
pub async fn save(
    connection: Uuid,
    server: Uuid,
    identifier: String,
    token: String,
    expires: i64,
) -> Result<()> {
    tokio::task::spawn_blocking(move || {
        ensure!(
            token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()) && expires > now(),
            "Invalid remembered-device credential"
        );
        let bytes = serde_json::to_vec(&Record {
            token,
            expires,
            server,
        })?;
        let entry = entry(connection, server, &identifier)?;
        entry
            .set_secret(&bytes)
            .context("Could not remember this device in secure storage")?;
        ensure!(
            entry.get_secret()? == bytes,
            "Secure storage did not preserve device verification"
        );
        Ok(())
    })
    .await?
}
