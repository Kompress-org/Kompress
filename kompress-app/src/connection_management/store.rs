use super::model::{Connection, ConnectionExport, Registry};
use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use std::{
    fs::{File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Clone)]
pub struct Store {
    root: PathBuf,
}
pub struct ConnectionLease {
    _file: File,
}
pub struct AccountLease {
    _file: File,
}
impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    fn initialize(&self) -> Result<()> {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&self.root)?;
        Ok(())
    }
    fn open(&self, name: &str) -> Result<File> {
        self.initialize()?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        Ok(options.open(self.root.join(name))?)
    }
    // Signed-in clients share a connection; maintenance needs it to itself.
    pub fn lease(&self, id: Uuid) -> Result<ConnectionLease> {
        let file = self.open(&format!("{id}.lock"))?;
        FileExt::try_lock_shared(&file)
            .context("This connection is being changed by another client process")?;
        Ok(ConnectionLease { _file: file })
    }
    pub fn exclusive_lease(&self, id: Uuid) -> Result<ConnectionLease> {
        let file = self.open(&format!("{id}.lock"))?;
        FileExt::try_lock_exclusive(&file)
            .context("This connection is already open in another client process")?;
        Ok(ConnectionLease { _file: file })
    }
    // An account is signed in by one client at a time; `None` means another client has it.
    pub fn account_lease(&self, connection: Uuid, account: Uuid) -> Result<Option<AccountLease>> {
        let file = self.open(&format!("account-{connection}-{account}.lock"))?;
        match FileExt::try_lock_exclusive(&file) {
            Ok(()) => Ok(Some(AccountLease { _file: file })),
            Err(error) if error.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {
                Ok(None)
            }
            Err(error) => Err(error.into()),
        }
    }
    fn generation_name(connection: Uuid, server: Uuid, account: Uuid) -> String {
        format!("session-{connection}-{server}-{account}.generation")
    }
    // Accounts with a saved-session record on this connection, most recently saved first.
    pub fn saved_accounts(&self, connection: Uuid, server: Uuid) -> Result<Vec<Uuid>> {
        let prefix = format!("session-{connection}-{server}-");
        let entries = match std::fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        let mut accounts = Vec::new();
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some(account) = name
                .to_str()
                .and_then(|name| name.strip_prefix(&prefix))
                .and_then(|name| name.strip_suffix(".generation"))
                .and_then(|account| Uuid::parse_str(account).ok())
            else {
                continue;
            };
            accounts.push((entry.metadata()?.modified()?, account));
        }
        accounts.sort_by(|a, b| b.0.cmp(&a.0));
        Ok(accounts.into_iter().map(|(_, account)| account).collect())
    }
    // This fixed-size, non-secret generation is flushed before credentials are
    // consumed or forgotten. A stale vault record can never restore a session.
    pub fn invalidate_saved_session(
        &self,
        connection: Uuid,
        server: Uuid,
        account: Uuid,
    ) -> Result<Uuid> {
        let mut file = self.open(&Self::generation_name(connection, server, account))?;
        file.lock_exclusive()?;
        let generation = Uuid::new_v4();
        file.seek(SeekFrom::Start(0))?;
        file.write_all(&[0])?;
        file.write_all(generation.as_bytes())?;
        file.set_len(17)?;
        file.sync_all()?;
        #[cfg(unix)]
        File::open(&self.root)?.sync_all()?;
        Ok(generation)
    }
    pub fn saved_session_generation(
        &self,
        connection: Uuid,
        server: Uuid,
        account: Uuid,
    ) -> Result<Option<Uuid>> {
        Ok(self
            .read_session_state(connection, server, account)?
            .map(|(_, generation)| generation))
    }
    pub fn restorable_session_generation(
        &self,
        connection: Uuid,
        server: Uuid,
        account: Uuid,
    ) -> Result<Option<Uuid>> {
        Ok(self
            .read_session_state(connection, server, account)?
            .and_then(|(ready, generation)| ready.then_some(generation)))
    }
    pub fn commit_saved_session(
        &self,
        connection: Uuid,
        server: Uuid,
        account: Uuid,
        generation: Uuid,
    ) -> Result<()> {
        let mut file = self.open(&Self::generation_name(connection, server, account))?;
        file.lock_exclusive()?;
        ensure!(
            file.metadata()?.len() == 17,
            "Saved session state is incomplete"
        );
        let mut bytes = [0; 17];
        file.read_exact(&mut bytes)?;
        ensure!(
            bytes[0] == 0 && &bytes[1..] == generation.as_bytes(),
            "Saved session changed before secure storage completed"
        );
        file.seek(SeekFrom::Start(0))?;
        file.write_all(&[1])?;
        file.sync_all()?;
        Ok(())
    }
    fn read_session_state(
        &self,
        connection: Uuid,
        server: Uuid,
        account: Uuid,
    ) -> Result<Option<(bool, Uuid)>> {
        let path = self
            .root
            .join(Self::generation_name(connection, server, account));
        let mut file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        FileExt::lock_shared(&file)?;
        ensure!(
            file.metadata()?.len() == 17,
            "Saved session state is incomplete; sign in again"
        );
        let mut state = [0; 1];
        let mut bytes = [0; 16];
        file.read_exact(&mut state)?;
        ensure!(
            state[0] <= 1,
            "Saved session state is invalid; sign in again"
        );
        file.read_exact(&mut bytes)?;
        let generation = Uuid::from_bytes(bytes);
        ensure!(
            !generation.is_nil(),
            "Saved session state is invalid; sign in again"
        );
        Ok(Some((state[0] == 1, generation)))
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
        } else {
            Ok(Uuid::parse_str(text.trim())?)
        }
    }
    fn read_local(&self) -> Result<Registry> {
        match std::fs::read(self.root.join("connections.json")) {
            Ok(bytes) => {
                ensure!(
                    bytes.len() <= 1024 * 1024,
                    "Connection settings are too large"
                );
                let registry: Registry = serde_json::from_slice(&bytes)
                    .context("Invalid connection settings")?;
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
        if let Some(path) = std::env::var_os("KOMPRESS_MANAGED_CONNECTIONS") {
            let bytes =
                std::fs::read(path).context("Could not read administrator-managed connections")?;
            ensure!(
                bytes.len() <= 1024 * 1024,
                "Managed connection settings are too large"
            );
            let document: ConnectionExport = serde_json::from_slice(&bytes)?;
            ensure!(
                document.version == 1,
                "Unsupported managed connections version"
            );
            for entry in document.connections {
                let mut connection = Connection::new(entry.name, &entry.endpoint)?;
                let server_id = entry.server_id.context("Managed connections require a server identity")?;
                connection.server_id = Some(server_id);
                connection.id = Uuid::new_v5(
                    &Uuid::NAMESPACE_URL,
                    format!(
                        "kompress-managed:{}:{}",
                        connection.endpoint,
                        server_id
                    )
                    .as_bytes(),
                );
                connection.managed = true;
                if let Some(old) = previous.iter().find(|c| c.id == connection.id) {
                    connection.last_connected_at = old.last_connected_at;
                }
                registry.connections.push(connection);
            }
        }
        if registry
            .default_connection
            .is_some_and(|id| !registry.connections.iter().any(|c| c.id == id))
        {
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
    pub fn repair_history(&self) -> Result<()> {
        let lock = self.open("settings.lock")?;
        lock.lock_exclusive()?;
        let path = self.root.join("connections.json");
        let bytes = std::fs::read(&path)?;
        ensure!(bytes.len() <= 1024 * 1024, "Connection settings are too large");
        let mut document: serde_json::Value = serde_json::from_slice(&bytes)
            .context("Invalid connection settings; history could not be repaired")?;
        let connections = document
            .get_mut("connections")
            .and_then(serde_json::Value::as_array_mut)
            .context("Invalid connection list; history could not be repaired")?;
        let mut repaired = false;
        for connection in connections {
            let Some(value) = connection.get_mut("last_connected_at") else {
                continue;
            };
            if value.is_null()
                || value.as_str().is_some_and(|text| text.parse::<jiff::Timestamp>().is_ok())
            {
                continue;
            }
            *value = serde_json::Value::Null;
            repaired = true;
        }
        ensure!(
            repaired,
            "No invalid connection history was found; reload settings instead"
        );
        let registry: Registry = serde_json::from_value(document)
            .context("Other connection settings are invalid; the original file was preserved")?;
        registry.validate()?;
        let name = format!("connections-{}.before-history-repair.json", Uuid::new_v4());
        let mut backup = self.open(&name)?;
        backup.write_all(&bytes)?;
        backup.sync_all()?;
        drop(backup);
        #[cfg(unix)]
        File::open(&self.root)?.sync_all()?;
        self.write_registry(&registry)
    }
    pub fn update<T>(&self, update: impl FnOnce(&mut Registry) -> Result<T>) -> Result<T> {
        let lock = self.open("settings.lock")?;
        lock.lock_exclusive()?;
        let mut registry = self.read_registry()?;
        let result = update(&mut registry)?;
        registry.validate()?;
        self.write_registry(&registry)?;
        Ok(result)
    }
    fn write_registry(&self, registry: &Registry) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(registry)?;
        common::atomic_file::write_private(&self.root.join("connections.json"), &bytes)?;
        Ok(())
    }
    pub fn import(&self, text: &str) -> Result<()> {
        ensure!(text.len() <= 1024 * 1024, "Connection import is too large");
        let document: ConnectionExport = serde_json::from_str(text)?;
        self.update(|registry| document.import(registry))
    }
    pub fn export(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(
            &ConnectionExport::from_registry(&self.load()?),
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::Connection;
    use super::*;
    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn fixture() -> (Fixture, Store) {
        let path = std::env::temp_dir().join(format!("kompress-connection-store-{}", Uuid::new_v4()));
        (Fixture(path.clone()), Store::new(path))
    }
    #[test]
    fn invalid_updates_leave_original_settings_and_default_intact() {
        let (_fixture, store) = fixture();
        let connection = Connection::new("Local".into(), "http://localhost:50051").unwrap();
        let id = connection.id;
        store
            .update(|r| {
                r.default_connection = Some(id);
                r.connections.push(connection);
                Ok(())
            })
            .unwrap();
        assert!(
            store
                .update(|r| {
                    r.default_connection = Some(Uuid::new_v4());
                    Ok(())
                })
                .is_err()
        );
        assert_eq!(store.load().unwrap().default_connection, Some(id));
        store.update(|r| r.remove(id)).unwrap();
        assert_eq!(store.load().unwrap().default_connection, None);
    }
    #[test]
    fn clients_share_a_connection_but_maintenance_needs_it_alone() {
        let (_fixture, store) = fixture();
        let id = Uuid::new_v4();
        let first = store.lease(id).unwrap();
        let second = store.lease(id).unwrap();
        assert!(store.exclusive_lease(id).is_err());
        drop((first, second));
        let maintenance = store.exclusive_lease(id).unwrap();
        assert!(store.lease(id).is_err());
        drop(maintenance);
        assert!(store.lease(id).is_ok());
    }
    #[test]
    fn one_client_at_a_time_owns_an_account() {
        let (_fixture, store) = fixture();
        let (connection, account) = (Uuid::new_v4(), Uuid::new_v4());
        let owner = store.account_lease(connection, account).unwrap().unwrap();
        assert!(store.account_lease(connection, account).unwrap().is_none());
        assert!(
            store
                .account_lease(connection, Uuid::new_v4())
                .unwrap()
                .is_some()
        );
        drop(owner);
        assert!(store.account_lease(connection, account).unwrap().is_some());
    }
    #[test]
    fn saved_accounts_are_listed_per_connection_and_server() {
        let (_fixture, store) = fixture();
        let (connection, server) = (Uuid::new_v4(), Uuid::new_v4());
        let (first, second) = (Uuid::new_v4(), Uuid::new_v4());
        assert!(store.saved_accounts(connection, server).unwrap().is_empty());
        store
            .invalidate_saved_session(connection, server, first)
            .unwrap();
        store
            .invalidate_saved_session(connection, server, second)
            .unwrap();
        store
            .invalidate_saved_session(Uuid::new_v4(), server, Uuid::new_v4())
            .unwrap();
        let mut accounts = store.saved_accounts(connection, server).unwrap();
        accounts.sort();
        let mut expected = vec![first, second];
        expected.sort();
        assert_eq!(accounts, expected);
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
    #[cfg(unix)]
    #[test]
    fn saved_settings_stay_private_and_leave_no_temporary_file() {
        use std::os::unix::fs::PermissionsExt;
        let (_fixture, store) = fixture();
        store.update(|_| Ok(())).unwrap();
        let path = store.root().join("connections.json");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        store.update(|_| Ok(())).unwrap();
        assert_eq!(std::fs::metadata(path).unwrap().permissions().mode() & 0o777, 0o600);
        let mut names: Vec<_> = std::fs::read_dir(store.root())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        names.sort();
        assert_eq!(names, ["connections.json", "settings.lock"]);
    }
    #[cfg(unix)]
    #[test]
    fn saving_replaces_a_link_and_leaves_the_settings_behind_it() {
        let (_fixture, store) = fixture();
        store.update(|_| Ok(())).unwrap();
        let path = store.root().join("connections.json");
        let target = store.root().join("elsewhere.json");
        std::fs::rename(&path, &target).unwrap();
        std::os::unix::fs::symlink(&target, &path).unwrap();
        let before = std::fs::read(&target).unwrap();
        store
            .update(|registry| {
                registry
                    .connections
                    .push(Connection::new("Local".into(), "http://localhost:50051")?);
                Ok(())
            })
            .unwrap();
        assert!(!path.is_symlink());
        assert_eq!(std::fs::read(target).unwrap(), before);
        assert_eq!(store.load().unwrap().connections.len(), 1);
    }
    #[test]
    fn repairing_history_preserves_saved_servers_and_the_original_file() {
        let (_fixture, store) = fixture();
        store.initialize().unwrap();
        let mut registry = Registry::default();
        let mut local = Connection::new("Local".into(), "http://localhost:50051").unwrap();
        let id = local.id;
        let server = Uuid::new_v4();
        local.server_id = Some(server);
        local.remembered_username = Some("saved-user".into());
        let account = Uuid::new_v4();
        let generation = store.invalidate_saved_session(id, server, account).unwrap();
        store.commit_saved_session(id, server, account, generation).unwrap();
        let mut office = Connection::new("Office".into(), "https://office.example").unwrap();
        office.last_connected_at = Some(jiff::Timestamp::from_second(1791407396).unwrap());
        registry.connections = vec![local, office];
        registry.default_connection = Some(id);
        registry.startup = super::super::model::Startup::Ask;
        let expected = serde_json::to_value(registry).unwrap();
        let mut invalid = expected.clone();
        invalid["connections"][0]["last_connected_at"] = serde_json::json!(1791407396);
        let bytes = serde_json::to_vec_pretty(&invalid).unwrap();
        let path = store.root().join("connections.json");
        std::fs::write(&path, &bytes).unwrap();
        assert!(store.load().is_err());
        store.repair_history().unwrap();
        assert_eq!(serde_json::to_value(store.load().unwrap()).unwrap(), expected);
        assert_eq!(
            store.restorable_session_generation(id, server, account).unwrap(),
            Some(generation)
        );
        let backups: Vec<_> = std::fs::read_dir(store.root())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.to_string_lossy().ends_with(".before-history-repair.json"))
            .collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(std::fs::read(&backups[0]).unwrap(), bytes);
        let repaired_bytes = std::fs::read(&path).unwrap();
        assert!(store.repair_history().is_err());
        assert_eq!(std::fs::read(path).unwrap(), repaired_bytes);
    }
    #[test]
    fn history_repair_refuses_unrelated_invalid_settings() {
        for field in ["endpoint", "id", "server_id"] {
            let (_fixture, store) = fixture();
            store.initialize().unwrap();
            let mut registry = Registry::default();
            registry
                .connections
                .push(Connection::new("Local".into(), "http://localhost:50051").unwrap());
            let mut invalid = serde_json::to_value(registry).unwrap();
            invalid["connections"][0]["last_connected_at"] = serde_json::json!(1791407396);
            invalid["connections"][0][field] = serde_json::json!("invalid");
            let bytes = serde_json::to_vec(&invalid).unwrap();
            let path = store.root().join("connections.json");
            std::fs::write(&path, &bytes).unwrap();
            assert!(store.repair_history().is_err());
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            assert!(!std::fs::read_dir(store.root()).unwrap().any(|entry| {
                entry.unwrap().file_name().to_string_lossy().ends_with(".before-history-repair.json")
            }));
        }
    }
    #[test]
    fn invalidation_survives_reopen_and_is_scoped_to_the_connection() {
        let (_fixture, store) = fixture();
        let (connection, server, account) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        assert_eq!(
            store
                .saved_session_generation(connection, server, account)
                .unwrap(),
            None
        );
        let old = store
            .invalidate_saved_session(connection, server, account)
            .unwrap();
        let next = store
            .invalidate_saved_session(connection, server, account)
            .unwrap();
        assert_ne!(old, next);
        let reopened = Store::new(store.root());
        assert_eq!(
            reopened
                .saved_session_generation(connection, server, account)
                .unwrap(),
            Some(next)
        );
        assert_eq!(
            reopened
                .saved_session_generation(Uuid::new_v4(), server, account)
                .unwrap(),
            None
        );
        assert_eq!(
            reopened
                .saved_session_generation(connection, server, Uuid::new_v4())
                .unwrap(),
            None
        );
        let file = store
            .root()
            .join(format!("session-{connection}-{server}-{account}.generation"));
        std::fs::write(file, b"partial").unwrap();
        assert!(
            reopened
                .saved_session_generation(connection, server, account)
                .is_err()
        );
        assert!(
            reopened
                .invalidate_saved_session(connection, server, account)
                .is_ok()
        );
    }
    #[test]
    fn a_detached_vault_worker_keeps_ownership_until_it_finishes() {
        let (_fixture, store) = fixture();
        let id = Uuid::new_v4();
        let owner = std::sync::Arc::new(store.exclusive_lease(id).unwrap());
        let worker_lease = owner.clone();
        let (release, wait) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let _lease = worker_lease;
            wait.recv_timeout(std::time::Duration::from_secs(5))
                .unwrap();
        });
        drop(owner);
        assert!(store.exclusive_lease(id).is_err());
        release.send(()).unwrap();
        worker.join().unwrap();
        assert!(store.exclusive_lease(id).is_ok());
    }

    #[test]
    fn only_a_completed_save_can_be_restored_and_stale_workers_cannot_commit() {
        let (_fixture, store) = fixture();
        let (connection, server, account) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let first = store
            .invalidate_saved_session(connection, server, account)
            .unwrap();
        assert_eq!(
            store
                .restorable_session_generation(connection, server, account)
                .unwrap(),
            None
        );
        store
            .commit_saved_session(connection, server, account, first)
            .unwrap();
        assert_eq!(
            store
                .restorable_session_generation(connection, server, account)
                .unwrap(),
            Some(first)
        );
        let second = store
            .invalidate_saved_session(connection, server, account)
            .unwrap();
        assert_eq!(
            store
                .restorable_session_generation(connection, server, account)
                .unwrap(),
            None
        );
        assert!(
            store
                .commit_saved_session(connection, server, account, first)
                .is_err()
        );
        store
            .commit_saved_session(connection, server, account, second)
            .unwrap();
        assert_eq!(
            store
                .restorable_session_generation(connection, server, account)
                .unwrap(),
            Some(second)
        );
    }
}
