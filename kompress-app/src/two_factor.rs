use crate::connection_management::ManagedSession;
use anyhow::Result;
use common::proto::kompress::auth::{
    second_factor_proof::Value, two_factor_auth_client::TwoFactorAuthClient, *,
};

fn authenticated_request<T>(handle: Option<&str>, message: T) -> Result<tonic::Request<T>> {
    let mut request = crate::transport::authenticated_request(handle, message)?;
    request.set_timeout(std::time::Duration::from_secs(15));
    Ok(request)
}

pub fn proof(code: String, recovery: bool) -> SecondFactorProof {
    SecondFactorProof {
        value: Some(if recovery {
            Value::RecoveryCode(code.trim().into())
        } else {
            Value::AuthenticatorCode(code.trim().into())
        }),
    }
}
pub async fn status(session: &ManagedSession) -> Result<TwoFactorStatus> {
    session.renew(false).await?;
    Ok(TwoFactorAuthClient::new(session.channel.clone())
        .get_status(authenticated_request(
            Some(&session.handle),
            TwoFactorStatusRequest {},
        )?)
        .await?
        .into_inner())
}
pub async fn begin(session: &ManagedSession, password: String) -> Result<TotpSetup> {
    session.renew(false).await?;
    Ok(TwoFactorAuthClient::new(session.channel.clone())
        .begin_setup(authenticated_request(
            Some(&session.handle),
            BeginTotpSetupRequest {
                current_password: password,
            },
        )?)
        .await?
        .into_inner())
}
pub async fn confirm(session: &ManagedSession, code: String) -> Result<RecoveryCodes> {
    session.renew(false).await?;
    let codes = TwoFactorAuthClient::new(session.channel.clone())
        .confirm_setup(authenticated_request(
            Some(&session.handle),
            ConfirmTotpSetupRequest {
                authenticator_code: code.trim().into(),
            },
        )?)
        .await?
        .into_inner();
    session.renew(true).await?;
    Ok(codes)
}
pub async fn disable(
    session: &ManagedSession,
    password: String,
    proof: Option<SecondFactorProof>,
) -> Result<TwoFactorStatus> {
    session.renew(false).await?;
    Ok(TwoFactorAuthClient::new(session.channel.clone())
        .disable(authenticated_request(
            Some(&session.handle),
            ManageTwoFactorRequest {
                current_password: password,
                proof,
                use_recovery_session: false,
            },
        )?)
        .await?
        .into_inner())
}
pub async fn regenerate(
    session: &ManagedSession,
    password: String,
    proof: Option<SecondFactorProof>,
) -> Result<RecoveryCodes> {
    session.renew(false).await?;
    Ok(TwoFactorAuthClient::new(session.channel.clone())
        .regenerate_recovery_codes(authenticated_request(
            Some(&session.handle),
            ManageTwoFactorRequest {
                current_password: password,
                proof,
                use_recovery_session: false,
            },
        )?)
        .await?
        .into_inner())
}
pub async fn public_settings(channel: tonic::transport::Channel) -> Result<SecuritySettings> {
    let mut request = tonic::Request::new(TwoFactorEmpty {});
    request.set_timeout(std::time::Duration::from_secs(15));
    Ok(TwoFactorAuthClient::new(channel)
        .get_security_settings(request)
        .await?
        .into_inner())
}
pub async fn settings(session: &ManagedSession) -> Result<SecuritySettings> {
    session.renew(false).await?;
    Ok(TwoFactorAuthClient::new(session.channel.clone())
        .get_security_settings(authenticated_request(
            Some(&session.handle),
            TwoFactorEmpty {},
        )?)
        .await?
        .into_inner())
}
pub async fn save_settings(
    session: &ManagedSession,
    request: SetSecuritySettingsRequest,
) -> Result<SecuritySettings> {
    session.renew(false).await?;
    let settings = TwoFactorAuthClient::new(session.channel.clone())
        .set_security_settings(authenticated_request(Some(&session.handle), request)?)
        .await?
        .into_inner();
    session.renew(true).await?;
    Ok(settings)
}
pub async fn revoke_other_sessions(session: &ManagedSession) -> Result<()> {
    session.renew(false).await?;
    TwoFactorAuthClient::new(session.channel.clone())
        .revoke_other_sessions(authenticated_request(
            Some(&session.handle),
            TwoFactorEmpty {},
        )?)
        .await?;
    Ok(())
}
pub async fn verify_action(
    session: &ManagedSession,
    password: String,
    proof: Option<SecondFactorProof>,
) -> Result<()> {
    session.renew(false).await?;
    TwoFactorAuthClient::new(session.channel.clone())
        .verify_sensitive_action(authenticated_request(
            Some(&session.handle),
            VerifySensitiveActionRequest {
                proof,
                current_password: password,
            },
        )?)
        .await?;
    session.renew(true).await?;
    Ok(())
}

pub async fn recover_codes(session: &ManagedSession, password: String) -> Result<RecoveryCodes> {
    session.renew(false).await?;
    Ok(TwoFactorAuthClient::new(session.channel.clone())
        .regenerate_recovery_codes(authenticated_request(
            Some(&session.handle),
            ManageTwoFactorRequest {
                current_password: password,
                proof: None,
                use_recovery_session: true,
            },
        )?)
        .await?
        .into_inner())
}

pub async fn cancel_setup(session: &ManagedSession) -> Result<()> {
    session.renew(false).await?;
    TwoFactorAuthClient::new(session.channel.clone())
        .cancel_setup(authenticated_request(
            Some(&session.handle),
            TwoFactorEmpty {},
        )?)
        .await?;
    Ok(())
}
