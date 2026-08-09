#[derive(serde::Deserialize)]
pub(crate) struct LoginInput {
    pub identifier: String,
    #[serde(default)]
    pub password: String,
}

#[derive(Default, serde::Deserialize)]
pub(crate) struct LoginQuery {
    #[serde(default)]
    pub permissions_changed: bool,
    #[serde(default)]
    pub initial_password_set: bool,
}

#[derive(serde::Deserialize)]
pub(crate) struct InitialPasswordInput {
    pub username: String,
    pub password: String,
    pub password_confirmation: String,
}
