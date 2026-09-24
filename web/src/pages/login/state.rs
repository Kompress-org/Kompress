#[derive(serde::Deserialize)]
pub(crate) struct LoginInput {
    pub identifier: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub authenticator_code: String,
    #[serde(default)]
    pub recovery_code: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct ChangePasswordInput {
    #[serde(default)]
    pub current_password: String,
    pub new_password: String,
    pub new_password_confirmation: String,
}
