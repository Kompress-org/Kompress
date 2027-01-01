use super::*;
use common::ssh_auth::{HashAlg, NAMESPACE};
use rand_core::UnwrapErr;
use russh::keys::agent::client::AgentClient;
use ssh_key::{PrivateKey, getrandom::SysRng, private::Ed25519Keypair};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
fn fixture() -> (PrivateKey, AgentKey, Challenge) {
    fixture_with_key(Ed25519Keypair::from_seed(&[9; 32]).into())
}
fn fixture_with_key(private: PrivateKey) -> (PrivateKey, AgentKey, Challenge) {
    let key = AgentKey {
        fingerprint: ssh_auth::fingerprint(private.public_key()),
        public_key: private.public_key().to_openssh().unwrap(),
    };
    let challenge = Challenge {
        id: Uuid::new_v4().to_string(),
        server_id: Uuid::new_v4().to_string(),
        user_id: Uuid::new_v4().to_string(),
        fingerprint: key.fingerprint.clone(),
        purpose: Purpose::Login as i32,
        nonce: vec![5; 32],
        expires_in_seconds: 180,
    };
    (private, key, challenge)
}
#[test]
fn client_refuses_other_servers_keys_accounts_and_purposes() {
    let (_, key, challenge) = fixture();
    let server = Uuid::parse_str(&challenge.server_id).unwrap();
    validate(&challenge, server, &key, Purpose::Login, None).unwrap();
    assert!(validate(&challenge, Uuid::new_v4(), &key, Purpose::Login, None).is_err());
    assert!(validate(&challenge, server, &key, Purpose::Register, None).is_err());
    assert!(
        validate(
            &challenge,
            server,
            &key,
            Purpose::Login,
            Some(&Uuid::new_v4().to_string())
        )
        .is_err()
    );
    let mut changed = challenge.clone();
    changed.fingerprint = "SHA256:".to_owned() + &"z".repeat(43);
    assert!(validate(&changed, server, &key, Purpose::Login, None).is_err());
}
#[test]
fn verification_challenges_are_bound_to_the_selected_account_and_purpose() {
    let (_, key, mut challenge) = fixture();
    let server = Uuid::parse_str(&challenge.server_id).unwrap();
    challenge.purpose = Purpose::Verify as i32;
    validate(
        &challenge,
        server,
        &key,
        Purpose::Verify,
        Some(&challenge.user_id),
    )
    .unwrap();
    assert!(validate(&challenge, server, &key, Purpose::Login, None).is_err());
    assert!(
        validate(
            &challenge,
            server,
            &key,
            Purpose::Verify,
            Some(&Uuid::new_v4().to_string())
        )
        .is_err()
    );
}
fn string(bytes: &[u8]) -> Vec<u8> {
    [(bytes.len() as u32).to_be_bytes().as_slice(), bytes].concat()
}
fn read_string(input: &mut &[u8]) -> Vec<u8> {
    let len = u32::from_be_bytes(input[..4].try_into().unwrap()) as usize;
    let result = input[4..4 + len].to_vec();
    *input = &input[4 + len..];
    result
}
#[tokio::test]
async fn agent_protocol_signs_only_the_domain_separated_challenge() {
    agent_round_trip(Ed25519Keypair::from_seed(&[9; 32]).into()).await;
}
#[tokio::test]
async fn ecdsa_agent_signatures_round_trip_for_every_supported_curve() {
    for curve in [
        ssh_key::EcdsaCurve::NistP256,
        ssh_key::EcdsaCurve::NistP384,
        ssh_key::EcdsaCurve::NistP521,
    ] {
        let algorithm = ssh_key::Algorithm::Ecdsa { curve };
        let private = PrivateKey::random(&mut UnwrapErr(SysRng), algorithm).unwrap();
        agent_round_trip(private).await;
    }
}
async fn agent_round_trip(private: PrivateKey) {
    let (private, key, challenge) = fixture_with_key(private);
    let message = ssh_auth::message(&challenge).unwrap();
    let expected = ssh_auth::SshSig::signed_data(NAMESPACE, HashAlg::Sha512, &message).unwrap();
    let signature = private.sign(NAMESPACE, HashAlg::Sha512, &message).unwrap();
    let public_bytes = private.public_key().to_bytes().unwrap();
    let (client, mut server) = tokio::io::duplex(16384);
    let task = tokio::spawn(async move {
        let size = server.read_u32().await.unwrap();
        let mut frame = vec![0; size as usize];
        server.read_exact(&mut frame).await.unwrap();
        assert_eq!(frame[0], 13);
        let mut frame = &frame[1..];
        assert_eq!(read_string(&mut frame), public_bytes);
        assert_eq!(read_string(&mut frame), expected);
        assert_eq!(frame, &[0, 0, 0, 0]);
        let signature = [
            string(signature.algorithm().as_str().as_bytes()),
            string(signature.signature_bytes()),
        ]
        .concat();
        let reply = [vec![14], string(&signature)].concat();
        server.write_all(&string(&reply)).await.unwrap();
    });
    let pem = agent::sign_with_agent(&mut AgentClient::connect(client), &key, &challenge)
        .await
        .unwrap();
    ssh_auth::verify(private.public_key(), &challenge, &pem).unwrap();
    task.await.unwrap();
}
#[tokio::test]
async fn agent_refusal_does_not_produce_a_signature() {
    let (_, key, challenge) = fixture();
    let (client, mut server) = tokio::io::duplex(16384);
    let task = tokio::spawn(async move {
        let size = server.read_u32().await.unwrap();
        let mut frame = vec![0; size as usize];
        server.read_exact(&mut frame).await.unwrap();
        server.write_all(&string(&[5])).await.unwrap();
    });
    assert!(
        agent::sign_with_agent(&mut AgentClient::connect(client), &key, &challenge)
            .await
            .is_err()
    );
    task.await.unwrap();
}
