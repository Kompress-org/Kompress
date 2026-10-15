use crate::AppState;
use axum::{
    Form, Router,
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use common::proto::komp_ac::connection_management::{
    connection_management_client::ConnectionManagementClient, *,
};
use jiff::{SignedDuration, Timestamp};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock, RwLock},
};
use uuid::Uuid;

struct BrowserSession {
    credentials: tokio::sync::Mutex<SessionCredentials>,
    access: RwLock<String>,
    expires: Timestamp,
}
static SESSIONS: OnceLock<Mutex<HashMap<String, Arc<BrowserSession>>>> = OnceLock::new();
fn sessions() -> &'static Mutex<HashMap<String, Arc<BrowserSession>>> {
    SESSIONS.get_or_init(Default::default)
}
fn now() -> Timestamp {
    Timestamp::now()
}
fn lookup(key: &str) -> Option<Arc<BrowserSession>> {
    let mut sessions = sessions().lock().unwrap();
    sessions.retain(|_, session| session.expires > now());
    sessions.get(key).cloned()
}
pub(crate) fn access(key: &str) -> Option<String> {
    Some(lookup(key)?.access.read().unwrap().clone())
}
pub(crate) fn create(credentials: SessionCredentials) -> Result<(String, i64), &'static str> {
    let mut sessions = sessions().lock().unwrap();
    sessions.retain(|_, session| session.expires > now());
    if sessions.len() >= 10_000 {
        return Err("Web session capacity reached; try again later");
    }
    let key = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let expires = credentials
        .session_expires_at
        .parse::<Timestamp>()
        .map_err(|_| "Server returned an invalid session expiry")?;
    let access = RwLock::new(credentials.access_token.clone());
    sessions.insert(
        key.clone(),
        Arc::new(BrowserSession {
            access,
            expires,
            credentials: tokio::sync::Mutex::new(credentials),
        }),
    );
    Ok((key, expires.duration_since(now()).as_secs().max(0)))
}
pub(crate) fn cookie(key: &str, lifetime: i64) -> String {
    let secure = if std::env::var("WEB_SESSION_SECURE").as_deref() == Ok("false") {
        ""
    } else {
        "; Secure"
    };
    format!("analytics_token={key}; Path=/; HttpOnly; SameSite=Strict; Max-Age={lifetime}{secure}")
}
fn expired() -> Response {
    let mut response = Redirect::to("/login").into_response();
    response
        .headers_mut()
        .insert("hx-redirect", HeaderValue::from_static("/login"));
    if let Ok(cookie) = HeaderValue::try_from(cookie("", 0)) {
        response.headers_mut().insert(header::SET_COOKIE, cookie);
    }
    response
}
pub(crate) async fn middleware(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let Some(key) =
        crate::cookie_value(request.headers(), crate::ui::SESSION_COOKIE).map(str::to_owned)
    else {
        return next.run(request).await;
    };
    let Some(session) = lookup(&key) else {
        if request.uri().path() == "/login" || request.uri().path() == "/register" {
            return next.run(request).await;
        }
        return expired();
    };
    let mut credentials = session.credentials.lock().await;
    if !credentials
        .access_expires_at
        .parse::<Timestamp>()
        .is_ok_and(|expires| expires > now() + SignedDuration::from_secs(60))
    {
        let mut auth = state.auth.clone();
        let identity = auth
            .get_server_identity(tonic::Request::new(
                crate::auth::GetServerIdentityRequest {},
            ))
            .await;
        if !identity.is_ok_and(|info| {
            info.get_ref().instance_id == credentials.server_id
                && info.get_ref().connection_management_version == 2
        }) {
            sessions().lock().unwrap().remove(&key);
            return expired();
        }
        let refreshed = ConnectionManagementClient::new(state.channel.clone())
            .refresh_session(tonic::Request::new(RefreshSessionRequest {
                session_id: credentials.session_id.clone(),
                server_id: credentials.server_id.clone(),
                refresh_token: credentials.refresh_token.clone(),
            }))
            .await;
        match refreshed {
            Ok(response) => {
                *credentials = response.into_inner();
                *session.access.write().unwrap() = credentials.access_token.clone();
            }
            Err(_) => {
                sessions().lock().unwrap().remove(&key);
                return expired();
            }
        }
    }
    drop(credentials);
    if request.method() == axum::http::Method::POST
        && crate::services::reject_cross_site(request.headers()).is_none()
    {
        if let Ok(touch) =
            crate::services::authenticated_request(request.headers(), TouchSessionRequest {})
        {
            let _ = ConnectionManagementClient::new(state.channel.clone())
                .touch_session(touch)
                .await;
        }
    }
    next.run(request).await
}
pub(crate) async fn logout(state: AppState, headers: &HeaderMap) -> Response {
    let remote =
        match crate::services::authenticated_request(headers, crate::auth::LogoutRequest {}) {
            Ok(request) => state.auth.clone().logout(request).await.map(|_| ()),
            Err(_) => Ok(()),
        };
    if let Some(key) = crate::cookie_value(headers, crate::ui::SESSION_COOKIE) {
        sessions().lock().unwrap().remove(key);
    }
    if remote.is_err() {
        let mut response = (StatusCode::BAD_GATEWAY, "Local sign-in ended. Server revocation could not be confirmed; revoke this device from another session.").into_response();
        if let Ok(cookie) = HeaderValue::try_from(cookie("", 0)) {
            response.headers_mut().insert(header::SET_COOKIE, cookie);
        }
        return response;
    }
    expired()
}
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/devices", get(devices))
        .route("/devices/revoke", post(revoke))
        .route("/devices/revoke-all", post(revoke_all))
}
async fn devices(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Ok(request) = crate::services::authenticated_request(
        &headers,
        ListSessionsRequest {
            user_id: String::new(),
        },
    ) else {
        return expired();
    };
    match ConnectionManagementClient::new(state.channel)
        .list_sessions(request)
        .await
    {
        Ok(response) => {
            let mut html = String::from(
                "<!doctype html><html><head><title>Signed-in devices</title></head><body><main><h1>Signed-in devices</h1><a href='/'>Back</a><ul>",
            );
            for s in response.into_inner().sessions {
                html.push_str(&format!("<li>{}{} — {} <form method='post' action='/devices/revoke'><input type='hidden' name='id' value='{}'><button {}>Revoke session</button></form></li>", escape(&s.device_label), if s.current { " (this device)" } else { "" }, if s.revoked { "Ended" } else { "Active" }, escape(&s.id), if s.revoked { "disabled" } else { "" }));
            }
            html.push_str("</ul><form method='post' action='/devices/revoke-all'><label><input required type='checkbox'>Sign out all my devices, including this browser</label><button>Sign out all</button></form></main></body></html>");
            Html(html).into_response()
        }
        Err(_) => (StatusCode::BAD_GATEWAY, "Could not load devices").into_response(),
    }
}
#[derive(serde::Deserialize)]
struct RevokeInput {
    id: String,
}
async fn revoke(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(input): Form<RevokeInput>,
) -> Response {
    if let Some(response) = crate::services::reject_cross_site(&headers) {
        return response;
    }
    let Ok(request) = crate::services::authenticated_request(
        &headers,
        RevokeSessionRequest {
            session_id: input.id,
        },
    ) else {
        return expired();
    };
    match ConnectionManagementClient::new(state.channel)
        .revoke_session(request)
        .await
    {
        Ok(_) => Redirect::to("/devices").into_response(),
        Err(_) => (
            StatusCode::BAD_GATEWAY,
            "Session revocation was not confirmed",
        )
            .into_response(),
    }
}
async fn revoke_all(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(response) = crate::services::reject_cross_site(&headers) {
        return response;
    }
    let Ok(request) = crate::services::authenticated_request(&headers, RevokeAllSessionsRequest {})
    else {
        return expired();
    };
    match ConnectionManagementClient::new(state.channel)
        .revoke_all_sessions(request)
        .await
    {
        Ok(_) => {
            if let Some(key) = crate::cookie_value(&headers, crate::ui::SESSION_COOKIE) {
                sessions().lock().unwrap().remove(key);
            }
            expired()
        }
        Err(_) => (
            StatusCode::BAD_GATEWAY,
            "Session revocation was not confirmed",
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browser_cookie_is_an_opaque_handle_not_a_backend_token() {
        let credentials = SessionCredentials {
            access_token: "secret-access".into(),
            refresh_token: "secret-refresh".into(),
            session_expires_at: (now() + SignedDuration::from_secs(60)).to_string(),
            ..Default::default()
        };
        let (key, lifetime) = create(credentials).unwrap();
        let cookie = cookie(&key, lifetime);
        assert!(!cookie.contains("secret"));
        assert!(cookie.contains("HttpOnly; SameSite=Strict"));
        assert_eq!(access(&key).unwrap(), "secret-access");
        sessions().lock().unwrap().remove(&key);
        assert!(access(&key).is_none());
    }
}
