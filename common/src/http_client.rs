//! What every outgoing HTTP client is built on.

use std::sync::Arc;

use rustls::{
    ClientConfig, RootCertStore,
    crypto::{CryptoProvider, ring},
};

// rustls deprecates ring for having no post-quantum key exchange. gRPC and
// `postgresql_embedded` use it too, so all of them have to move at once.
#[allow(deprecated)]
fn provider() -> CryptoProvider {
    ring::default_provider()
}

/// Trusts the Mozilla roots built into the program and speaks HTTP/1.1.
///
/// A plain `reqwest::Client` panics unless a crypto provider is installed for
/// the process. It would also ask the machine for trusted certificates, and a
/// bare server may have none.
pub fn builder() -> reqwest::ClientBuilder {
    let roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let mut tls = ClientConfig::builder_with_provider(Arc::new(provider()))
        .with_safe_default_protocol_versions()
        .expect("ring supports TLS 1.2 and 1.3")
        .with_root_certificates(roots)
        .with_no_client_auth();
    tls.alpn_protocols = vec![b"http/1.1".to_vec()];
    reqwest::Client::builder().tls_backend_preconfigured(tls)
}

/// Lets a library build a plain `reqwest::Client` of its own.
pub fn install_provider() {
    // Fails only when one is installed already, and then that one serves.
    let _ = provider().install_default();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    #[tokio::test]
    async fn requests_carry_their_query_and_headers_and_follow_the_redirect_policy() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/records", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut byte = [0; 1];
            while !request.ends_with(b"\r\n\r\n") {
                stream.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            stream
                .write_all(b"HTTP/1.1 302 Found\r\nlocation: /other\r\ncontent-length: 2\r\n\r\nok")
                .unwrap();
            String::from_utf8(request).unwrap()
        });
        let response = builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("kompress test")
            .build()
            .unwrap()
            .get(url)
            .query(&[("filter[name]", "Žilina & co"), ("page", "1")])
            .bearer_auth("token")
            .header("x-instance", "shop")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), reqwest::StatusCode::FOUND);
        assert_eq!(response.content_length(), Some(2));
        assert_eq!(
            crate::http_body::read_capped(response, 2).await.unwrap(),
            b"ok"
        );
        let request = server.join().unwrap();
        assert!(
            request.starts_with(
                "GET /records?filter%5Bname%5D=%C5%BDilina+%26+co&page=1 HTTP/1.1\r\n"
            ),
            "{request}"
        );
        for header in [
            "user-agent: kompress test",
            "authorization: Bearer token",
            "x-instance: shop",
        ] {
            assert!(
                request.lines().any(|line| line == header),
                "{header}: {request}"
            );
        }
    }

    #[tokio::test]
    async fn https_offers_only_http_1_and_needs_no_installed_provider() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("https://{}/", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut acceptor = rustls::server::Acceptor::default();
            loop {
                acceptor.read_tls(&mut stream).unwrap();
                if let Some(accepted) = acceptor.accept().map_err(|(error, _)| error).unwrap() {
                    let hello = accepted.client_hello();
                    return hello
                        .alpn()
                        .unwrap()
                        .map(<[u8]>::to_vec)
                        .collect::<Vec<_>>();
                }
            }
        });
        let client = builder().no_proxy().build().unwrap();
        assert!(client.get(url).send().await.unwrap_err().is_connect());
        assert_eq!(server.join().unwrap(), [b"http/1.1"]);
        assert!(rustls::crypto::CryptoProvider::get_default().is_none());
    }
}
