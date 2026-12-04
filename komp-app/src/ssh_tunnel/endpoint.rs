//! Parsing and canonical normalization of `ssh://` tunnel endpoints.
//!
//! Syntax: `ssh://user@host[:ssh_port][/remote_host:remote_port]`
//! Defaults: `ssh_port = 22`, `remote_host = 127.0.0.1`, `remote_port = 50051`.

use std::net::Ipv6Addr;

use anyhow::{Result, anyhow, bail, ensure};
use percent_encoding::percent_decode_str;
use url::{Host, Url};

pub(crate) const DEFAULT_SSH_PORT: u16 = 22;
pub(crate) const DEFAULT_REMOTE_HOST: &str = "127.0.0.1";
pub(crate) const DEFAULT_REMOTE_PORT: u16 = 50051;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SshEndpoint {
    pub username: String,
    pub host: String,
    pub port: u16,
    pub remote_host: String,
    pub remote_port: u16,
}

/// Returns true if the endpoint starts with `ssh://` (case-insensitive, ignoring outer whitespace).
pub fn is_ssh_endpoint(endpoint: &str) -> bool {
    endpoint
        .trim()
        .get(..6)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("ssh://"))
}

/// Parse an SSH tunnel endpoint of the form
/// `ssh://user@host[:ssh_port][/remote_host:remote_port]`.
pub fn parse_ssh_endpoint(value: &str) -> Result<SshEndpoint> {
    let trimmed = value.trim();
    let url = Url::parse(trimmed)
        .map_err(|_| anyhow!("Enter an SSH server address like ssh://user@host"))?;
    ensure!(
        url.scheme() == "ssh",
        "Enter an SSH server address like ssh://user@host"
    );
    ensure!(
        url.password().is_none(),
        "SSH server addresses must not embed a password; configure tunnel credentials separately"
    );
    ensure!(
        url.query().is_none() && url.fragment().is_none(),
        "SSH server addresses must not contain query parameters or fragments"
    );
    ensure!(
        url.port() != Some(0),
        "SSH port must be between 1 and 65535"
    );

    let username = decode_and_validate_username(url.username())?;
    let host = extract_and_validate_host(&url)?;
    let port = url.port().unwrap_or(DEFAULT_SSH_PORT);
    let (remote_host, remote_port) = parse_remote_target(url.path())?;

    Ok(SshEndpoint {
        username,
        host,
        port,
        remote_host,
        remote_port,
    })
}

/// Parse and return the canonical string representation of an SSH tunnel endpoint.
///
/// Omits `:22`, omits `/127.0.0.1:50051`, lowercases domain hosts, and wraps IPv6
/// addresses in brackets.
pub fn normalize_ssh_endpoint(value: &str) -> Result<String> {
    let endpoint = parse_ssh_endpoint(value)?;
    Ok(format_ssh_endpoint(&endpoint))
}

pub(crate) fn format_ssh_endpoint(ep: &SshEndpoint) -> String {
    let host_fmt = format_host(&ep.host);
    let mut out = if ep.port == DEFAULT_SSH_PORT {
        format!("ssh://{}@{host_fmt}", ep.username)
    } else {
        format!("ssh://{}@{host_fmt}:{}", ep.username, ep.port)
    };
    if (ep.remote_host.as_str(), ep.remote_port) != (DEFAULT_REMOTE_HOST, DEFAULT_REMOTE_PORT) {
        let remote_fmt = format_host(&ep.remote_host);
        out.push('/');
        out.push_str(&remote_fmt);
        out.push(':');
        out.push_str(&ep.remote_port.to_string());
    }
    out
}

pub(crate) fn host_key_id(host: &str, port: u16) -> String {
    format!("{host}:{port}")
}

fn format_host(host: &str) -> String {
    if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_owned()
    }
}

fn decode_and_validate_username(raw: &str) -> Result<String> {
    let decoded = percent_decode_str(raw)
        .decode_utf8()
        .map_err(|_| anyhow!("SSH username is not valid UTF-8"))?
        .into_owned();
    ensure!(
        !decoded.is_empty(),
        "SSH server address must include a username (for example ssh://user@host)"
    );
    ensure!(
        !decoded.chars().any(|c| {
            c.is_control()
                || c.is_whitespace()
                || matches!(c, '@' | ':' | '/' | '?' | '#' | '\\' | '%')
        }),
        "SSH username contains invalid characters"
    );
    Ok(decoded)
}

fn extract_and_validate_host(url: &Url) -> Result<String> {
    match url.host() {
        Some(Host::Domain(domain)) => {
            ensure!(!domain.is_empty(), "SSH server address must include a host");
            ensure!(
                !domain
                    .chars()
                    .any(|c| c.is_control() || c.is_whitespace() || c == '%'),
                "SSH server host contains invalid characters"
            );
            Ok(domain.to_ascii_lowercase())
        }
        Some(Host::Ipv4(ip)) => Ok(ip.to_string()),
        Some(Host::Ipv6(ip)) => Ok(ip.to_string()),
        None => bail!("SSH server address must include a host"),
    }
}

fn parse_remote_target(path: &str) -> Result<(String, u16)> {
    if path.is_empty() || path == "/" {
        return Ok((DEFAULT_REMOTE_HOST.to_owned(), DEFAULT_REMOTE_PORT));
    }
    let rest = path
        .strip_prefix('/')
        .ok_or_else(|| anyhow!("Invalid SSH remote target path"))?;
    ensure!(
        !rest.is_empty() && !rest.contains('/'),
        "SSH remote target must be /remote_host:remote_port without extra path segments"
    );
    ensure!(
        !rest.chars().any(|c| c.is_control() || c.is_whitespace()),
        "SSH remote target contains invalid characters"
    );

    let (remote_host, port_str) = if let Some(after_open) = rest.strip_prefix('[') {
        let (ipv6_str, port_str) = after_open
            .split_once("]:")
            .ok_or_else(|| anyhow!("SSH remote IPv6 target must use /[ipv6]:port syntax"))?;
        let ipv6: Ipv6Addr = ipv6_str
            .parse()
            .map_err(|_| anyhow!("SSH remote target has an invalid IPv6 address"))?;
        (ipv6.to_string(), port_str)
    } else {
        let (host_str, port_str) = rest
            .rsplit_once(':')
            .ok_or_else(|| anyhow!("SSH remote target must specify host:port"))?;
        ensure!(
            !host_str.is_empty()
                && !host_str.contains(':')
                && !host_str.contains('[')
                && !host_str.contains(']')
                && !host_str.contains('@')
                && !host_str.contains('%'),
            "SSH remote target host is invalid"
        );
        (host_str.to_ascii_lowercase(), port_str)
    };

    let remote_port: u16 = port_str
        .parse()
        .map_err(|_| anyhow!("SSH remote port must be a valid port number"))?;
    ensure!(
        remote_port != 0,
        "SSH remote port must be between 1 and 65535"
    );
    Ok((remote_host, remote_port))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_ssh_endpoints_case_insensitively() {
        assert!(is_ssh_endpoint("ssh://alice@erp.example"));
        assert!(is_ssh_endpoint("  SSH://alice@erp.example:2222  "));
        assert!(!is_ssh_endpoint("https://erp.example"));
        assert!(!is_ssh_endpoint("http://127.0.0.1:50051"));
        assert!(!is_ssh_endpoint(""));
        assert!(!is_ssh_endpoint("š"));
    }

    #[test]
    fn parses_and_normalizes_valid_ssh_endpoints() {
        let ep = parse_ssh_endpoint(" SSH://alice@ERP.Example:22/ ").unwrap();
        assert_eq!(
            ep,
            SshEndpoint {
                username: "alice".into(),
                host: "erp.example".into(),
                port: 22,
                remote_host: "127.0.0.1".into(),
                remote_port: 50051,
            }
        );
        assert_eq!(
            normalize_ssh_endpoint(" SSH://alice@ERP.Example:22/ ").unwrap(),
            "ssh://alice@erp.example"
        );
        assert_eq!(
            normalize_ssh_endpoint("ssh://alice@erp.example/127.0.0.1:50051").unwrap(),
            "ssh://alice@erp.example"
        );
        assert_eq!(
            normalize_ssh_endpoint("ssh://alice@erp.example:2222").unwrap(),
            "ssh://alice@erp.example:2222"
        );
        assert_eq!(
            normalize_ssh_endpoint("ssh://alice@erp.example/127.0.0.1:50052").unwrap(),
            "ssh://alice@erp.example/127.0.0.1:50052"
        );
        assert_eq!(
            normalize_ssh_endpoint("ssh://alice@erp.example:2222/LOCALHOST:50051").unwrap(),
            "ssh://alice@erp.example:2222/localhost:50051"
        );

        let ipv6 = parse_ssh_endpoint("ssh://alice@[0:0::1]:22/[0:0::1]:50052").unwrap();
        assert_eq!(ipv6.host, "::1");
        assert_eq!(ipv6.port, 22);
        assert_eq!(ipv6.remote_host, "::1");
        assert_eq!(ipv6.remote_port, 50052);
        assert_eq!(
            normalize_ssh_endpoint("ssh://alice@[0:0::1]:22/[0:0::1]:50052").unwrap(),
            "ssh://alice@[::1]/[::1]:50052"
        );
        assert_eq!(
            normalize_ssh_endpoint("ssh://alice@[2001:db8::1]:2222").unwrap(),
            "ssh://alice@[2001:db8::1]:2222"
        );
    }

    #[test]
    fn rejects_invalid_ssh_endpoints() {
        for invalid in [
            "https://alice@erp.example",
            "ssh://erp.example",
            "ssh://@erp.example",
            "ssh://alice:secret@erp.example",
            "ssh://alice:@erp.example",
            "ssh://alice@erp.example:0",
            "ssh://alice@erp.example/127.0.0.1:0",
            "ssh://alice@erp.example/127.0.0.1",
            "ssh://alice@erp.example/:50051",
            "ssh://alice@erp.example/a/b",
            "ssh://alice@erp.example?token=1",
            "ssh://alice@erp.example#section",
            "ssh://alice@",
            "ssh://alice%0a@erp.example",
            "ssh://alice%25bob@erp.example",
        ] {
            assert!(
                parse_ssh_endpoint(invalid).is_err(),
                "expected invalid SSH endpoint to be rejected: {invalid}"
            );
        }
    }
}
