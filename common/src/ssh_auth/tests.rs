use super::openssh_fixtures::{
    CERTIFICATES, KEYS, RSA_3072, RSA_3072_SHA1_SIGNATURE, RSA_3072_SHA256_SIGNATURE,
};
use super::*;
use rand_core::UnwrapErr;
use ssh_key::{PrivateKey, getrandom::SysRng, private::Ed25519Keypair};
fn key(seed: u8) -> PrivateKey {
    Ed25519Keypair::from_seed(&[seed; 32]).into()
}
fn challenge(key: &PrivateKey) -> Challenge {
    Challenge {
        id: Uuid::new_v4().to_string(),
        server_id: Uuid::new_v4().to_string(),
        user_id: Uuid::new_v4().to_string(),
        fingerprint: fingerprint(key.public_key()),
        purpose: Purpose::Login as i32,
        nonce: vec![7; 32],
        expires_in_seconds: LIFETIME_SECONDS,
    }
}
#[test]
fn real_signatures_are_bound_to_the_entire_challenge() {
    let signer = key(42);
    let original = challenge(&signer);
    let signature = signer
        .sign(NAMESPACE, HashAlg::Sha512, &message(&original).unwrap())
        .unwrap()
        .to_pem(LineEnding::LF)
        .unwrap();
    verify(signer.public_key(), &original, &signature).unwrap();
    for field in 0..7 {
        let mut changed = original.clone();
        match field {
            0 => changed.id = Uuid::new_v4().to_string(),
            1 => changed.server_id = Uuid::new_v4().to_string(),
            2 => changed.user_id = Uuid::new_v4().to_string(),
            3 => changed.purpose = Purpose::Register as i32,
            4 => changed.nonce[0] ^= 1,
            5 => changed.expires_in_seconds -= 1,
            _ => changed.fingerprint = fingerprint(key(43).public_key()),
        }
        assert!(
            verify(signer.public_key(), &changed, &signature).is_err(),
            "field {field}"
        );
    }
}
#[test]
fn foreign_namespaces_keys_and_malformed_signatures_are_rejected() {
    let signer = key(42);
    let challenge = challenge(&signer);
    let bytes = message(&challenge).unwrap();
    let foreign = signer
        .sign("file", HashAlg::Sha512, &bytes)
        .unwrap()
        .to_pem(LineEnding::LF)
        .unwrap();
    assert!(verify(signer.public_key(), &challenge, &foreign).is_err());
    let wrong_key = key(43)
        .sign(NAMESPACE, HashAlg::Sha512, &bytes)
        .unwrap()
        .to_pem(LineEnding::LF)
        .unwrap();
    assert!(verify(signer.public_key(), &challenge, &wrong_key).is_err());
    assert!(verify(signer.public_key(), &challenge, "invalid").is_err());
    assert!(
        verify(
            signer.public_key(),
            &challenge,
            &"a".repeat(MAX_SIGNATURE_BYTES + 1)
        )
        .is_err()
    );
}
#[test]
fn malformed_challenges_are_rejected_before_signing() {
    let original = challenge(&key(42));
    for field in 0..6 {
        let mut changed = original.clone();
        match field {
            0 => changed.nonce.pop().map(|_| ()).unwrap(),
            1 => changed.id = Uuid::nil().to_string(),
            2 => changed.server_id = "invalid".into(),
            3 => changed.purpose = 99,
            4 => changed.expires_in_seconds = LIFETIME_SECONDS + 1,
            _ => changed.fingerprint.clear(),
        }
        assert!(message(&changed).is_err());
    }
}
#[test]
fn only_public_keys_are_accepted_and_comments_are_removed() {
    let key = key(42);
    let text = format!("{} external-label", key.public_key().to_openssh().unwrap());
    assert!(public_key(&text).unwrap().comment().is_empty());
    assert!(public_key(&key.to_openssh(LineEnding::LF).unwrap()).is_err());
    assert!(public_key("not a key").is_err());
    assert!(public_key(&"a".repeat(MAX_KEY_BYTES + 1)).is_err());
}
#[test]
fn rsa_key_size_policy_rejects_weak_or_unbounded_keys() {
    use ssh_key::{
        Mpint,
        public::{KeyData, RsaPublicKey},
    };
    for (first, bytes, allowed) in [
        (0xff, 256, false),
        (0x7f, 384, false),
        (0xff, 384, true),
        (0xff, 1024, true),
        (0xff, 1025, false),
    ] {
        let mut modulus = vec![0xff; bytes];
        modulus[0] = first;
        let rsa = RsaPublicKey::new(
            Mpint::from_bytes(&[1, 0, 1]).unwrap(),
            Mpint::from_bytes(&modulus).unwrap(),
        )
        .unwrap();
        let text = PublicKey::new(KeyData::Rsa(rsa), "").to_openssh().unwrap();
        assert_eq!(public_key(&text).is_ok(), allowed);
    }
}

#[test]
fn ecdsa_curves_verify_real_signatures_and_reject_wrong_keys_and_tampering() {
    for curve in [
        EcdsaCurve::NistP256,
        EcdsaCurve::NistP384,
        EcdsaCurve::NistP521,
    ] {
        let algorithm = Algorithm::Ecdsa { curve };
        let signer = PrivateKey::random(&mut UnwrapErr(SysRng), algorithm.clone()).unwrap();
        let public = public_key(&signer.public_key().to_openssh().unwrap()).unwrap();
        assert_eq!(public.algorithm(), algorithm);
        let mut challenge = challenge(&signer);
        for purpose in [Purpose::Register, Purpose::Login, Purpose::Verify] {
            challenge.purpose = purpose as i32;
            let bytes = message(&challenge).unwrap();
            let signature = signer
                .sign(NAMESPACE, HashAlg::Sha512, &bytes)
                .unwrap()
                .to_pem(LineEnding::LF)
                .unwrap();
            verify(&public, &challenge, &signature).unwrap();
            let mut altered = challenge.clone();
            altered.nonce[0] ^= 1;
            assert!(verify(&public, &altered, &signature).is_err());
            let other = PrivateKey::random(&mut UnwrapErr(SysRng), algorithm.clone()).unwrap();
            let wrong = other
                .sign(NAMESPACE, HashAlg::Sha512, &bytes)
                .unwrap()
                .to_pem(LineEnding::LF)
                .unwrap();
            assert!(verify(&public, &challenge, &wrong).is_err());
            let foreign = signer
                .sign("file", HashAlg::Sha512, &bytes)
                .unwrap()
                .to_pem(LineEnding::LF)
                .unwrap();
            assert!(verify(&public, &challenge, &foreign).is_err());
        }
    }
}

fn signed_challenge(fingerprint: &str) -> Challenge {
    Challenge {
        id: "6f1c8a52-7d0e-4b2b-9a53-0d4f5f5b7c11".into(),
        server_id: "c9a1f3d4-52b7-4a86-8a55-7e1d2b9c4f60".into(),
        user_id: "0b0d7f6e-3c43-4f0b-9f0e-6d3a3c1f2a51".into(),
        fingerprint: fingerprint.into(),
        purpose: Purpose::Login as i32,
        nonce: vec![7; 32],
        expires_in_seconds: LIFETIME_SECONDS,
    }
}

/// The server compares the stored text and the fingerprint, so neither may
/// change for a key that is already registered.
#[test]
fn registered_keys_keep_their_text_and_fingerprint() {
    for fixture in KEYS {
        let key = public_key(fixture.public_key).unwrap();
        assert_eq!(key.to_openssh().unwrap(), fixture.public_key);
        assert_eq!(fingerprint(&key), fixture.fingerprint);
    }
}

#[test]
fn openssh_signatures_verify_for_every_supported_key() {
    let signed = KEYS.map(|fixture| (fixture.signature, fixture));
    let rsa_sha256 = [(RSA_3072_SHA256_SIGNATURE, RSA_3072)];
    for (signature, fixture) in signed.into_iter().chain(rsa_sha256) {
        let key = public_key(fixture.public_key).unwrap();
        let challenge = signed_challenge(fixture.fingerprint);
        verify(&key, &challenge, signature).unwrap();
        // What we send is what OpenSSH writes, so an older server reads it too.
        let pem = SshSig::from_pem(signature)
            .unwrap()
            .to_pem(LineEnding::LF)
            .unwrap();
        assert_eq!(pem.trim_end(), signature.trim_end());

        let mut altered = challenge;
        altered.nonce[0] ^= 1;
        assert!(verify(&key, &altered, signature).is_err());
    }
}

/// `russh` turns on SHA-1 in `ssh-key` for the clients, so the library alone
/// would accept this signature there.
#[test]
fn rsa_signatures_with_sha1_are_rejected() {
    let key = public_key(RSA_3072.public_key).unwrap();
    let challenge = signed_challenge(RSA_3072.fingerprint);
    assert_eq!(
        verify(&key, &challenge, RSA_3072_SHA1_SIGNATURE),
        Err("Unsupported SSH signature algorithm")
    );
}

#[test]
fn certificates_are_rejected_even_when_labelled_as_plain_keys() {
    for (algorithm, certificate) in CERTIFICATES {
        assert!(public_key(certificate).is_err());
        let (_, data) = certificate.split_once(' ').unwrap();
        assert!(
            public_key(&format!("{algorithm} {data}")).is_err(),
            "{algorithm}"
        );
    }
}
