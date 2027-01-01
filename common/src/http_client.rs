//! What every outgoing HTTP client is built on.

/// Trusts the Mozilla roots built into the program and speaks HTTP/2 or HTTP/1.1.
///
/// The roots have to be built in. A plain `reqwest::Client` asks the machine
/// for trusted certificates. A bare server may have none, and Android gives
/// them out only after the app has handed over its Java context.
pub fn builder() -> reqwest::ClientBuilder {
    install_provider();
    let roots = webpki_root_certs::TLS_SERVER_ROOT_CERTS
        .iter()
        .map(|root| reqwest::Certificate::from_der(root).expect("the built-in roots are valid"));
    reqwest::Client::builder().tls_certs_only(roots)
}

/// Lets a library build a plain `reqwest::Client` of its own.
pub fn install_provider() {
    // rustls deprecates ring for having no post-quantum key exchange. gRPC and
    // `postgresql_embedded` use it too, so all of them have to move at once.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    // Fails only when one is installed already, and then that one serves.
    let _ = provider.install_default();
}

#[cfg(test)]
mod tests {
    use super::*;

    // reqwest reads the roots and looks for the provider only in `build`.
    #[test]
    fn clients_build_with_the_built_in_roots() {
        builder().build().unwrap();
        builder().http1_only().build().unwrap();
    }
}
