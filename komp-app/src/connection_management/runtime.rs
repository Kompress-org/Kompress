use std::{collections::HashMap, sync::{Arc, Mutex, OnceLock, RwLock, Weak}, time::{Duration, SystemTime, UNIX_EPOCH}};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use tonic::{Request, transport::Channel};
use uuid::Uuid;
use common::proto::komp_ac::{auth::{LoginRequest, GetServerIdentityRequest, auth_service_client::AuthServiceClient}, connection_management::{*, connection_management_client::ConnectionManagementClient}};
use super::{Connection, Store, credentials::{self, RememberedSession}, store::ConnectionLease};
use crate::{auth::AuthClient, transport::{authenticated_request, connect_channel}};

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
}
struct Access { token: String, expires: i64, active: bool, idle_deadline: i64, session_deadline: i64 }
// Dropping an in-flight renewal has an unknown server outcome. Even cancellation
// must stop this process from retrying the previous refresh credential.
struct RenewalAttempt<'a> { access: &'a RwLock<Access>, failure: &'a Mutex<Option<String>>, committed: bool }
impl Drop for RenewalAttempt<'_> {
    fn drop(&mut self) {
        if !self.committed {
            self.access.write().unwrap().active = false;
            let mut failure = self.failure.lock().unwrap();
            if failure.is_none() { *failure = Some("Session renewal was interrupted; sign in again".into()); }
        }
    }
}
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
            ensure!(access.active && access.expires > now() && access.idle_deadline > now() && access.session_deadline > now(), "Session expired or revoked; sign in again");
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
    lease: Arc<ConnectionLease>,
    identifier: String,
}
pub enum LoginAttempt {
    Complete(Arc<ManagedSession>),
    SecondFactor(PendingLogin),
}
pub struct PendingLogin {
    connection: Option<VerifiedConnection>,
    challenge: common::proto::komp_ac::auth::SecondFactorChallenge,
    remember: bool,
    generation: Uuid,
}
impl PendingLogin {
    pub fn challenge(&self) -> &common::proto::komp_ac::auth::SecondFactorChallenge { &self.challenge }
    pub async fn complete(&mut self, proof: common::proto::komp_ac::auth::SecondFactorProof) -> Result<Arc<ManagedSession>> {
        use common::proto::komp_ac::auth::{CompleteSecondFactorRequest, two_factor_auth_client::TwoFactorAuthClient};
        let connection = self.connection.as_ref().context("Verification has already completed")?;
        let response = TwoFactorAuthClient::new(connection.channel.clone()).complete_login(timed(CompleteSecondFactorRequest {
            token: self.challenge.token.clone(), proof: Some(proof),
        })).await?.into_inner();
        self.connection.take().context("Verification has already completed")?.finish_login(common::proto::komp_ac::auth::LoginResponse {
            session: response.session, user_id: response.user_id, username: response.username, role: response.role,
            timezone: response.timezone, phone_country: response.phone_country, ..Default::default()
        }, self.remember, self.generation).await
    }
    pub async fn cancel(&self) -> Result<()> {
        use common::proto::komp_ac::auth::{CancelSecondFactorRequest, two_factor_auth_client::TwoFactorAuthClient};
        if let Some(connection) = &self.connection {
            TwoFactorAuthClient::new(connection.channel.clone()).cancel_login(timed(CancelSecondFactorRequest { token: self.challenge.token.clone() })).await?;
        }
        Ok(())
    }
}
impl VerifiedConnection {
    pub async fn open(store: Store, id: Uuid) -> Result<Self> {
        let lease = Arc::new(store.lease(id)?);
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
        Ok(Self { connection, channel, server, store, lease, identifier: String::new() })
    }
    pub async fn login(mut self, username: String, password: String, kind: ClientKind, label: String, version: String, remember: bool) -> Result<LoginAttempt> {
        // Explicit sign-in replaces any previous remembered account, including
        // when the replacement is session-only or the new login fails.
        self.identifier = username.clone();
        let trusted_device_token = if remember { super::trusted_device::load(self.connection.id, self.server, username.clone()).await? } else { String::new() };
        let generation = self.store.invalidate_saved_session(self.connection.id, self.server)?;
        let response = AuthServiceClient::new(self.channel.clone()).login(timed(LoginRequest {
            identifier: username, password, client: Some(ClientInfo {
                installation_id: self.store.installation_id()?.to_string(), device_label: label, kind: kind as i32, version, remember, trusted_device_token,
            }),
        })).await?.into_inner();
        self.accept_login(response, remember, generation).await
    }
    pub async fn ssh_login(mut self, username: String, fingerprint: String, agent: crate::ssh_auth::AgentOptions,
        kind: ClientKind, label: String, version: String, remember: bool) -> Result<LoginAttempt> {
        self.identifier = username.clone();
        let trusted_device_token = if remember { super::trusted_device::load(self.connection.id, self.server, username.clone()).await? } else { String::new() };
        let generation = self.store.invalidate_saved_session(self.connection.id, self.server)?;
        let response = crate::ssh_auth::login(self.channel.clone(), self.server, username, ClientInfo {
            installation_id: self.store.installation_id()?.to_string(), device_label: label, kind: kind as i32, version, remember, trusted_device_token,
        }, &agent, &fingerprint).await?;
        self.accept_login(common::proto::komp_ac::auth::LoginResponse {
            session: response.session, user_id: response.user_id, username: response.username, role: response.role,
            timezone: response.timezone, phone_country: response.phone_country, second_factor: response.second_factor, ..Default::default()
        }, remember, generation).await
    }
    async fn accept_login(self, response: common::proto::komp_ac::auth::LoginResponse, remember: bool, generation: Uuid) -> Result<LoginAttempt> {
        if let Some(challenge) = response.second_factor {
            ensure!(response.session.is_none() && response.access_token.is_empty() && !challenge.token.is_empty(), "Invalid second-factor challenge");
            return Ok(LoginAttempt::SecondFactor(PendingLogin { connection: Some(self), challenge, remember, generation }));
        }
        Ok(LoginAttempt::Complete(self.finish_login(response, remember, generation).await?))
    }
    async fn finish_login(self, response: common::proto::komp_ac::auth::LoginResponse, remember: bool, generation: Uuid) -> Result<Arc<ManagedSession>> {
        let mut credentials = response.session.context("Server did not issue a device session")?;
        validate_live_credentials(&credentials, self.server)?;
        if !credentials.trusted_device_token.is_empty() {
            if let Err(error) = super::trusted_device::save(self.connection.id, self.server, self.identifier.clone(), credentials.trusted_device_token.clone(), credentials.trusted_device_expires_at_unix_seconds).await {
                if let Ok(mut auth) = AuthClient::with_channel(self.channel.clone()).await { let _ = auth.logout(&credentials.access_token).await; }
                return Err(error.context("Device could not be remembered; retry with Remember this device disabled"));
            }
            credentials.trusted_device_token.clear();
        }
        let view = SessionView { user_id: response.user_id, username: response.username, role: response.role,
            timezone: response.timezone, phone_country: response.phone_country, server_id: credentials.server_id.clone(), session_id: credentials.session_id.clone() };
        let session = self.activate(credentials, view, remember)?;
        if let Err(error) = session.persist(generation).await {
            let _ = session.logout().await;
            return Err(error.context("Sign-in could not be remembered; retry with Remember me disabled"));
        }
        ManagedSession::start(&session);
        Ok(session)
    }
    pub async fn restore(self) -> Result<Option<Arc<ManagedSession>>> {
        let id = self.connection.id;
        let server = self.server;
        let store = self.store.clone();
        let lease = self.lease.clone();
        let saved = tokio::task::spawn_blocking(move || {
            let _lease = lease;
            credentials::load(&store, id, server)
        }).await??;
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
        let last_touch = credentials.idle_expires_at_unix_seconds - i64::from(credentials.idle_timeout_seconds);
        let access = Arc::new(RwLock::new(Access { token: credentials.access_token.clone(), expires: credentials.access_expires_at_unix_seconds, active: true, idle_deadline: credentials.idle_expires_at_unix_seconds, session_deadline: credentials.session_expires_at_unix_seconds }));
        {
            let mut registry = ACCESS.get_or_init(Default::default).lock().unwrap();
            registry.retain(|_, value| value.strong_count() > 0);
            registry.insert(handle.clone(), Arc::downgrade(&access));
        }
        Ok(Arc::new(ManagedSession { channel: self.channel, connection_id: self.connection.id, server: self.server, handle,
            view: Mutex::new(view), credentials: tokio::sync::Mutex::new(credentials), access, remember,
            store: self.store, _lease: Mutex::new(Some(self.lease)), last_touch: Mutex::new(last_touch), failure: Mutex::new(None) }))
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
    store: Store,
    _lease: Mutex<Option<Arc<ConnectionLease>>>,
    last_touch: Mutex<i64>,
    failure: Mutex<Option<String>>,
}
impl ManagedSession {
    pub fn view(&self) -> SessionView { self.view.lock().unwrap().clone() }
    pub fn failure(&self) -> Option<String> {
        let active = {
            let mut access = self.access.write().unwrap();
            if access.idle_deadline <= now() || access.session_deadline <= now() { access.active = false; }
            access.active
        };
        self.failure.lock().unwrap().clone().or_else(|| (!active).then(|| "Session locked or ended; sign in again to resume your work".into()))
    }
    pub fn disconnect(&self) { self.access.write().unwrap().active = false; }
    pub async fn close(&self) {
        self.disconnect();
        let _renewal = self.credentials.lock().await;
        self._lease.lock().unwrap().take();
    }
    async fn persist(&self, generation: Uuid) -> Result<()> {
        let credentials = self.credentials.lock().await.clone();
        self.persist_credentials(credentials, generation).await
    }
    async fn persist_credentials(&self, credentials: SessionCredentials, generation: Uuid) -> Result<()> {
        if !self.remember { return Ok(()); }
        let saved = RememberedSession { credentials, view: self.view() };
        let (id, server) = (self.connection_id, self.server);
        let store = self.store.clone();
        let lease = self._lease.lock().unwrap().clone().context("Connection is closed")?;
        tokio::task::spawn_blocking(move || {
            // Keep interprocess ownership even if the awaiting task is cancelled.
            let _lease = lease;
            credentials::save(&store, id, server, generation, &saved)
        }).await??;
        Ok(())
    }
    pub async fn forget(&self) -> Result<()> {
        self.disconnect();
        // Invalidate before waiting: an older blocking write may still finish.
        self.store.invalidate_saved_session(self.connection_id, self.server)?;
        let _renewal = self.credentials.lock().await;
        self.forget_locked().await
    }
    async fn forget_locked(&self) -> Result<()> {
        self.store.invalidate_saved_session(self.connection_id, self.server)?;
        if !self.remember { return Ok(()); }
        let (id, server) = (self.connection_id, self.server);
        let store = self.store.clone();
        let lease = self._lease.lock().unwrap().clone().context("Connection is closed")?;
        tokio::task::spawn_blocking(move || {
            let _lease = lease;
            credentials::forget(&store, id, server)
        }).await??;
        Ok(())
    }
    pub async fn renew(&self, force: bool) -> Result<()> {
        let mut current = self.credentials.lock().await;
        ensure!(self.failure().is_none(), "Session locked or ended; sign in again");
        if !force && current.access_expires_at_unix_seconds > now() + 60 { return Ok(()); }
        let identity = AuthServiceClient::new(self.channel.clone()).get_server_identity(timed(GetServerIdentityRequest {})).await?;
        if identity.get_ref().instance_id != self.server.to_string() || identity.get_ref().connection_management_version != 1 {
            self.disconnect();
            self.store.invalidate_saved_session(self.connection_id, self.server)?;
            *self.failure.lock().unwrap() = Some("Server identity or session protocol changed; sign in was stopped".into());
            anyhow::bail!("Server identity or session protocol changed; credentials were not sent");
        }
        let generation = if self.remember {
            match self.store.invalidate_saved_session(self.connection_id, self.server) {
                Ok(generation) => generation,
                Err(error) => {
                    self.disconnect();
                    *self.failure.lock().unwrap() = Some("Could not safely update saved session state; sign in again".into());
                    return Err(error);
                }
            }
        } else { Uuid::nil() };
        let mut attempt = RenewalAttempt { access: &self.access, failure: &self.failure, committed: false };
        // A refresh is never retried: a lost response may already have consumed it.
        let result = ConnectionManagementClient::new(self.channel.clone()).refresh_session(timed(RefreshSessionRequest {
            session_id: current.session_id.clone(), refresh_token: current.refresh_token.clone(), server_id: self.server.to_string(),
        })).await;
        let next = match result {
            Ok(response) => response.into_inner(),
            Err(error) => {
                self.disconnect();
                let _ = self.forget_locked().await;
                *self.failure.lock().unwrap() = Some("Session renewal failed; sign in again. A renewal with an unknown outcome is not retried.".into());
                return Err(error.into());
            }
        };
        if next.session_id != current.session_id
            || next.session_expires_at_unix_seconds > current.session_expires_at_unix_seconds
            || next.refresh_token == current.refresh_token
            || validate_live_credentials(&next, self.server).is_err() {
            self.disconnect();
            let _ = self.forget_locked().await;
            *self.failure.lock().unwrap() = Some("Server returned an invalid session identity; sign in again".into());
            anyhow::bail!("Invalid renewed session identity");
        }
        if let Err(error) = self.persist_credentials(next.clone(), generation).await {
            self.disconnect();
            let _ = self.forget_locked().await;
            *self.failure.lock().unwrap() = Some("Secure credential storage failed; sign in again".into());
            return Err(error);
        }
        { let mut access = self.access.write().unwrap(); access.token = next.access_token.clone(); access.expires = next.access_expires_at_unix_seconds; access.idle_deadline = next.idle_expires_at_unix_seconds.min(access.idle_deadline); access.session_deadline = next.session_expires_at_unix_seconds; }
        *self.last_touch.lock().unwrap() = next.idle_expires_at_unix_seconds - i64::from(next.idle_timeout_seconds);
        *current = next;
        attempt.committed = true;
        Ok(())
    }
    fn start(session: &Arc<Self>) {
        let weak = Arc::downgrade(session);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(15)).await;
                let Some(session) = weak.upgrade() else { break; };
                let active = session.access.read().unwrap().active;
                if !active { break; }
                if session.renew(false).await.is_err() && !session.access.read().unwrap().active { break; }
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
        let mut request = authenticated_request(Some(&self.handle), RevokeSessionRequest { session_id: id.clone() })?;
        request.set_timeout(Duration::from_secs(15));
        if id == self.view().session_id {
            self.store.invalidate_saved_session(self.connection_id, self.server)?;
            self.disconnect();
        }
        ConnectionManagementClient::new(self.channel.clone()).revoke_session(request).await?;
        if id == self.view().session_id { self.disconnect(); self.forget_locked().await?; }
        Ok(())
    }
    pub async fn revoke_all(&self) -> Result<()> {
        self.renew(false).await?;
        let _renewal = self.credentials.lock().await;
        let mut request = authenticated_request(Some(&self.handle), RevokeAllSessionsRequest {})?;
        request.set_timeout(Duration::from_secs(15));
        self.store.invalidate_saved_session(self.connection_id, self.server)?;
        self.disconnect();
        ConnectionManagementClient::new(self.channel.clone()).revoke_all_sessions(request).await?;
        self.disconnect(); self.forget_locked().await
    }
    pub async fn logout(&self) -> Result<()> {
        let _renewal = self.credentials.lock().await;
        let invalidated = self.store.invalidate_saved_session(self.connection_id, self.server);
        let request = authenticated_request(Some(&self.handle), common::proto::komp_ac::auth::LogoutRequest {});
        self.disconnect();
        let remote = async {
            let mut request = request?;
            request.set_timeout(Duration::from_secs(15));
            AuthServiceClient::new(self.channel.clone()).logout(request).await?;
            Ok::<(), anyhow::Error>(())
        }.await;
        let local = self.forget_locked().await;
        if remote.is_err() && (invalidated.is_err() || local.is_err()) {
            anyhow::bail!("Server sign-out was not confirmed and local credential cleanup was incomplete. Revoke this device from another session.");
        }
        remote.context("Local sign-in ended, but server revocation could not be confirmed. Revoke this device from another session.")?;
        invalidated?;
        local
    }
    pub async fn touch(&self) -> Result<()> {
        ensure!(self.failure().is_none(), "Session locked; sign in again");
        if now() - *self.last_touch.lock().unwrap() < 30 { return Ok(()); }
        self.renew(false).await?;
        let mut credentials = self.credentials.lock().await;
        if now() - *self.last_touch.lock().unwrap() < 30 { return Ok(()); }
        ensure!(self.failure().is_none(), "Session locked; sign in again");
        let started = now();
        let mut request = authenticated_request(Some(&self.handle), TouchSessionRequest {})?;
        request.set_timeout(Duration::from_secs(15));
        if let Err(error) = ConnectionManagementClient::new(self.channel.clone()).touch_session(request).await {
            if error.code() == tonic::Code::Unauthenticated { self.disconnect(); }
            return Err(error.into());
        }
        *self.last_touch.lock().unwrap() = started;
        credentials.idle_expires_at_unix_seconds = started + i64::from(credentials.idle_timeout_seconds);
        self.access.write().unwrap().idle_deadline = credentials.idle_expires_at_unix_seconds;
        Ok(())
    }
}

fn validate_live_credentials(credentials: &SessionCredentials, server: Uuid) -> Result<()> {
    ensure!(credentials.server_id == server.to_string(), "Invalid session server identity");
    ensure!(Uuid::parse_str(&credentials.session_id).is_ok_and(|id| !id.is_nil()), "Invalid session identity");
    ensure!(!credentials.access_token.is_empty() && credentials.access_token.len() <= 8192, "Invalid access credential");
    ensure!(credentials.refresh_token.len() == 64 && credentials.refresh_token.bytes().all(|b| b.is_ascii_hexdigit()), "Invalid refresh credential");
    ensure!((60..=86400).contains(&credentials.idle_timeout_seconds) && credentials.idle_expires_at_unix_seconds > now(), "Invalid session idle expiry");
    ensure!(credentials.access_expires_at_unix_seconds > now()
        && credentials.access_expires_at_unix_seconds <= credentials.session_expires_at_unix_seconds,
        "Invalid session expiry; check the device clock and sign in again");
    Ok(())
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
        let access = Arc::new(RwLock::new(Access { token: "first".into(), expires: now() + 60, active: true, idle_deadline: now() + 3600, session_deadline: now() + 3600 }));
        ACCESS.get_or_init(Default::default).lock().unwrap().insert(key.clone(), Arc::downgrade(&access));
        assert_eq!(resolve_access(&key).unwrap(), "first");
        access.write().unwrap().token = "renewed".into();
        assert_eq!(resolve_access(&key).unwrap(), "renewed");
        access.write().unwrap().active = false;
        assert!(resolve_access(&key).is_err());
        drop(access);
        assert!(resolve_access(&key).is_err());
    }
    #[test]
    fn interrupted_renewal_disables_the_session_but_completed_renewal_does_not() {
        let access = RwLock::new(Access { token: "token".into(), expires: now() + 60, active: true, idle_deadline: now() + 3600, session_deadline: now() + 3600 });
        let failure = Mutex::new(None);
        {
            let _cancelled = RenewalAttempt { access: &access, failure: &failure, committed: false };
        }
        assert!(!access.read().unwrap().active);
        assert!(failure.lock().unwrap().is_some());
        access.write().unwrap().active = true;
        *failure.lock().unwrap() = None;
        {
            let _completed = RenewalAttempt { access: &access, failure: &failure, committed: true };
        }
        assert!(access.read().unwrap().active);
        assert!(failure.lock().unwrap().is_none());
    }
    #[test]
    fn malformed_and_expired_live_responses_are_rejected() {
        let server = Uuid::new_v4();
        let mut credentials = SessionCredentials { session_id: Uuid::new_v4().to_string(), server_id: server.to_string(),
            access_token: "token".into(), refresh_token: "a".repeat(64), access_expires_at_unix_seconds: now() + 60,
            session_expires_at_unix_seconds: now() + 3600, idle_timeout_seconds: 1800, idle_expires_at_unix_seconds: now() + 1800, ..Default::default() };
        assert!(validate_live_credentials(&credentials, server).is_ok());
        credentials.access_expires_at_unix_seconds = credentials.session_expires_at_unix_seconds + 1;
        assert!(validate_live_credentials(&credentials, server).is_err());
        credentials.access_expires_at_unix_seconds = 0;
        assert!(validate_live_credentials(&credentials, server).is_err());
        credentials.access_expires_at_unix_seconds = now() + 60;
        credentials.refresh_token.clear();
        assert!(validate_live_credentials(&credentials, server).is_err());
    }

    #[test]
    fn idle_and_absolute_expiry_block_an_unexpired_access_token() {
        let key = format!("managed-session:{}", Uuid::new_v4());
        let access = Arc::new(RwLock::new(Access { token: "valid".into(), expires: now() + 3600,
            active: true, idle_deadline: now() - 1, session_deadline: now() + 3600 }));
        ACCESS.get_or_init(Default::default).lock().unwrap().insert(key.clone(), Arc::downgrade(&access));
        assert!(resolve_access(&key).is_err());
        access.write().unwrap().idle_deadline = now() + 1800;
        assert_eq!(resolve_access(&key).unwrap(), "valid");
        access.write().unwrap().session_deadline = now() - 1;
        assert!(resolve_access(&key).is_err());
    }

}
