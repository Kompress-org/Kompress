use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Environment { Production, Test, #[default] Unspecified }

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Startup { #[default] DefaultConnection, Ask }

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState { Unverified, Disconnected, Connecting, SignInRequired, Connected, Unreachable, SessionRevoked, IdentityChanged, Incompatible }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    pub id: Uuid,
    pub name: String,
    pub endpoint: String,
    pub environment: Environment,
    pub server_id: Option<Uuid>,
    pub last_connected_at: Option<i64>,
    pub remembered_username: Option<String>,
    pub managed: bool,
}

impl Connection {
    pub fn new(name: String, endpoint: &str, environment: Environment) -> Result<Self> {
        let result = Self { id: Uuid::new_v4(), name, endpoint: normalize_endpoint(endpoint)?, environment,
            server_id: None, last_connected_at: None, remembered_username: None, managed: false };
        result.validate()?;
        Ok(result)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(!self.id.is_nil(), "Invalid connection identity");
        ensure!(!self.name.trim().is_empty() && self.name.len() <= 120 && !self.name.chars().any(char::is_control), "Connection name must contain 1–120 characters");
        normalize_endpoint(&self.endpoint)?;
        ensure!(self.server_id.is_none_or(|id| !id.is_nil()), "Invalid server identity");
        Ok(())
    }
    pub fn verify_identity(&self, actual: Uuid) -> Result<()> {
        ensure!(!actual.is_nil(), "Invalid server identity");
        ensure!(self.server_id.is_none_or(|expected| expected == actual), "Server identity changed; saved credentials were not sent");
        Ok(())
    }
}

pub fn normalize_endpoint(value: &str) -> Result<String> {
    let mut url = url::Url::parse(value.trim()).map_err(|_| anyhow::anyhow!("Enter an HTTP or HTTPS server address"))?;
    ensure!(matches!(url.scheme(), "http" | "https") && url.host_str().is_some(), "Enter an HTTP or HTTPS server address");
    ensure!(url.username().is_empty() && url.password().is_none() && url.query().is_none() && url.fragment().is_none()
        && url.path() == "/" && url.port() != Some(0), "Server address must be an origin without credentials, paths, or query parameters");
    url.set_path("");
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registry {
    pub version: u32,
    pub default_connection: Option<Uuid>,
    pub startup: Startup,
    pub connections: Vec<Connection>,
}
impl Default for Registry {
    fn default() -> Self { Self { version: 1, default_connection: None, startup: Startup::DefaultConnection, connections: Vec::new() } }
}
impl Registry {
    pub fn validate(&self) -> Result<()> {
        ensure!(self.version == 1, "Unsupported connection settings version");
        ensure!(self.connections.len() <= 200, "At most 200 saved connections are supported");
        let mut ids = std::collections::HashSet::new();
        for connection in &self.connections {
            connection.validate()?;
            ensure!(ids.insert(connection.id), "Duplicate connection identity");
        }
        ensure!(self.default_connection.is_none_or(|id| ids.contains(&id)), "Default connection does not exist");
        Ok(())
    }
    pub fn get(&self, id: Uuid) -> Result<&Connection> {
        self.connections.iter().find(|connection| connection.id == id).ok_or_else(|| anyhow::anyhow!("Connection not found"))
    }
    pub fn remove(&mut self, id: Uuid) -> Result<()> {
        ensure!(!self.get(id)?.managed, "This connection is managed by your administrator");
        self.connections.retain(|connection| connection.id != id);
        if self.default_connection == Some(id) { self.default_connection = None; }
        Ok(())
    }
    pub fn select_startup(&self) -> Result<Option<&Connection>> {
        if self.startup == Startup::Ask { return Ok(None); }
        match self.default_connection { Some(id) => self.get(id).map(Some), None => Ok(None) }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionExport {
    pub version: u32,
    pub connections: Vec<PortableConnection>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortableConnection {
    pub name: String,
    pub endpoint: String,
    pub environment: Environment,
    pub server_id: Option<Uuid>,
}
impl ConnectionExport {
    pub fn from_registry(registry: &Registry) -> Self {
        Self { version: 1, connections: registry.connections.iter().map(|c| PortableConnection {
            name: c.name.clone(), endpoint: c.endpoint.clone(), environment: c.environment, server_id: c.server_id,
        }).collect() }
    }
    pub fn import(self, registry: &mut Registry) -> Result<()> {
        ensure!(self.version == 1, "Unsupported connection export version");
        let mut next = registry.clone();
        for item in self.connections {
            let mut connection = Connection::new(item.name, &item.endpoint, item.environment)?;
            connection.server_id = item.server_id;
            if next.connections.iter().any(|c| c.endpoint == connection.endpoint) { bail!("An imported server address is already saved"); }
            next.connections.push(connection);
        }
        next.validate()?;
        *registry = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn connection_origins_reject_secrets_and_normalize_ipv6() {
        assert_eq!(normalize_endpoint(" HTTP://[::1]:50051/ ").unwrap(), "http://[::1]:50051");
        for value in ["file:///etc/passwd", "https://user:password@office", "https://office/?token=secret", "https://office/path", "http://office:0"] {
            assert!(normalize_endpoint(value).is_err());
        }
    }
    #[test]
    fn changing_address_does_not_change_the_trusted_identity() {
        let mut connection = Connection::new("Office".into(), "https://office", Environment::Production).unwrap();
        let server = Uuid::new_v4();
        connection.server_id = Some(server);
        connection.endpoint = "https://new-office".into();
        assert!(connection.verify_identity(server).is_ok());
        assert!(connection.verify_identity(Uuid::new_v4()).is_err());
    }
    #[test]
    fn imports_are_atomic_and_exports_contain_no_credentials() {
        let mut registry = Registry::default();
        let mut connection = Connection::new("Office".into(), "https://office", Environment::Production).unwrap();
        connection.remembered_username = Some("private-user".into());
        registry.connections.push(connection);
        let text = serde_json::to_string(&ConnectionExport::from_registry(&registry)).unwrap();
        assert!(!text.contains("private-user"));
        let export = serde_json::from_str::<ConnectionExport>(&text).unwrap();
        assert!(export.import(&mut registry).is_err());
        assert_eq!(registry.connections.len(), 1);
    }
}
