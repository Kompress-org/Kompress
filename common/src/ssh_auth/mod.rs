//! The shared, domain-separated SSH signature contract. No private-key custody.
use crate::proto::kompress::ssh_auth::{Challenge, Purpose};
use prost::Message;
pub use ssh_key::{Algorithm, EcdsaCurve, HashAlg, LineEnding, PublicKey, Signature, SshSig};
use uuid::Uuid;

pub const NAMESPACE: &str = "kompress-erp-ssh-auth-v1";
pub const MAX_KEY_BYTES: usize = 4096;
pub const MAX_SIGNATURE_BYTES: usize = 8192;
pub const LIFETIME_SECONDS: u32 = 180;

pub fn public_key(text: &str) -> Result<PublicKey, &'static str> {
    if text.len() > MAX_KEY_BYTES || text.contains('\n') || text.contains('\r') {
        return Err("Invalid SSH public key");
    }
    let mut key = PublicKey::from_openssh(text).map_err(|_| "Invalid SSH public key")?;
    match key.algorithm() {
        Algorithm::Ed25519
        | Algorithm::Ecdsa {
            curve: EcdsaCurve::NistP256 | EcdsaCurve::NistP384 | EcdsaCurve::NistP521,
        } => {}
        Algorithm::Rsa { .. } => {
            let n = key
                .key_data()
                .rsa()
                .and_then(|rsa| rsa.n.as_positive_bytes())
                .ok_or("Invalid RSA key")?;
            let bits = n.len() * 8 - n.first().ok_or("Invalid RSA key")?.leading_zeros() as usize;
            if !(3072..=8192).contains(&bits) {
                return Err("RSA keys must have 3072–8192 bits");
            }
        }
        _ => {
            return Err(
                "Use an Ed25519, ECDSA (P-256/P-384/P-521), or RSA SSH key; certificates and security-key variants are not supported",
            );
        }
    }
    key.set_comment("");
    Ok(key)
}
pub fn fingerprint(key: &PublicKey) -> String {
    key.fingerprint(HashAlg::Sha256).to_string()
}

pub fn message(challenge: &Challenge) -> Result<Vec<u8>, &'static str> {
    for value in [&challenge.id, &challenge.server_id, &challenge.user_id] {
        if Uuid::parse_str(value)
            .map_err(|_| "Invalid SSH challenge")?
            .is_nil()
        {
            return Err("Invalid SSH challenge");
        }
    }
    if challenge.nonce.len() != 32
        || challenge.fingerprint.len() != 50
        || !challenge.fingerprint.starts_with("SHA256:")
        || !(1..=LIFETIME_SECONDS).contains(&challenge.expires_in_seconds)
        || !matches!(
            Purpose::try_from(challenge.purpose),
            Ok(Purpose::Login | Purpose::Register | Purpose::Verify)
        )
    {
        return Err("Invalid SSH challenge");
    }
    Ok(challenge.encode_to_vec())
}

pub fn verify(key: &PublicKey, challenge: &Challenge, pem: &str) -> Result<(), &'static str> {
    if pem.len() > MAX_SIGNATURE_BYTES || fingerprint(key) != challenge.fingerprint {
        return Err("Invalid SSH signature");
    }
    let sig = SshSig::from_pem(pem).map_err(|_| "Invalid SSH signature")?;
    if !matches!(
        sig.algorithm(),
        Algorithm::Ed25519
            | Algorithm::Ecdsa {
                curve: EcdsaCurve::NistP256 | EcdsaCurve::NistP384 | EcdsaCurve::NistP521
            }
            | Algorithm::Rsa {
                hash: Some(HashAlg::Sha256 | HashAlg::Sha512)
            }
    ) {
        return Err("Unsupported SSH signature algorithm");
    }
    key.verify(NAMESPACE, &message(challenge)?, &sig)
        .map_err(|_| "Invalid SSH signature")
}

#[cfg(test)]
mod tests;
