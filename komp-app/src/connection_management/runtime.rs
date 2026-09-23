use std::{collections::HashMap, sync::{Arc, Mutex, OnceLock, RwLock, Weak}, time::{Duration, SystemTime, UNIX_EPOCH}};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use tonic::{Request, transport::Channel};
use uuid::Uuid;
use common::proto::komp_ac::{auth::{LoginRequest, GetServerIdentityRequest, auth_service_client::AuthServiceClient}, connection_management::{*, connection_management_client::ConnectionManagementClient}};
use super::{Connection, Store, credentials::{self, RememberedSession}, store::ConnectionLease};
use crate::{auth::AuthClient, transport::{authenticated_request, connect_channel}};

#[derive(Clone, Serialize, Deserialize)]
pub struct SessionView {
    pub user_id: String,
    pub username: String,
    pub role: String,
    pub timezone: String,
    pub phone_country: String,
    pub server_id: String,
    pub session_id: String,
}
struct Access { token: String, expires: i64, active: bool }
static ACCESS: OnceLock<Mutex<HashMap<String, Weak<RwLock<Access>>>>> = OnceLock::new();

/// Resolves a session handle at the request boundary. Handles from a disconnected
/// context remain unusable even when another connection subsequently signs in.
pub fn resolve_access(token: &str) -> Result<String> {
    let registry = ACCESS.get_or_init(Default::default).lock().unwrap();
    match registry.get(token) {
        None => { ensure!(!token.starts_with("managed-session:"), "Session ended; sign in again"); Ok(token.to_owned()) },
        Some(access) => {
            let access = access.upgrade().context("Session ended; sign in again")?;
            let access = access.read().unwrap();
            ensure!(access.active && access.expires > now(), "Session expired or revoked; sign in again");
            Ok(access.token.clone())
        }
    }
}
pub fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64 }

pub struct VerifiedConnection {
    pub connection: Connection,
    pub channel: Channel,
    pub server: Uuid,
    store: Store,
    lease: ConnectionLease,
}
impl VerifiedConnection {
    pub async fn open(store: Store, id: Uuid) -> Result<Self> {
        let lease = store.lease(id)?;
        let connection = store.load()?.get(id)?.clone();
        let channel = connect_with_retry(&connection.endpoint).await?;
        let info = AuthServiceClient::new(channel.clone()).get_server_identity(timed(GetServerIdentityRequest {})).await?.into_inner();
        ensure!(info.connection_management_version == 1, "Server does not support this client's connection management protocol");
        let server = Uuid::parse_str(&info.instance_id).context("Server returned an invalid identity")?;
        connection.verify_identity(server)?;
        store.update(|registry| {
            let current = registry.connections.iter_mut().find(|c| c.id == id).context("Connection removed")?;
            ensure!(current.endpoint == connection.endpoint, "Connection changed while connecting");
            current.verify_identity(server)?;
            current.server_id = Some(server);
            current.last_connected_at = Some(now());
            Ok(())
        })?;
        Ok(Self { connection, channel, server, store, lease })
    }
    pub async fn login(self, username: String, password: String, kind: ClientKind, label: String, version: String, remember: bool) -> Result<Arc<ManagedSession>> {
        let response = AuthServiceClient::new(self.channel.clone()).login(timed(LoginRequest {
            identifier: username, password, client: Some(ClientInfo {
                installation_id: self.store.installation_id()?.to_string(), device_label: label, kind: kind as i32, version, remember,
            }),
        })).await?.into_inner();
        let credentials = response.session.context("Server did not issue a device session")?;
        let view = SessionView { user_id: response.user_id, username: response.username, role: response.role,
            timezone: response.timezone, phone_country: response.phone_country, server_id: credentials.server_id.clone(), session_id: credentials.session_id.clone() };
        let session = self.activate(credentials, view, remember)?;
        if let Err(error) = session.persist().await {
            let _ = session.logout().await;
            return Err(error.context("Sign-in could not be remembered; retry with Remember me disabled"));
        }
        ManagedSession::start(&session);
        Ok(session)
    }
    pub async fn restore(self) -> Result<Option<Arc<ManagedSession>>> {
        let id = self.connection.id;
        let server = self.server;
        let saved = tokio::task::spawn_blocking(move || credentials::load(id, server)).await??;
        let Some(saved) = saved else { return Ok(None); };
        ensure!(saved.view.server_id == server.to_string() && saved.credentials.server_id == server.to_string(), "Saved session belongs to another server");
        let session = self.activate(saved.credentials, saved.view, true)?;
        session.renew(true).await?;
        let mut auth = AuthClient::with_channel(session.channel.clone()).await?;
        let authorization = auth.get_authorization(&session.handle).await?;
        session.view.lock().unwrap().role = authorization.role;
        ManagedSession::start(&session);
        Ok(Some(session))
    }
    fn activate(self, credentials: SessionCredentials, view: SessionView, remember: bool) -> Result<Arc<ManagedSession>> {
        ensure!(credentials.server_id == self.server.to_string() && credentials.session_id == view.session_id && !credentials.refresh_token.is_empty(), "Invalid session response");
        let handle = format!("managed-session:{}", Uuid::new_v4());
        let access = Arc::new(RwLock::new(Access { token: credentials.access_token.clone(), expires: credentials.access_expires_at_unix_seconds, active: true }));
        {
            let mut registry = ACCESS.get_or_init(Default::default).lock().unwrap();
            registry.retain(|_, value| value.strong_count() > 0);
            registry.insert(handle.clone(), Arc::downgrade(&access));
        }
        Ok(Arc::new(ManagedSession { channel: self.channel, connection_id: self.connection.id, server: self.server, handle,
            view: Mutex::new(view), credentials: tokio::sync::Mutex::new(credentials), access, remember,
            _lease: Mutex::new(Some(self.lease)), last_touch: Mutex::new(0), failure: Mutex::new(None) }))
    }
}

pub struct ManagedSession {
    pub channel: Channel,
    pub connection_id: Uuid,
    pub server: Uuid,
    pub handle: String,
    view: Mutex<SessionView>,
    credentials: tokio::sync::Mutex<SessionCredentials>,
    access: Arc<RwLock<Access>>,
    remember: bool,
    _lease: Mutex<Option<ConnectionLease>>,
    last_touch: Mutex<i64>,
    failure: Mutex<Option<String>>,
}
impl ManagedSession {
    pub fn view(&self) -> SessionView { self.view.lock().unwrap().clone() }
    pub fn failure(&self) -> Option<String> { self.failure.lock().unwrap().clone() }
    pub fn disconnect(&self) { self.access.write().unwrap().active = false; }
    pub async fn close(&self) {
        self.disconnect();
        let _renewal = self.credentials.lock().await;
        self._lease.lock().unwrap().take();
    }
    async fn persist(&self) -> Result<()> {
        let credentials = self.credentials.lock().await.clone();
        self.persist_credentials(credentials).await
    }
    async fn persist_credentials(&self, credentials: SessionCredentials) -> Result<()> {
        if !self.remember { return Ok(()); }
        let saved = RememberedSession { credentials, view: self.view() };
        let (id, server) = (self.connection_id, self.server);
        tokio::task::spawn_blocking(move || credentials::save(id, server, &saved)).await??;
        Ok(())
    }
    pub async fn forget(&self) -> Result<()> {
        if !self.remember { return Ok(()); }
        let (id, server) = (self.connection_id, self.server);
        tokio::task::spawn_blocking(move || credentials::remove(id, server)).await??;
        Ok(())
    }
    pub async fn renew(&self, force: bool) -> Result<()> {
        let mut current = self.credentials.lock().await;
        ensure!(self.access.read().unwrap().active, "Session ended; sign in again");
        if !force && current.access_expires_at_unix_seconds > now() + 60 { return Ok(()); }
        // A refresh is never retried: a lost response may already have consumed it.
        let result = ConnectionManagementClient::new(self.channel.clone()).refresh_session(timed(RefreshSessionRequest {
            session_id: current.session_id.clone(), refresh_token: current.refresh_token.clone(), server_id: self.server.to_string(),
        })).await;
        let next = match result {
            Ok(response) => response.into_inner(),
            Err(error) => {
                self.disconnect();
                let _ = self.forget().await;
                *self.failure.lock().unwrap() = Some("Session renewal failed; sign in again. A renewal with an unknown outcome is not retried.".into());
                return Err(error.into());
            }
        };
        if next.session_id != current.session_id || next.server_id != self.server.to_string() {
            self.disconnect();
            let _ = self.forget().await;
            *self.failure.lock().unwrap() = Some("Server returned an invalid session identity; sign in again".into());
            anyhow::bail!("Invalid renewed session identity");
        }
        if let Err(error) = self.persist_credentials(next.clone()).await {
            self.disconnect();
            let _ = self.forget().await;
            *self.failure.lock().unwrap() = Some("Secure credential storage failed; sign in again".into());
            return Err(error);
        }
        { let mut access = self.access.write().unwrap(); access.token = next.access_token.clone(); access.expires = next.access_expires_at_unix_seconds; }
        *current = next;
        Ok(())
    }
    fn start(session: &Arc<Self>) {
        let weak = Arc::downgrade(session);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(15)).await;
                let Some(session) = weak.upgrade() else { break; };
                let active = session.access.read().unwrap().active;
                if !active || session.renew(false).await.is_err() { break; }
            }
        });
    }
    pub async fn list_sessions(&self, user_id: String) -> Result<Vec<DeviceSession>> {
        self.renew(false).await?;
        Ok(ConnectionManagementClient::new(self.channel.clone()).list_sessions(authenticated_request(Some(&self.handle), ListSessionsRequest { user_id })?).await?.into_inner().sessions)
    }
    pub async fn revoke(&self, id: String) -> Result<()> {
        self.renew(false).await?;
        let _renewal = self.credentials.lock().await;
        ConnectionManagementClient::new(self.channel.clone()).revoke_session(authenticated_request(Some(&self.handle), RevokeSessionRequest { session_id: id.clone() })?).await?;
        if id == self.view().session_id { self.disconnect(); self.forget().await?; }
        Ok(())
    }
    pub async fn revoke_all(&self) -> Result<()> {
        self.renew(false).await?;
        let _renewal = self.credentials.lock().await;
        ConnectionManagementClient::new(self.channel.clone()).revoke_all_sessions(authenticated_request(Some(&self.handle), RevokeAllSessionsRequest {})?).await?;
        self.disconnect(); self.forget().await
    }
    pub async fn logout(&self) -> Result<()> {
        let _renewal = self.credentials.lock().await;
        let remote = async { let mut auth = AuthClient::with_channel(self.channel.clone()).await?; auth.logout(&self.handle).await }.await;
        self.disconnect();
        let local = self.forget().await;
        remote.context("Local sign-in ended, but server revocation could not be confirmed. Revoke this device from another session.")?;
        local
    }
    pub async fn touch(&self) -> Result<()> {
        { let mut last = self.last_touch.lock().unwrap(); if now() - *last < 60 { return Ok(()); } *last = now(); }
        self.renew(false).await?;
        ConnectionManagementClient::new(self.channel.clone()).touch_session(authenticated_request(Some(&self.handle), TouchSessionRequest {})?).await?;
        Ok(())
    }
}

fn timed<T>(message: T) -> Request<T> {
    let mut request = Request::new(message);
    request.set_timeout(Duration::from_secs(15));
    request
}
async fn connect_with_retry(endpoint: &str) -> Result<Channel> {
    let mut last = None;
    for attempt in 0..3 {
        if attempt > 0 { tokio::time::sleep(Duration::from_secs(attempt)).await; }
        match connect_channel(endpoint).await { Ok(channel) => return Ok(channel), Err(error) => last = Some(error) }
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("Connection failed"))).context("Server is unreachable. Check the address and network or NetBird connection, then retry.")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disconnected_handles_cannot_be_reused() {
        let key = format!("test:{}", Uuid::new_v4());
        let access = Arc::new(RwLock::new(Access { token: "first".into(), expires: now() + 60, active: true }));
        ACCESS.get_or_init(Default::default).lock().unwrap().insert(key.clone(), Arc::downgrade(&access));
        assert_eq!(resolve_access(&key).unwrap(), "first");
        access.write().unwrap().token = "renewed".into();
        assert_eq!(resolve_access(&key).unwrap(), "renewed");
        access.write().unwrap().active = false;
        assert!(resolve_access(&key).is_err());
        drop(access);
        assert!(resolve_access(&key).is_err());
    }
}
