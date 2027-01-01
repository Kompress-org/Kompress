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

/// Trusts the Mozilla roots built into the program and speaks HTTP/2 or HTTP/1.1.
///
/// The roots have to be built in. A plain `reqwest::Client` asks the machine
/// for trusted certificates. A bare server may have none, and Android gives
/// them out only after the app has handed over its Java context.
pub fn builder() -> reqwest::ClientBuilder {
    offering(&["h2", "http/1.1"])
}

/// Never speaks HTTP/2, for a service that breaks off its HTTP/2 answers.
///
/// `http1_only` does not change which protocols a TLS setup of our own offers,
/// so a server could still choose HTTP/2 without the shorter offer.
pub fn http1_builder() -> reqwest::ClientBuilder {
    offering(&["http/1.1"]).http1_only()
}

fn offering(protocols: &[&str]) -> reqwest::ClientBuilder {
    let roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let mut tls = ClientConfig::builder_with_provider(Arc::new(provider()))
        .with_safe_default_protocol_versions()
        .expect("ring supports TLS 1.2 and 1.3")
        .with_root_certificates(roots)
        .with_no_client_auth();
    tls.alpn_protocols = protocols.iter().map(|name| name.as_bytes().to_vec()).collect();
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
    use std::net::TcpListener;
    use std::thread;

    async fn offered_protocols(builder: reqwest::ClientBuilder) -> Vec<Vec<u8>> {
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
        let client = builder.no_proxy().build().unwrap();
        assert!(client.get(url).send().await.unwrap_err().is_connect());
        server.join().unwrap()
    }

    #[tokio::test]
    async fn only_the_http_1_builder_keeps_http_2_out_of_its_offer() {
        assert_eq!(offered_protocols(builder()).await, [&b"h2"[..], b"http/1.1"]);
        assert_eq!(offered_protocols(http1_builder()).await, [b"http/1.1"]);
    }
}
