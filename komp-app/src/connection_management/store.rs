use std::{fs::{File, OpenOptions}, io::{Read, Write}, path::{Path, PathBuf}};
use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use uuid::Uuid;
use super::model::{Registry, Connection, ConnectionExport};

#[derive(Clone)]
pub struct Store { root: PathBuf }
pub struct ConnectionLease { _file: File }
impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Self { Self { root: root.into() } }
    pub fn root(&self) -> &Path { &self.root }
    fn initialize(&self) -> Result<()> {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)] { use std::os::unix::fs::DirBuilderExt; builder.mode(0o700); }
        builder.create(&self.root)?;
        Ok(())
    }
    fn open(&self, name: &str) -> Result<File> {
        self.initialize()?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; options.mode(0o600); }
        Ok(options.open(self.root.join(name))?)
    }
    pub fn lease(&self, id: Uuid) -> Result<ConnectionLease> {
        let file = self.open(&format!("{id}.lock"))?;
        file.try_lock_exclusive().context("This connection is already open in another client process")?;
        Ok(ConnectionLease { _file: file })
    }
    pub fn installation_id(&self) -> Result<Uuid> {
        let mut file = self.open("installation-id")?;
        file.lock_exclusive()?;
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        if text.is_empty() {
            let id = Uuid::new_v4();
            file.write_all(id.to_string().as_bytes())?;
            file.sync_all()?;
            Ok(id)
        } else { Ok(Uuid::parse_str(text.trim())?) }
    }
    fn read_local(&self) -> Result<Registry> {
        match std::fs::read(self.root.join("connections.json")) {
            Ok(bytes) => {
                ensure!(bytes.len() <= 1024 * 1024, "Connection settings are too large");
                let registry: Registry = serde_json::from_slice(&bytes).context("Invalid connection settings; the original file was preserved")?;
                registry.validate()?;
                Ok(registry)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Registry::default()),
            Err(error) => Err(error.into()),
        }
    }
    fn read_registry(&self) -> Result<Registry> {
        let mut registry = self.read_local()?;
        let previous = registry.connections.clone();
        registry.connections.retain(|c| !c.managed);
        if let Some(path) = std::env::var_os("KOMP_MANAGED_CONNECTIONS") {
            let bytes = std::fs::read(path).context("Could not read administrator-managed connections")?;
            ensure!(bytes.len() <= 1024 * 1024, "Managed connection settings are too large");
            let document: ConnectionExport = serde_json::from_slice(&bytes)?;
            ensure!(document.version == 1, "Unsupported managed connections version");
            for entry in document.connections {
                let mut connection = Connection::new(entry.name, &entry.endpoint, entry.environment)?;
                connection.server_id = Some(entry.server_id.context("Managed connections require a server identity")?);
                connection.id = Uuid::new_v5(&Uuid::NAMESPACE_URL, format!("komp-managed:{}:{}", connection.endpoint, connection.server_id.unwrap()).as_bytes());
                connection.managed = true;
                if let Some(old) = previous.iter().find(|c| c.id == connection.id) { connection.last_connected_at = old.last_connected_at; }
                registry.connections.push(connection);
            }
        }
        if registry.default_connection.is_some_and(|id| !registry.connections.iter().any(|c| c.id == id)) {
            registry.default_connection = None;
        }
        registry.validate()?;
        Ok(registry)
    }
    pub fn load(&self) -> Result<Registry> {
        let lock = self.open("settings.lock")?;
        lock.lock_shared()?;
        self.read_registry()
    }
    pub fn update<T>(&self, update: impl FnOnce(&mut Registry) -> Result<T>) -> Result<T> {
        let lock = self.open("settings.lock")?;
        lock.lock_exclusive()?;
        let mut registry = self.read_registry()?;
        let result = update(&mut registry)?;
        registry.validate()?;
        let name = format!("connections-{}.tmp", Uuid::new_v4());
        let path = self.root.join(&name);
        let result_write = (|| -> Result<()> {
            let mut file = self.open(&name)?;
            file.write_all(&serde_json::to_vec_pretty(&registry)?)?;
            file.sync_all()?;
            std::fs::rename(&path, self.root.join("connections.json"))?;
            Ok(())
        })();
        if result_write.is_err() { let _ = std::fs::remove_file(&path); }
        result_write?;
        Ok(result)
    }
    pub fn import(&self, text: &str) -> Result<()> {
        ensure!(text.len() <= 1024 * 1024, "Connection import is too large");
        let document: ConnectionExport = serde_json::from_str(text)?;
        self.update(|registry| document.import(registry))
    }
    pub fn export(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(&ConnectionExport::from_registry(&self.load()?))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::model::{Connection, Environment};
    struct Fixture(PathBuf);
    impl Drop for Fixture { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    fn fixture() -> (Fixture, Store) {
        let path = std::env::temp_dir().join(format!("komp-connection-store-{}", Uuid::new_v4()));
        (Fixture(path.clone()), Store::new(path))
    }
    #[test]
    fn invalid_updates_leave_original_settings_and_default_intact() {
        let (_fixture, store) = fixture();
        let connection = Connection::new("Local".into(), "http://localhost:50051", Environment::Unspecified).unwrap();
        let id = connection.id;
        store.update(|r| { r.default_connection = Some(id); r.connections.push(connection); Ok(()) }).unwrap();
        assert!(store.update(|r| { r.default_connection = Some(Uuid::new_v4()); Ok(()) }).is_err());
        assert_eq!(store.load().unwrap().default_connection, Some(id));
        store.update(|r| r.remove(id)).unwrap();
        assert_eq!(store.load().unwrap().default_connection, None);
    }
    #[test]
    fn one_process_owns_a_rotating_saved_session_at_a_time() {
        let (_fixture, store) = fixture();
        let id = Uuid::new_v4();
        let lease = store.lease(id).unwrap();
        assert!(store.lease(id).is_err());
        drop(lease);
        assert!(store.lease(id).is_ok());
    }
    #[test]
    fn corruption_is_reported_without_overwriting_the_original() {
        let (_fixture, store) = fixture();
        store.initialize().unwrap();
        let path = store.root().join("connections.json");
        std::fs::write(&path, "not valid json").unwrap();
        assert!(store.load().is_err());
        assert!(store.update(|_| Ok(())).is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "not valid json");
    }
}
