use super::{
    Connection, Store,
    credentials::{self, RememberedSession},
    model::ServerIdentityChanged,
    store::{AccountLease, ConnectionLease},
};
use crate::{
    auth::AuthClient,
    transport::{authenticated_request, connect_channel},
};
use anyhow::{Context, Result, ensure};
use jiff::{SignedDuration, Timestamp};
use common::proto::kompress::{
    auth::{GetServerIdentityRequest, LoginRequest, auth_service_client::AuthServiceClient},
    connection_management::{connection_management_client::ConnectionManagementClient, *},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, OnceLock, RwLock, Weak,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tonic::{Request, transport::Channel};
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionView {
    pub user_id: String,
    pub username: String,
    pub role: String,
    pub timezone: String,
    pub phone_country: String,
    pub server_id: String,
    pub session_id: String,
    pub requires_security_setup: bool,
}
struct Access {
    token: String,
    expires: Timestamp,
    active: bool,
    idle_deadline: Option<Timestamp>,
    session_deadline: Timestamp,
}
struct Deadlines {
    access: Timestamp,
    idle: Option<Timestamp>,
    session: Timestamp,
}
// Dropping an in-flight renewal has an unknown server outcome. Even cancellation
// must stop this process from retrying the previous refresh credential.
struct RenewalAttempt<'a> {
    access: &'a RwLock<Access>,
    failure: &'a Mutex<Option<String>>,
    committed: bool,
}
impl Drop for RenewalAttempt<'_> {
    fn drop(&mut self) {
        if !self.committed {
            self.access.write().unwrap_or_else(|poison| poison.into_inner()).active = false;
            let mut failure = self.failure.lock().unwrap_or_else(|poison| poison.into_inner());
            if failure.is_none() {
                *failure = Some("Session renewal was interrupted; sign in again".into());
            }
        }
    }
}
static ACCESS: OnceLock<Mutex<HashMap<String, Weak<RwLock<Access>>>>> = OnceLock::new();

/// Resolves a session handle at the request boundary. Handles from a disconnected
/// context remain unusable even when another connection subsequently signs in.
pub fn resolve_access(token: &str) -> Result<String> {
    let registry = ACCESS.get_or_init(Default::default).lock().map_err(|_| anyhow::anyhow!("Session registry is unavailable"))?;
    match registry.get(token) {
        None => {
            ensure!(
                !token.starts_with("managed-session:"),
                "Session ended; sign in again"
            );
            Ok(token.to_owned())
        }
        Some(access) => {
            let access = access.upgrade().context("Session ended; sign in again")?;
            let access = access.read().map_err(|_| anyhow::anyhow!("Session state is unavailable; sign in again"))?;
            ensure!(
                access.active
                    && access.expires > now()
                    && access.idle_deadline.is_none_or(|deadline| deadline > now())
                    && access.session_deadline > now(),
                tonic::Status::unauthenticated("Session expired or revoked; sign in again")
            );
            Ok(access.token.clone())
        }
    }
}
pub fn now() -> Timestamp {
    Timestamp::now()
}

pub fn discovery_endpoints(endpoint: &str) -> Vec<String> {
    if endpoint == crate::transport::DEFAULT_GRPC_ENDPOINT || endpoint.is_empty() {
        vec![
            crate::transport::DEFAULT_GRPC_ENDPOINT.into(),
            "http://127.0.0.1:50051".into(),
        ]
    } else {
        vec![endpoint.into()]
    }
}

pub async fn detect_local(store: &Store) -> Result<Connection> {
    let mut failures = Vec::new();
    for endpoint in discovery_endpoints(crate::transport::DEFAULT_GRPC_ENDPOINT) {
        let mut connection = Connection::new("Local server".into(), &endpoint)?;
        match probe(&connection).await {
            Ok(server) => {
                connection.server_id = Some(server);
                return store.update(|registry| save_detected_local(registry, connection));
            }
            Err(error) => failures.push(format!("{endpoint}: {error:#}")),
        }
    }
    anyhow::bail!(
        "No local server found. Start your local server and try again.\n{}",
        failures.join("\n")
    )
}

fn save_detected_local(
    registry: &mut super::Registry,
    connection: Connection,
) -> Result<Connection> {
    let server = connection
        .server_id
        .context("Detected server has no identity")?;
    let endpoints = discovery_endpoints(crate::transport::DEFAULT_GRPC_ENDPOINT);
    let mut existing = None;
    for saved in &registry.connections {
        if endpoints.contains(&saved.endpoint) || saved.endpoint == "http://localhost:50051" {
            saved.verify_identity(server)?;
            if existing.is_none() {
                existing = Some(saved.clone());
            }
        }
    }
    if let Some(saved) = existing.or_else(|| {
        registry
            .connections
            .iter()
            .find(|saved| saved.server_id == Some(server))
            .cloned()
    }) {
        return Ok(saved);
    }
    registry.connections.push(connection.clone());
    Ok(connection)
}

pub async fn probe(connection: &Connection) -> Result<Uuid> {
    let (_, server) = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        VerifiedConnection::probe(connection),
    )
    .await
    .context("Server check timed out; check the address and network, then retry")??;
    Ok(server)
}

pub fn local_fallback(connection: &Connection) -> Option<Connection> {
    if connection.managed {
        return None;
    }
    let endpoint = match connection.endpoint.as_str() {
        crate::transport::DEFAULT_GRPC_ENDPOINT => "http://127.0.0.1:50051",
        "http://127.0.0.1:50051" => crate::transport::DEFAULT_GRPC_ENDPOINT,
        _ => return None,
    };
    let mut alternate = connection.clone();
    alternate.endpoint = endpoint.into();
    Some(alternate)
}

pub async fn trust_server_identity(
    store: &Store,
    id: Uuid,
    expected: Uuid,
    actual: Uuid,
    endpoint: String,
) -> Result<()> {
    let connection = store.load()?.get(id)?.clone();
    if connection.managed
        || connection.server_id != Some(expected)
        || expected == actual
        || actual.is_nil()
    {
        anyhow::bail!("Saved server identity changed; retry the connection check");
    }
    if endpoint != connection.endpoint
        && !local_fallback(&connection).is_some_and(|alternate| alternate.endpoint == endpoint)
    {
        anyhow::bail!("Server address changed; retry the connection check");
    }
    let lease = Arc::new(store.exclusive_lease(id)?);
    let mut untrusted = connection.clone();
    untrusted.server_id = None;
    untrusted.endpoint = endpoint.clone();
    let observed = probe(&untrusted).await?;
    if observed != actual {
        anyhow::bail!("Server identity changed again; retry the connection check");
    }
    let credential_store = store.clone();
    let worker_lease = lease.clone();
    tokio::task::spawn_blocking(move || {
        let _lease = worker_lease;
        for account in credential_store.saved_accounts(id, expected)? {
            if credential_store
                .restorable_session_generation(id, expected, account)?
                .is_some()
            {
                credentials::forget(&credential_store, id, expected, account)?;
            } else {
                credential_store.invalidate_saved_session(id, expected, account)?;
            }
        }
        Ok::<(), anyhow::Error>(())
    })
    .await
    .context("Credential cleanup worker failed")??;
    store.update(|registry| {
        let current = registry
            .connections
            .iter_mut()
            .find(|item| item.id == id)
            .context("Connection removed")?;
        ensure!(
            !current.managed
                && current.endpoint == connection.endpoint
                && current.server_id == Some(expected),
            "Saved server changed during verification"
        );
        current.endpoint = endpoint;
        current.server_id = Some(actual);
        current.remembered_username = None;
        current.last_connected_at = None;
        Ok(())
    })?;
    Ok(())
}

pub struct VerifiedConnection {
    pub connection: Connection,
    pub channel: Channel,
    pub server: Uuid,
    store: Store,
    lease: Arc<ConnectionLease>,
}
pub enum LoginAttempt {
    Complete(Arc<ManagedSession>),
    SecondFactor(PendingLogin),
}
pub struct PendingLogin {
    connection: Option<VerifiedConnection>,
    challenge: common::proto::kompress::auth::SecondFactorChallenge,
    remember: bool,
}
impl PendingLogin {
    pub fn challenge(&self) -> &common::proto::kompress::auth::SecondFactorChallenge {
        &self.challenge
    }
    pub async fn complete(
        &mut self,
        proof: common::proto::kompress::auth::SecondFactorProof,
    ) -> Result<Arc<ManagedSession>> {
        use common::proto::kompress::auth::{
            CompleteSecondFactorRequest, two_factor_auth_client::TwoFactorAuthClient,
        };
        let connection = self
            .connection
            .as_ref()
            .context("Verification has already completed")?;
        let response = TwoFactorAuthClient::new(connection.channel.clone())
            .complete_login(timed(CompleteSecondFactorRequest {
                token: self.challenge.token.clone(),
                proof: Some(proof),
            }))
            .await?
            .into_inner();
        self.connection
            .take()
            .context("Verification has already completed")?
            .finish_login(
                common::proto::kompress::auth::LoginResponse {
                    session: response.session,
                    user_id: response.user_id,
                    username: response.username,
                    role: response.role,
                    timezone: response.timezone,
                    phone_country: response.phone_country,
                    ..Default::default()
                },
                self.remember,
            )
            .await
    }
    pub async fn cancel(&self) -> Result<()> {
        use common::proto::kompress::auth::{
            CancelSecondFactorRequest, two_factor_auth_client::TwoFactorAuthClient,
        };
        if let Some(connection) = &self.connection {
            TwoFactorAuthClient::new(connection.channel.clone())
                .cancel_login(timed(CancelSecondFactorRequest {
                    token: self.challenge.token.clone(),
                }))
                .await?;
        }
        Ok(())
    }
}
impl VerifiedConnection {
    pub async fn discover(store: Store, endpoint: &str) -> Result<Self> {
        let mut failures = Vec::new();
        for endpoint in discovery_endpoints(endpoint) {
            let name = if endpoint == crate::transport::DEFAULT_GRPC_ENDPOINT
                || endpoint == "http://127.0.0.1:50051"
            {
                "Local server"
            } else {
                "Configured server"
            };
            let mut connection = Connection::new(name.into(), &endpoint)?;
            match probe(&connection).await {
                Ok(server) => {
                    connection.server_id = Some(server);
                    let id = connection.id;
                    store.update(|registry| {
                        ensure!(
                            registry.connections.is_empty(),
                            "Saved servers changed during discovery; choose a saved server"
                        );
                        registry.connections.push(connection);
                        Ok(())
                    })?;
                    return Self::open_detected(store, id).await;
                }
                Err(error) => failures.push(format!("{endpoint}: {error:#}")),
            }
        }
        anyhow::bail!(
            "No server found at the configured address. Start the server and retry, or add its address.\n{}",
            failures.join("\n")
        )
    }
    pub async fn open_detected(store: Store, id: Uuid) -> Result<VerifiedConnection> {
        let first = tokio::time::timeout(
            std::time::Duration::from_secs(15),
            VerifiedConnection::open(store.clone(), id),
        )
        .await
        .context("Connection timed out; check the server and retry")
        .and_then(|result| result);
        let failure = match first {
            Ok(verified) => return Ok(verified),
            Err(error) => error,
        };
        if failure.downcast_ref::<ServerIdentityChanged>().is_some() {
            return Err(failure);
        }
        let connection = store.load()?.get(id)?.clone();
        let Some(alternate) = local_fallback(&connection) else {
            return Err(failure);
        };
        let lease = store.exclusive_lease(id)?;
        let server = probe(&alternate).await.map_err(|error| {
            if error.downcast_ref::<ServerIdentityChanged>().is_some() {
                error
            } else {
                failure.context(format!("The other local address also failed: {error:#}"))
            }
        })?;
        store.update(|r| {
            let current = r
                .connections
                .iter_mut()
                .find(|c| c.id == id)
                .context("Connection removed")?;
            ensure!(
                !current.managed && current.endpoint == connection.endpoint,
                "Connection address changed during detection"
            );
            current.verify_identity(server)?;
            current.endpoint = alternate.endpoint.clone();
            current.server_id = Some(server);
            Ok(())
        })?;
        drop(lease);
        tokio::time::timeout(
            std::time::Duration::from_secs(15),
            VerifiedConnection::open(store, id),
        )
        .await
        .context("Connection timed out; check the server and retry")?
    }

    pub async fn probe(connection: &Connection) -> Result<(Channel, Uuid)> {
        let channel = connect_with_retry(&connection.endpoint).await?;
        let info = AuthServiceClient::new(channel.clone())
            .get_server_identity(timed(GetServerIdentityRequest {}))
            .await?
            .into_inner();
        ensure!(
            info.connection_management_version == 2,
            "Server does not support this client's connection management protocol"
        );
        let server =
            Uuid::parse_str(&info.instance_id).context("Server returned an invalid identity")?;
        connection.verify_identity(server)?;
        Ok((channel, server))
    }
    pub async fn open(store: Store, id: Uuid) -> Result<Self> {
        let lease = Arc::new(store.lease(id)?);
        let connection = store.load()?.get(id)?.clone();
        let (channel, server) = Self::probe(&connection).await?;
        store.update(|registry| {
            let current = registry
                .connections
                .iter_mut()
                .find(|c| c.id == id)
                .context("Connection removed")?;
            ensure!(
                current.endpoint == connection.endpoint,
                "Connection changed while connecting"
            );
            current.verify_identity(server)?;
            current.server_id = Some(server);
            current.last_connected_at = Some(now());
            Ok(())
        })?;
        Ok(Self {
            connection,
            channel,
            server,
            store,
            lease,
        })
    }
    pub async fn login(
        self,
        username: String,
        password: String,
        kind: ClientKind,
        label: String,
        version: String,
        remember: bool,
    ) -> Result<LoginAttempt> {
        let response = AuthServiceClient::new(self.channel.clone())
            .login(timed(LoginRequest {
                identifier: username,
                password,
                client: Some(ClientInfo {
                    installation_id: self.store.installation_id()?.to_string(),
                    device_label: label,
                    kind: kind as i32,
                    version,
                    remember,
                }),
            }))
            .await?
            .into_inner();
        self.accept_login(response, remember).await
    }
    pub async fn ssh_login(
        self,
        username: String,
        fingerprint: String,
        agent: crate::ssh_auth::AgentOptions,
        kind: ClientKind,
        label: String,
        version: String,
        remember: bool,
    ) -> Result<LoginAttempt> {
        let response = crate::ssh_auth::login(
            self.channel.clone(),
            self.server,
            username,
            ClientInfo {
                installation_id: self.store.installation_id()?.to_string(),
                device_label: label,
                kind: kind as i32,
                version,
                remember,
            },
            &agent,
            &fingerprint,
        )
        .await?;
        self.accept_login(
            common::proto::kompress::auth::LoginResponse {
                session: response.session,
                user_id: response.user_id,
                username: response.username,
                role: response.role,
                timezone: response.timezone,
                phone_country: response.phone_country,
                second_factor: response.second_factor,
                ..Default::default()
            },
            remember,
        )
        .await
    }
    async fn accept_login(
        self,
        response: common::proto::kompress::auth::LoginResponse,
        remember: bool,
    ) -> Result<LoginAttempt> {
        if let Some(challenge) = response.second_factor {
            ensure!(
                response.session.is_none()
                    && response.access_token.is_empty()
                    && !challenge.token.is_empty(),
                "Invalid second-factor challenge"
            );
            return Ok(LoginAttempt::SecondFactor(PendingLogin {
                connection: Some(self),
                challenge,
                remember,
            }));
        }
        Ok(LoginAttempt::Complete(
            self.finish_login(response, remember).await?,
        ))
    }
    async fn finish_login(
        self,
        response: common::proto::kompress::auth::LoginResponse,
        remember: bool,
    ) -> Result<Arc<ManagedSession>> {
        let credentials = response
            .session
            .context("Server did not issue a device session")?;
        validate_live_credentials(&credentials, self.server)?;
        let account = Uuid::parse_str(&response.user_id)
            .ok()
            .filter(|account| !account.is_nil())
            .context("Server returned an invalid account identity")?;
        let account_lease = self.store.account_lease(self.connection.id, account)?;
        let view = SessionView {
            user_id: response.user_id,
            username: response.username,
            role: response.role,
            timezone: response.timezone,
            phone_country: response.phone_country,
            server_id: credentials.server_id.clone(),
            session_id: credentials.session_id.clone(),
            requires_security_setup: credentials.requires_security_setup,
        };
        let remember = remember && credentials.persistent;
        let Some(account_lease) = account_lease else {
            let session = self.activate(credentials, view, false, account, None)?;
            let _ = session.end_remote().await;
            anyhow::bail!(
                "This account is signed in on another client. Close it there, or sign in with another account."
            );
        };
        let session =
            self.activate(credentials, view, remember, account, Some(account_lease))?;
        // Explicit sign-in replaces this account's remembered session, including
        // when the replacement is session-only.
        let generation = match session.store.invalidate_saved_session(
            session.connection_id,
            session.server,
            account,
        ) {
            Ok(generation) => generation,
            Err(error) => {
                let _ = session.logout().await;
                return Err(error);
            }
        };
        if let Err(error) = session.persist(generation).await {
            let _ = session.logout().await;
            return Err(anyhow::anyhow!(
                "Sign-in could not be remembered. {error:#}"
            ));
        }
        ManagedSession::start(&session);
        Ok(session)
    }
    pub async fn restore(self) -> Result<Option<Arc<ManagedSession>>> {
        let id = self.connection.id;
        let server = self.server;
        let store = self.store.clone();
        let lease = self.lease.clone();
        // Restore the most recent saved account that no other client has open.
        let claimed = tokio::task::spawn_blocking(move || {
            let _lease = lease;
            for account in store.saved_accounts(id, server)? {
                let Some(account_lease) = store.account_lease(id, account)? else {
                    continue;
                };
                if let Some(saved) = credentials::load(&store, id, server, account)? {
                    return Ok::<_, anyhow::Error>(Some((account, account_lease, saved)));
                }
            }
            Ok(None)
        })
        .await??;
        let Some((account, account_lease, saved)) = claimed else {
            return Ok(None);
        };
        ensure!(
            saved.view.server_id == server.to_string()
                && saved.credentials.server_id == server.to_string(),
            "Saved session belongs to another server"
        );
        let session = self.activate(
            saved.credentials,
            saved.view,
            true,
            account,
            Some(account_lease),
        )?;
        session.renew_inner(true, true).await?;
        let mut auth = AuthClient::with_channel(session.channel.clone()).await?;
        let authorization = auth.get_authorization(&session.handle).await?;
        session.view.lock().map_err(|_| anyhow::anyhow!("Session view is unavailable"))?.role = authorization.role;
        ManagedSession::start(&session);
        Ok(Some(session))
    }
    fn activate(
        self,
        credentials: SessionCredentials,
        view: SessionView,
        remember: bool,
        account: Uuid,
        account_lease: Option<AccountLease>,
    ) -> Result<Arc<ManagedSession>> {
        ensure!(
            credentials.server_id == self.server.to_string()
                && credentials.session_id == view.session_id
                && !credentials.refresh_token.is_empty(),
            "Invalid session response"
        );
        let handle = format!("managed-session:{}", Uuid::new_v4());
        let deadlines = deadlines(&credentials)?;
        let last_touch = deadlines
            .idle
            .zip(credentials.idle_timeout_seconds)
            .map_or(now() - SignedDuration::from_secs(30), |(deadline, seconds)| {
                deadline - SignedDuration::from_secs(i64::from(seconds))
            });
        let access = Arc::new(RwLock::new(Access {
            token: credentials.access_token.clone(),
            expires: deadlines.access,
            active: true,
            idle_deadline: deadlines.idle,
            session_deadline: deadlines.session,
        }));
        {
            let mut registry = ACCESS.get_or_init(Default::default).lock().map_err(|_| anyhow::anyhow!("Session registry is unavailable"))?;
            registry.retain(|_, value| value.strong_count() > 0);
            registry.insert(handle.clone(), Arc::downgrade(&access));
        }
        Ok(Arc::new(ManagedSession {
            channel: self.channel,
            connection_id: self.connection.id,
            server: self.server,
            account,
            handle,
            view: Mutex::new(view),
            credentials: tokio::sync::Mutex::new(credentials),
            access,
            remember: AtomicBool::new(remember),
            store: self.store,
            _lease: Mutex::new(Some(Arc::new(SessionLease {
                _connection: self.lease,
                _account: account_lease,
            }))),
            last_touch: Mutex::new(last_touch),
            failure: Mutex::new(None),
        }))
    }
}

struct SessionLease {
    _connection: Arc<ConnectionLease>,
    _account: Option<AccountLease>,
}

pub struct ManagedSession {
    pub channel: Channel,
    pub connection_id: Uuid,
    pub server: Uuid,
    account: Uuid,
    pub handle: String,
    view: Mutex<SessionView>,
    credentials: tokio::sync::Mutex<SessionCredentials>,
    access: Arc<RwLock<Access>>,
    remember: AtomicBool,
    store: Store,
    _lease: Mutex<Option<Arc<SessionLease>>>,
    last_touch: Mutex<Timestamp>,
    failure: Mutex<Option<String>>,
}
impl ManagedSession {
    pub fn view(&self) -> Result<SessionView> {
        Ok(self.view.lock().map_err(|_| {
            self.disconnect();
            anyhow::anyhow!("Session view is unavailable")
        })?.clone())
    }
    pub fn failure(&self) -> Option<String> {
        if self.view.is_poisoned() || self.last_touch.is_poisoned() || self.failure.is_poisoned() || self._lease.is_poisoned() {
            self.disconnect();
            return Some("Session state is unavailable; sign in again".into());
        }
        let active = {
            let Ok(mut access) = self.access.write() else {
                return Some("Session state is unavailable; sign in again".into());
            };
            if access
                .idle_deadline
                .is_some_and(|deadline| deadline <= now())
                || access.session_deadline <= now()
            {
                access.active = false;
            }
            access.active
        };
        self.failure.lock().map(|failure| failure.clone()).unwrap_or_else(|_| Some("Session state is unavailable; sign in again".into())).or_else(|| {
            (!active).then(|| "Session locked or ended; sign in again to resume your work".into())
        })
    }
    pub fn disconnect(&self) {
        self.access.write().unwrap_or_else(|poison| poison.into_inner()).active = false;
    }
    pub async fn close(&self) {
        self.disconnect();
        let _renewal = self.credentials.lock().await;
        self._lease.lock().unwrap_or_else(|poison| poison.into_inner()).take();
    }
    async fn persist(&self, generation: Uuid) -> Result<()> {
        let credentials = self.credentials.lock().await.clone();
        self.persist_credentials(credentials, generation).await
    }
    async fn persist_credentials(
        &self,
        credentials: SessionCredentials,
        generation: Uuid,
    ) -> Result<()> {
        if !self.remember.load(Ordering::Relaxed) {
            return Ok(());
        }
        if !credentials.persistent {
            self.forget_locked().await?;
            self.remember.store(false, Ordering::Relaxed);
            return Ok(());
        }
        let saved = RememberedSession {
            credentials,
            view: self.view()?,
        };
        let (id, server, account) = (self.connection_id, self.server, self.account);
        let store = self.store.clone();
        let lease = self
            ._lease
            .lock()
            .map_err(|_| anyhow::anyhow!("Session lease is unavailable"))?
            .clone()
            .context("Connection is closed")?;
        tokio::task::spawn_blocking(move || {
            // Keep interprocess ownership even if the awaiting task is cancelled.
            let _lease = lease;
            credentials::save(&store, id, server, account, generation, &saved)
        })
        .await??;
        Ok(())
    }
    pub async fn forget(&self) -> Result<()> {
        self.disconnect();
        // Invalidate before waiting: an older blocking write may still finish.
        self.store
            .invalidate_saved_session(self.connection_id, self.server, self.account)?;
        let _renewal = self.credentials.lock().await;
        self.forget_locked().await
    }
    async fn forget_locked(&self) -> Result<()> {
        self.store
            .invalidate_saved_session(self.connection_id, self.server, self.account)?;
        if !self.remember.load(Ordering::Relaxed) {
            return Ok(());
        }
        let (id, server, account) = (self.connection_id, self.server, self.account);
        let store = self.store.clone();
        let lease = self
            ._lease
            .lock()
            .map_err(|_| anyhow::anyhow!("Session lease is unavailable"))?
            .clone()
            .context("Connection is closed")?;
        tokio::task::spawn_blocking(move || {
            let _lease = lease;
            credentials::forget(&store, id, server, account)
        })
        .await??;
        Ok(())
    }
    pub async fn renew(&self, force: bool) -> Result<()> {
        self.renew_inner(force, false).await
    }
    /// Asks the server who it is without sending any credentials.
    pub async fn reachable(&self) -> Result<()> {
        let identity = AuthServiceClient::new(self.channel.clone())
            .get_server_identity(timed(GetServerIdentityRequest {}))
            .await?;
        ensure!(
            identity.get_ref().instance_id == self.server.to_string()
                && identity.get_ref().connection_management_version == 2,
            "Server identity or session protocol changed; sign in was stopped"
        );
        Ok(())
    }
    async fn renew_inner(&self, force: bool, restoring: bool) -> Result<()> {
        let mut current = self.credentials.lock().await;
        ensure!(
            if restoring {
                self.access.read().map_err(|_| anyhow::anyhow!("Session state is unavailable; sign in again"))?.active
            } else {
                self.failure().is_none()
            },
            "Session locked or ended; sign in again"
        );
        if !force && self.access.read().map_err(|_| anyhow::anyhow!("Session state is unavailable; sign in again"))?.expires > now() + SignedDuration::from_secs(60) {
            return Ok(());
        }
        let identity = AuthServiceClient::new(self.channel.clone())
            .get_server_identity(timed(GetServerIdentityRequest {}))
            .await?;
        if identity.get_ref().instance_id != self.server.to_string()
            || identity.get_ref().connection_management_version != 2
        {
            self.disconnect();
            self.store
                .invalidate_saved_session(self.connection_id, self.server, self.account)?;
            *self.failure.lock().map_err(|_| anyhow::anyhow!("Session state is unavailable; sign in again"))? =
                Some("Server identity or session protocol changed; sign in was stopped".into());
            anyhow::bail!("Server identity or session protocol changed; credentials were not sent");
        }
        let generation = if self.remember.load(Ordering::Relaxed) {
            match self
                .store
                .invalidate_saved_session(self.connection_id, self.server, self.account)
            {
                Ok(generation) => generation,
                Err(error) => {
                    self.disconnect();
                    *self.failure.lock().map_err(|_| anyhow::anyhow!("Session state is unavailable; sign in again"))? =
                        Some("Could not safely update saved session state; sign in again".into());
                    return Err(error);
                }
            }
        } else {
            Uuid::nil()
        };
        let mut attempt = RenewalAttempt {
            access: &self.access,
            failure: &self.failure,
            committed: false,
        };
        // A refresh is never retried: a lost response may already have consumed it.
        let result = ConnectionManagementClient::new(self.channel.clone())
            .refresh_session(timed(RefreshSessionRequest {
                session_id: current.session_id.clone(),
                refresh_token: current.refresh_token.clone(),
                server_id: self.server.to_string(),
            }))
            .await;
        let next = match result {
            Ok(response) => response.into_inner(),
            Err(error) => {
                self.disconnect();
                let _ = self.forget_locked().await;
                *self.failure.lock().map_err(|_| anyhow::anyhow!("Session state is unavailable; sign in again"))? = Some("Session renewal failed; sign in again. A renewal with an unknown outcome is not retried.".into());
                return Err(error.into());
            }
        };
        let deadlines = match validate_live_credentials(&next, self.server) {
            Ok(deadlines)
                if next.session_id == current.session_id
                    && next.refresh_token != current.refresh_token =>
            {
                deadlines
            }
            _ => {
                self.disconnect();
                let _ = self.forget_locked().await;
                *self.failure.lock().map_err(|_| anyhow::anyhow!("Session state is unavailable; sign in again"))? =
                    Some("Server returned an invalid session identity; sign in again".into());
                anyhow::bail!("Invalid renewed session identity");
            }
        };
        self.view.lock().map_err(|_| anyhow::anyhow!("Session view is unavailable"))?.requires_security_setup = next.requires_security_setup;
        if let Err(error) = self.persist_credentials(next.clone(), generation).await {
            self.disconnect();
            let _ = self.forget_locked().await;
            *self.failure.lock().map_err(|_| anyhow::anyhow!("Session state is unavailable; sign in again"))? =
                Some("Secure credential storage failed; sign in again".into());
            return Err(error);
        }
        {
            let mut access = self.access.write().map_err(|_| anyhow::anyhow!("Session state is unavailable; sign in again"))?;
            access.token = next.access_token.clone();
            access.expires = deadlines.access;
            access.idle_deadline = deadlines.idle;
            access.session_deadline = deadlines.session;
        }
        *self.last_touch.lock().map_err(|_| anyhow::anyhow!("Session state is unavailable; sign in again"))? = deadlines
            .idle
            .zip(next.idle_timeout_seconds)
            .map_or(now() - SignedDuration::from_secs(30), |(deadline, seconds)| {
                deadline - SignedDuration::from_secs(i64::from(seconds))
            });
        *current = next;
        attempt.committed = true;
        Ok(())
    }
    fn start(session: &Arc<Self>) {
        let weak = Arc::downgrade(session);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(15)).await;
                let Some(session) = weak.upgrade() else {
                    break;
                };
                let active = session.access.read().map(|access| access.active).unwrap_or(false);
                if !active {
                    break;
                }
                if session.renew(false).await.is_err() && !session.access.read().map(|access| access.active).unwrap_or(false) {
                    break;
                }
            }
        });
    }
    pub async fn list_sessions(&self, user_id: String) -> Result<Vec<DeviceSession>> {
        self.renew(false).await?;
        Ok(ConnectionManagementClient::new(self.channel.clone())
            .list_sessions(authenticated_request(
                Some(&self.handle),
                ListSessionsRequest { user_id },
            )?)
            .await?
            .into_inner()
            .sessions)
    }
    pub async fn revoke(&self, id: String) -> Result<()> {
        self.renew(false).await?;
        let _renewal = self.credentials.lock().await;
        let mut request = authenticated_request(
            Some(&self.handle),
            RevokeSessionRequest {
                session_id: id.clone(),
            },
        )?;
        request.set_timeout(Duration::from_secs(15));
        if id == self.view()?.session_id {
            self.store
                .invalidate_saved_session(self.connection_id, self.server, self.account)?;
            self.disconnect();
        }
        ConnectionManagementClient::new(self.channel.clone())
            .revoke_session(request)
            .await?;
        if id == self.view()?.session_id {
            self.disconnect();
            self.forget_locked().await?;
        }
        Ok(())
    }
    pub async fn revoke_all(&self) -> Result<()> {
        self.renew(false).await?;
        let _renewal = self.credentials.lock().await;
        let mut request = authenticated_request(Some(&self.handle), RevokeAllSessionsRequest {})?;
        request.set_timeout(Duration::from_secs(15));
        self.store
            .invalidate_saved_session(self.connection_id, self.server, self.account)?;
        self.disconnect();
        ConnectionManagementClient::new(self.channel.clone())
            .revoke_all_sessions(request)
            .await?;
        self.disconnect();
        self.forget_locked().await
    }
    // Ends the server session only; the local slot may belong to another client.
    async fn end_remote(&self) -> Result<()> {
        let mut request = authenticated_request(
            Some(&self.handle),
            common::proto::kompress::auth::LogoutRequest {},
        )?;
        self.disconnect();
        request.set_timeout(Duration::from_secs(15));
        AuthServiceClient::new(self.channel.clone())
            .logout(request)
            .await?;
        Ok(())
    }
    pub async fn logout(&self) -> Result<()> {
        let _renewal = self.credentials.lock().await;
        let invalidated = self
            .store
            .invalidate_saved_session(self.connection_id, self.server, self.account);
        let request = authenticated_request(
            Some(&self.handle),
            common::proto::kompress::auth::LogoutRequest {},
        );
        self.disconnect();
        let remote = async {
            let mut request = request?;
            request.set_timeout(Duration::from_secs(15));
            AuthServiceClient::new(self.channel.clone())
                .logout(request)
                .await?;
            Ok::<(), anyhow::Error>(())
        }
        .await;
        let local = self.forget_locked().await;
        if remote.is_err() && (invalidated.is_err() || local.is_err()) {
            anyhow::bail!(
                "Server sign-out was not confirmed and local credential cleanup was incomplete. Revoke this device from another session."
            );
        }
        remote.context("Local sign-in ended, but server revocation could not be confirmed. Revoke this device from another session.")?;
        invalidated?;
        local
    }
    pub async fn touch(&self) -> Result<()> {
        ensure!(self.failure().is_none(), "Session locked; sign in again");
        if now().duration_since(*self.last_touch.lock().map_err(|_| anyhow::anyhow!("Session state is unavailable; sign in again"))?) < SignedDuration::from_secs(30) {
            return Ok(());
        }
        self.renew(false).await?;
        let mut credentials = self.credentials.lock().await;
        if now().duration_since(*self.last_touch.lock().map_err(|_| anyhow::anyhow!("Session state is unavailable; sign in again"))?) < SignedDuration::from_secs(30) {
            return Ok(());
        }
        ensure!(self.failure().is_none(), "Session locked; sign in again");
        let started = now();
        let mut request = authenticated_request(Some(&self.handle), TouchSessionRequest {})?;
        request.set_timeout(Duration::from_secs(15));
        if let Err(error) = ConnectionManagementClient::new(self.channel.clone())
            .touch_session(request)
            .await
        {
            if error.code() == tonic::Code::Unauthenticated {
                self.disconnect();
            }
            return Err(error.into());
        }
        *self.last_touch.lock().map_err(|_| anyhow::anyhow!("Session state is unavailable; sign in again"))? = started;
        let idle_deadline = credentials
            .idle_timeout_seconds
            .map(|seconds| started + SignedDuration::from_secs(i64::from(seconds)));
        credentials.idle_expires_at = idle_deadline.map(|time| time.to_string());
        self.access.write().map_err(|_| anyhow::anyhow!("Session state is unavailable; sign in again"))?.idle_deadline = idle_deadline;
        Ok(())
    }
}

fn deadlines(credentials: &SessionCredentials) -> Result<Deadlines> {
    let parse = |value: &str| {
        value
            .parse::<Timestamp>()
            .context("Invalid session expiry; sign in again")
    };
    Ok(Deadlines {
        // A restored session has no access credential until its first renewal.
        access: if credentials.access_token.is_empty() {
            Timestamp::MIN
        } else {
            parse(&credentials.access_expires_at)?
        },
        idle: credentials.idle_expires_at.as_deref().map(parse).transpose()?,
        session: parse(&credentials.session_expires_at)?,
    })
}

fn validate_live_credentials(credentials: &SessionCredentials, server: Uuid) -> Result<Deadlines> {
    ensure!(
        credentials.server_id == server.to_string(),
        "Invalid session server identity"
    );
    ensure!(
        Uuid::parse_str(&credentials.session_id).is_ok_and(|id| !id.is_nil()),
        "Invalid session identity"
    );
    ensure!(
        !credentials.access_token.is_empty() && credentials.access_token.len() <= 8192,
        "Invalid access credential"
    );
    ensure!(
        credentials.refresh_token.len() == 64
            && credentials
                .refresh_token
                .bytes()
                .all(|b| b.is_ascii_hexdigit()),
        "Invalid refresh credential"
    );
    let deadlines = deadlines(credentials)?;
    ensure!(
        match (credentials.idle_timeout_seconds, deadlines.idle) {
            (None, None) => true,
            (Some(seconds), Some(deadline)) => seconds > 0 && deadline > now(),
            _ => false,
        },
        "Invalid session idle expiry"
    );
    ensure!(
        deadlines.access > now() && deadlines.access <= deadlines.session,
        "Invalid session expiry; check the device clock and sign in again"
    );
    Ok(deadlines)
}

fn timed<T>(message: T) -> Request<T> {
    let mut request = Request::new(message);
    request.set_timeout(Duration::from_secs(15));
    request
}
async fn connect_with_retry(endpoint: &str) -> Result<Channel> {
    let mut last = None;
    for attempt in 0..3 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_secs(attempt)).await;
        }
        match connect_channel(endpoint).await {
            Ok(channel) => return Ok(channel),
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("Connection failed")))
        .context("Server is unreachable. Check the address and network connection, then retry.")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_detection_adds_alongside_saved_servers_without_changing_startup() {
        let office = Connection::new("Office".into(), "https://office.example").unwrap();
        let mut registry = super::super::Registry {
            default_connection: Some(office.id),
            startup: super::super::Startup::Ask,
            connections: vec![office.clone()],
            ..Default::default()
        };
        let mut detected = Connection::new(
            "Local server".into(),
            crate::transport::DEFAULT_GRPC_ENDPOINT,
        )
        .unwrap();
        detected.server_id = Some(Uuid::new_v4());
        assert_eq!(
            save_detected_local(&mut registry, detected.clone())
                .unwrap()
                .id,
            detected.id
        );
        assert_eq!(registry.connections.len(), 2);
        assert_eq!(registry.default_connection, Some(office.id));
        assert_eq!(registry.startup, super::super::Startup::Ask);
        detected.id = Uuid::new_v4();
        detected.endpoint = "http://127.0.0.1:50051".into();
        assert_eq!(
            save_detected_local(&mut registry, detected).unwrap().id,
            registry.connections[1].id
        );
        assert_eq!(registry.connections.len(), 2);
    }
    #[test]
    fn local_detection_preserves_existing_managed_and_unverified_entries() {
        for managed in [false, true] {
            let mut saved =
                Connection::new("My local server".into(), "http://localhost:50051").unwrap();
            saved.managed = managed;
            saved.last_connected_at = Some(jiff::Timestamp::from_second(123).unwrap());
            let mut registry = super::super::Registry {
                connections: vec![saved.clone()],
                ..Default::default()
            };
            let mut detected = Connection::new(
                "Local server".into(),
                crate::transport::DEFAULT_GRPC_ENDPOINT,
            )
            .unwrap();
            detected.server_id = Some(Uuid::new_v4());
            let result = save_detected_local(&mut registry, detected).unwrap();
            assert_eq!(result.id, saved.id);
            assert_eq!(result.name, saved.name);
            assert_eq!(result.endpoint, saved.endpoint);
            assert_eq!(result.managed, managed);
            assert_eq!(
                result.last_connected_at,
                Some(jiff::Timestamp::from_second(123).unwrap())
            );
            assert_eq!(registry.connections[0].server_id, None);
            assert_eq!(registry.connections.len(), 1);
        }
    }
    #[test]
    fn local_detection_rejects_changed_identity_without_adding_a_duplicate() {
        let mut saved = Connection::new("Local".into(), "http://127.0.0.1:50051").unwrap();
        saved.server_id = Some(Uuid::new_v4());
        let mut registry = super::super::Registry {
            connections: vec![saved.clone()],
            ..Default::default()
        };
        let mut detected = Connection::new(
            "Local server".into(),
            crate::transport::DEFAULT_GRPC_ENDPOINT,
        )
        .unwrap();
        detected.server_id = Some(Uuid::new_v4());
        let error = save_detected_local(&mut registry, detected).unwrap_err();
        assert!(error.downcast_ref::<ServerIdentityChanged>().is_some());
        assert_eq!(registry.connections.len(), 1);
        assert_eq!(registry.connections[0].server_id, saved.server_id);
    }
    fn later(seconds: i64) -> Timestamp {
        now() + SignedDuration::from_secs(seconds)
    }
    #[test]
    fn disconnected_handles_cannot_be_reused() {
        let key = format!("test:{}", Uuid::new_v4());
        let access = Arc::new(RwLock::new(Access {
            token: "first".into(),
            expires: later(60),
            active: true,
            idle_deadline: Some(later(3600)),
            session_deadline: later(3600),
        }));
        ACCESS
            .get_or_init(Default::default)
            .lock()
            .unwrap()
            .insert(key.clone(), Arc::downgrade(&access));
        assert_eq!(resolve_access(&key).unwrap(), "first");
        access.write().unwrap().token = "renewed".into();
        assert_eq!(resolve_access(&key).unwrap(), "renewed");
        access.write().unwrap().expires = later(-1);
        let expired = resolve_access(&key).unwrap_err();
        assert_eq!(expired.downcast_ref::<tonic::Status>().unwrap().code(), tonic::Code::Unauthenticated);
        access.write().unwrap().expires = later(60);
        assert_eq!(resolve_access(&key).unwrap(), "renewed");
        access.write().unwrap().active = false;
        assert!(resolve_access(&key).is_err());
        drop(access);
        assert!(resolve_access(&key).is_err());
    }
    #[test]
    fn interrupted_renewal_disables_the_session_but_completed_renewal_does_not() {
        let access = RwLock::new(Access {
            token: "token".into(),
            expires: later(60),
            active: true,
            idle_deadline: Some(later(3600)),
            session_deadline: later(3600),
        });
        let failure = Mutex::new(None);
        {
            let _cancelled = RenewalAttempt {
                access: &access,
                failure: &failure,
                committed: false,
            };
        }
        assert!(!access.read().unwrap().active);
        assert!(failure.lock().unwrap().is_some());
        access.write().unwrap().active = true;
        *failure.lock().unwrap() = None;
        {
            let _completed = RenewalAttempt {
                access: &access,
                failure: &failure,
                committed: true,
            };
        }
        assert!(access.read().unwrap().active);
        assert!(failure.lock().unwrap().is_none());
    }
    #[test]
    fn interrupted_renewal_invalidates_even_when_locks_are_poisoned() {
        let access = RwLock::new(Access {
            token: "token".into(),
            expires: later(60),
            active: true,
            idle_deadline: Some(later(3600)),
            session_deadline: later(3600),
        });
        let failure = Mutex::new(None);
        let _ = std::panic::catch_unwind(|| {
            let _access = access.write().unwrap();
            let _failure = failure.lock().unwrap();
            panic!("poison session locks");
        });
        drop(RenewalAttempt { access: &access, failure: &failure, committed: false });
        let access = match access.read() {
            Ok(access) => access,
            Err(poison) => poison.into_inner(),
        };
        assert!(!access.active);
        assert!(failure.lock().unwrap_err().into_inner().is_some());
    }
    #[test]
    fn malformed_and_expired_live_responses_are_rejected() {
        let server = Uuid::new_v4();
        let mut credentials = SessionCredentials {
            session_id: Uuid::new_v4().to_string(),
            server_id: server.to_string(),
            access_token: "token".into(),
            refresh_token: "a".repeat(64),
            access_expires_at: later(60).to_string(),
            session_expires_at: later(3600).to_string(),
            idle_timeout_seconds: Some(1800),
            idle_expires_at: Some(later(1800).to_string()),
            ..Default::default()
        };
        assert!(validate_live_credentials(&credentials, server).is_ok());
        credentials.access_expires_at = later(3601).to_string();
        assert!(validate_live_credentials(&credentials, server).is_err());
        credentials.access_expires_at = later(-1).to_string();
        assert!(validate_live_credentials(&credentials, server).is_err());
        credentials.access_expires_at = "1700000000".into();
        assert!(validate_live_credentials(&credentials, server).is_err());
        credentials.access_expires_at = later(60).to_string();
        credentials.refresh_token.clear();
        assert!(validate_live_credentials(&credentials, server).is_err());
    }

    #[test]
    fn idle_and_absolute_expiry_block_an_unexpired_access_token() {
        let key = format!("managed-session:{}", Uuid::new_v4());
        let access = Arc::new(RwLock::new(Access {
            token: "valid".into(),
            expires: later(3600),
            active: true,
            idle_deadline: Some(later(-1)),
            session_deadline: later(3600),
        }));
        ACCESS
            .get_or_init(Default::default)
            .lock()
            .unwrap()
            .insert(key.clone(), Arc::downgrade(&access));
        assert!(resolve_access(&key).is_err());
        access.write().unwrap().idle_deadline = Some(later(1800));
        assert_eq!(resolve_access(&key).unwrap(), "valid");
        access.write().unwrap().session_deadline = later(-1);
        assert!(resolve_access(&key).is_err());
    }
}
