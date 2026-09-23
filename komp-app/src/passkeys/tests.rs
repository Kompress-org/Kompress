use super::*;

fn challenge(server: Uuid) -> PasskeyChallenge {
    PasskeyChallenge { id: Uuid::new_v4().to_string(), completion_token: "a".repeat(64), expires_in_seconds: 180,
        server_id: server.to_string(), kind: CeremonyKind::Authentication as i32,
        username: "accountant".into(), action: "Sign in".into(),
        options_json: serde_json::json!({ "publicKey": { "rpId": format!("{}.localhost", server.simple()) } }).to_string() }
}

#[test]
fn challenges_must_belong_to_the_selected_server_and_its_relying_party() {
    let server = Uuid::new_v4();
    let original = challenge(server);
    assert!(validate_challenge(&original, server).is_ok());
    assert!(validate_challenge(&original, Uuid::new_v4()).is_err());
    let mut wrong_rp = original.clone();
    wrong_rp.options_json = r#"{"publicKey":{"rpId":"localhost"}}"#.into();
    assert!(validate_challenge(&wrong_rp, server).is_err());
    let mut malformed = original.clone();
    malformed.options_json = "{broken".into();
    assert!(validate_challenge(&malformed, server).is_err());
    let mut wrong_kind = original.clone();
    wrong_kind.kind = 99;
    assert!(validate_challenge(&wrong_kind, server).is_err());
    let mut unbounded = original.clone();
    unbounded.expires_in_seconds = u32::MAX;
    assert!(validate_challenge(&unbounded, server).is_err());
    let mut short_secret = original;
    short_secret.completion_token = "secret".into();
    assert!(validate_challenge(&short_secret, server).is_err());
}

#[test]
fn registration_relying_party_is_checked_independently_of_authentication() {
    let server = Uuid::new_v4();
    let mut flow = challenge(server);
    flow.kind = CeremonyKind::Registration as i32;
    assert!(validate_challenge(&flow, server).is_err());
    flow.options_json = serde_json::json!({ "publicKey": { "rp": { "id": format!("{}.localhost", server.simple()) } } }).to_string();
    assert!(validate_challenge(&flow, server).is_ok());
}

#[test]
fn login_requests_are_anonymous_and_invalid_session_handles_fail_closed() {
    assert!(!request(None, GetServerIdentityRequest {}).unwrap().metadata().contains_key("authorization"));
    assert!(request(Some("managed-session:unknown"), Empty {}).is_err());
}
