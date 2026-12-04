use anyhow::{Context, Result, ensure};
use jiff::Timestamp;
use std::time::Duration;
use tonic::Request;
use tonic::metadata::{Ascii, MetadataValue};
use tonic::transport::{Channel, Endpoint};
use uuid::Uuid;

pub const DEFAULT_GRPC_ENDPOINT: &str = "http://[::1]:50051";

pub fn normalize_endpoint(endpoint_url: &str) -> Result<String> {
    crate::connection_management::model::normalize_endpoint(endpoint_url)
}

fn require_secure_transport(endpoint: &str) -> Result<()> {
    let url = url::Url::parse(endpoint)?;
    let loopback = match url.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        Some(url::Host::Domain(host)) => host == "localhost",
        None => false,
    };
    ensure!(
        url.scheme() == "https" || url.scheme() == "ssh" || loopback,
        "Remote sign-in requires an HTTPS or SSH server address; HTTP is allowed only on loopback"
    );
    Ok(())
}

pub async fn connect_channel(endpoint_url: &str) -> Result<Channel> {
    let endpoint_url = normalize_endpoint(endpoint_url)?;
    require_secure_transport(&endpoint_url)?;
    if crate::ssh_tunnel::is_ssh_endpoint(&endpoint_url) {
        return crate::ssh_tunnel::connect_channel(&endpoint_url).await;
    }
    let endpoint = Endpoint::new(endpoint_url)
        .context("Endpoint is not a valid URI")?
        .connect_timeout(Duration::from_secs(5))
        .tcp_keepalive(Some(Duration::from_secs(30)))
        .keep_alive_while_idle(true)
        .http2_keep_alive_interval(Duration::from_secs(15))
        .keep_alive_timeout(Duration::from_secs(5));
    endpoint
        .connect()
        .await
        .context("Failed to create gRPC channel")
}

pub fn bearer(token: &str) -> Result<MetadataValue<Ascii>> {
    MetadataValue::try_from(format!("Bearer {token}"))
        .context("Failed to encode authorization header")
}

pub fn authenticated_request<T>(auth_token: Option<&str>, message: T) -> Result<Request<T>> {
    let token = auth_token.context("Authentication is required for this request")?;
    let mut request = Request::new(message);
    request.metadata_mut().insert(
        "authorization",
        bearer(&crate::connection_management::runtime::resolve_access(
            token,
        )?)?,
    );
    Ok(request)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostOperation {
    pub idempotency_key: Uuid,
    pub created_at: Timestamp,
}

impl PostOperation {
    pub fn new() -> Self {
        Self {
            idempotency_key: Uuid::new_v4(),
            created_at: Timestamp::now(),
        }
    }

    pub fn add_metadata<T>(&self, request: &mut Request<T>) -> Result<()> {
        request.metadata_mut().insert(
            "idempotency-key",
            self.idempotency_key
                .to_string()
                .parse()
                .context("Failed to encode idempotency key")?,
        );
        request.metadata_mut().insert(
            "operation-created-at",
            self.created_at
                .to_string()
                .parse()
                .context("Failed to encode operation creation time")?,
        );
        Ok(())
    }
}

impl Default for PostOperation {
    fn default() -> Self {
        Self::new()
    }
}

pub fn retryable_write_status(code: tonic::Code) -> bool {
    matches!(
        code,
        tonic::Code::Cancelled
            | tonic::Code::Unknown
            | tonic::Code::DeadlineExceeded
            | tonic::Code::Internal
            | tonic::Code::Unavailable
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_require_tls_outside_loopback() {
        for endpoint in [
            "https://erp.example:50051",
            "http://127.0.0.1:50051",
            "http://[::1]:50051",
            "ssh://user@erp.example",
            "ssh://user@erp.example:2222/127.0.0.1:50052",
        ] {
            assert!(require_secure_transport(endpoint).is_ok());
        }
        for endpoint in [
            "http://erp.example:50051",
            "http://192.168.1.20:50051",
            "http://localhost.example:50051",
        ] {
            assert!(require_secure_transport(endpoint).is_err());
        }
    }

    #[test]
    fn authenticated_requests_have_bearer_metadata() {
        let request = authenticated_request(Some("access-token"), ()).unwrap();
        assert_eq!(
            request.metadata().get("authorization").unwrap(),
            "Bearer access-token"
        );
    }

    #[test]
    fn post_operations_have_stable_metadata() {
        let operation = PostOperation::new();
        let mut first = Request::new(());
        let mut second = Request::new(());
        operation.add_metadata(&mut first).unwrap();
        operation.add_metadata(&mut second).unwrap();
        for key in ["idempotency-key", "operation-created-at"] {
            assert_eq!(first.metadata().get(key), second.metadata().get(key));
        }
    }
}
