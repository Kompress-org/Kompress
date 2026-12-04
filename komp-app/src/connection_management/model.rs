use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Startup {
    #[default]
    DefaultConnection,
    Ask,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    Unverified,
    Disconnected,
    Connecting,
    SignInRequired,
    Connected,
    Unreachable,
    SessionRevoked,
    IdentityChanged,
    Incompatible,
}

#[derive(Debug)]
pub struct ServerIdentityChanged {
    pub expected: Uuid,
    pub actual: Uuid,
    pub endpoint: String,
}
impl std::fmt::Display for ServerIdentityChanged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Server identity changed; saved credentials were not sent"
        )
    }
}
impl std::error::Error for ServerIdentityChanged {}

/// Jiff's standard timestamp text for an optional instant.
mod timestamp_text {
    use jiff::Timestamp;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(
        value: &Option<Timestamp>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(value) => serializer.collect_str(value),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Timestamp>, D::Error> {
        Option::<String>::deserialize(deserializer)?
            .map(|text| text.parse().map_err(serde::de::Error::custom))
            .transpose()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    pub id: Uuid,
    pub name: String,
    pub endpoint: String,
    pub server_id: Option<Uuid>,
    #[serde(with = "timestamp_text")]
    pub last_connected_at: Option<jiff::Timestamp>,
    pub remembered_username: Option<String>,
    pub managed: bool,
}

impl Connection {
    pub fn new(name: String, endpoint: &str) -> Result<Self> {
        let result = Self {
            id: Uuid::new_v4(),
            name,
            endpoint: normalize_endpoint(endpoint)?,
            server_id: None,
            last_connected_at: None,
            remembered_username: None,
            managed: false,
        };
        result.validate()?;
        Ok(result)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(!self.id.is_nil(), "Invalid connection identity");
        ensure!(
            !self.name.trim().is_empty()
                && self.name.len() <= 120
                && !self.name.chars().any(char::is_control),
            "Connection name must contain 1–120 characters"
        );
        normalize_endpoint(&self.endpoint)?;
        ensure!(
            self.server_id.is_none_or(|id| !id.is_nil()),
            "Invalid server identity"
        );
        Ok(())
    }
    pub fn verify_identity(&self, actual: Uuid) -> Result<()> {
        ensure!(!actual.is_nil(), "Invalid server identity");
        if let Some(expected) = self.server_id.filter(|expected| *expected != actual) {
            return Err(ServerIdentityChanged {
                expected,
                actual,
                endpoint: self.endpoint.clone(),
            }
            .into());
        }
        Ok(())
    }
}

pub fn normalize_endpoint(value: &str) -> Result<String> {
    if crate::ssh_tunnel::is_ssh_endpoint(value) {
        return crate::ssh_tunnel::normalize_ssh_endpoint(value);
    }
    let mut url = url::Url::parse(value.trim())
        .map_err(|_| anyhow::anyhow!("Enter an HTTP or HTTPS server address"))?;
    ensure!(
        matches!(url.scheme(), "http" | "https") && url.host_str().is_some(),
        "Enter an HTTP or HTTPS server address"
    );
    ensure!(
        url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && url.path() == "/"
            && url.port() != Some(0),
        "Server address must be an origin without credentials, paths, or query parameters"
    );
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
    fn default() -> Self {
        Self {
            version: 1,
            default_connection: None,
            startup: Startup::DefaultConnection,
            connections: Vec::new(),
        }
    }
}
impl Registry {
    pub fn validate(&self) -> Result<()> {
        ensure!(self.version == 1, "Unsupported connection settings version");
        ensure!(
            self.connections.len() <= 200,
            "At most 200 saved connections are supported"
        );
        let mut ids = std::collections::HashSet::new();
        for connection in &self.connections {
            connection.validate()?;
            ensure!(ids.insert(connection.id), "Duplicate connection identity");
        }
        ensure!(
            self.default_connection.is_none_or(|id| ids.contains(&id)),
            "Default connection does not exist"
        );
        Ok(())
    }
    pub fn get(&self, id: Uuid) -> Result<&Connection> {
        self.connections
            .iter()
            .find(|connection| connection.id == id)
            .ok_or_else(|| anyhow::anyhow!("Connection not found"))
    }
    pub fn remove(&mut self, id: Uuid) -> Result<()> {
        ensure!(
            !self.get(id)?.managed,
            "This connection is managed by your administrator"
        );
        self.connections.retain(|connection| connection.id != id);
        if self.default_connection == Some(id) {
            self.default_connection = None;
        }
        Ok(())
    }
    pub fn select_startup(&self) -> Result<Option<&Connection>> {
        if self.startup == Startup::Ask {
            return Ok(None);
        }
        if let Some(id) = self.default_connection {
            return self.get(id).map(Some);
        }
        let recent = self
            .connections
            .iter()
            .filter(|c| c.last_connected_at.is_some())
            .max_by_key(|c| c.last_connected_at);
        Ok(recent.or_else(|| (self.connections.len() == 1).then(|| &self.connections[0])))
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
    pub server_id: Option<Uuid>,
}
impl ConnectionExport {
    pub fn from_registry(registry: &Registry) -> Self {
        Self {
            version: 1,
            connections: registry
                .connections
                .iter()
                .map(|c| PortableConnection {
                    name: c.name.clone(),
                    endpoint: c.endpoint.clone(),
                    server_id: c.server_id,
                })
                .collect(),
        }
    }
    pub fn import(self, registry: &mut Registry) -> Result<()> {
        ensure!(self.version == 1, "Unsupported connection export version");
        let mut next = registry.clone();
        for item in self.connections {
            let mut connection = Connection::new(item.name, &item.endpoint)?;
            connection.server_id = item.server_id;
            if next
                .connections
                .iter()
                .any(|c| c.endpoint == connection.endpoint)
            {
                bail!("An imported server address is already saved");
            }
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
    fn connection_documents_have_no_environment_field() {
        let connection = Connection::new("Office".into(), "https://office").unwrap();
        let mut saved = serde_json::to_value(&connection).unwrap();
        assert!(saved.get("environment").is_none());
        saved["environment"] = serde_json::json!("production");
        assert!(serde_json::from_value::<Connection>(saved).is_err());
        let mut registry = Registry::default();
        registry.connections.push(connection);
        let mut exported =
            serde_json::to_value(ConnectionExport::from_registry(&registry)).unwrap();
        assert!(exported["connections"][0].get("environment").is_none());
        exported["connections"][0]["environment"] = serde_json::json!("test");
        assert!(serde_json::from_value::<ConnectionExport>(exported).is_err());
    }
    #[test]
    fn startup_uses_default_then_recent_then_only_saved_server() {
        let mut registry = Registry::default();
        assert!(registry.select_startup().unwrap().is_none());
        let first = Connection::new("Office".into(), "https://office").unwrap();
        let first_id = first.id;
        registry.connections.push(first);
        assert_eq!(registry.select_startup().unwrap().unwrap().id, first_id);
        let mut second = Connection::new("Test".into(), "https://test").unwrap();
        let second_id = second.id;
        registry.connections.push(second.clone());
        assert!(registry.select_startup().unwrap().is_none());
        second.last_connected_at = Some(jiff::Timestamp::from_second(20).unwrap());
        registry.connections[0].last_connected_at = Some(jiff::Timestamp::from_second(10).unwrap());
        registry.connections[1] = second;
        assert_eq!(registry.select_startup().unwrap().unwrap().id, second_id);
        registry.default_connection = Some(first_id);
        assert_eq!(registry.select_startup().unwrap().unwrap().id, first_id);
        registry.startup = Startup::Ask;
        assert!(registry.select_startup().unwrap().is_none());
    }
    #[test]
    fn connection_origins_reject_secrets_and_normalize_ipv6() {
        assert_eq!(
            normalize_endpoint(" HTTP://[::1]:50051/ ").unwrap(),
            "http://[::1]:50051"
        );
        assert_eq!(
            normalize_endpoint(" SSH://alice@ERP.Example:22/127.0.0.1:50051 ").unwrap(),
            "ssh://alice@erp.example"
        );
        assert_eq!(
            normalize_endpoint("ssh://alice@[::1]:2222/[::1]:50052").unwrap(),
            "ssh://alice@[::1]:2222/[::1]:50052"
        );
        for value in [
            "file:///etc/passwd",
            "https://user:password@office",
            "https://office/?token=secret",
            "https://office/path",
            "http://office:0",
            "ssh://user:password@office",
            "ssh://office",
            "ssh://user@office:0",
            "ssh://user@office/bad/path",
        ] {
            assert!(normalize_endpoint(value).is_err());
        }
    }
    #[test]
    fn changing_address_does_not_change_the_trusted_identity() {
        let mut connection = Connection::new("Office".into(), "https://office").unwrap();
        let server = Uuid::new_v4();
        connection.server_id = Some(server);
        connection.endpoint = "https://new-office".into();
        assert!(connection.verify_identity(server).is_ok());
        assert!(connection.verify_identity(Uuid::new_v4()).is_err());
    }
    #[test]
    fn imports_are_atomic_and_exports_contain_no_credentials() {
        let mut registry = Registry::default();
        let mut connection = Connection::new("Office".into(), "https://office").unwrap();
        connection.remembered_username = Some("private-user".into());
        registry.connections.push(connection);
        let text = serde_json::to_string(&ConnectionExport::from_registry(&registry)).unwrap();
        assert!(!text.contains("private-user"));
        let export = serde_json::from_str::<ConnectionExport>(&text).unwrap();
        assert!(export.import(&mut registry).is_err());
        assert_eq!(registry.connections.len(), 1);
    }
}
