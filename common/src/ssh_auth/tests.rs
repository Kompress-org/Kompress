use super::*;
use ssh_key::{PrivateKey, private::Ed25519Keypair};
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
    assert_eq!(public_key(&text).unwrap().comment(), "");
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
    for (bytes, allowed) in [(256, false), (384, true), (1024, true), (1025, false)] {
        let modulus = vec![0xff; bytes];
        let rsa = RsaPublicKey {
            e: Mpint::from_positive_bytes(&[1, 0, 1]).unwrap(),
            n: Mpint::from_positive_bytes(&modulus).unwrap(),
        };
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
        let signer = PrivateKey::random(&mut rand_core::OsRng, algorithm.clone()).unwrap();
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
            let other = PrivateKey::random(&mut rand_core::OsRng, algorithm.clone()).unwrap();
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
