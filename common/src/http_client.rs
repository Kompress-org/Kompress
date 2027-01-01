//! What every outgoing HTTP client is built on.

/// Trusts the Mozilla roots built into the program and speaks HTTP/2 or HTTP/1.1.
///
/// The roots have to be built in. A plain `reqwest::Client` asks the machine
/// for trusted certificates. A bare server may have none, and Android gives
/// them out only after the app has handed over its Java context.
pub fn builder() -> reqwest::ClientBuilder {
    let roots = webpki_root_certs::TLS_SERVER_ROOT_CERTS
        .iter()
        .map(|root| reqwest::Certificate::from_der(root).expect("the built-in roots are valid"));
    reqwest::Client::builder().tls_certs_only(roots)
}

#[cfg(test)]
mod tests {
    use super::*;

    // reqwest reads the roots only in `build`.
    #[test]
    fn clients_build_with_the_built_in_roots() {
        builder().build().unwrap();
        builder().http1_only().build().unwrap();
    }
}
