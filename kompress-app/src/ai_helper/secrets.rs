//! API keys for the AI helper, in the operating system's credential store.
//! Errors never carry the key: they only say which store failed.
use super::config::AiProviderKind;
use std::sync::Mutex;

const SERVICE: &str = "kompress.ai-helper";

// Credential APIs are synchronous; callers run them on blocking workers. Keep
// operations ordered within this process.
static VAULT: Mutex<()> = Mutex::new(());

fn account(provider: AiProviderKind) -> String {
    format!("api-key:{}", provider.as_str())
}

fn storage_error(message: &str) -> String {
    let help = if cfg!(any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "openbsd"
    )) {
        "Enable a Secret Service keyring service, such as GNOME Keyring, set it as default, and unlock it."
    } else if cfg!(target_os = "macos") {
        "Open Keychain Access, unlock your login keychain, and allow the client access when prompted."
    } else if cfg!(target_os = "windows") {
        "Check that Windows Credential Manager is available for your Windows user account."
    } else {
        "Secure credential storage is not supported on this operating system."
    };
    format!("{message}. {help}")
}

fn entry(provider: AiProviderKind) -> Result<keyring::Entry, String> {
    let account = account(provider);
    #[cfg(target_os = "windows")]
    let builder = keyring::windows::default_credential_builder();
    #[cfg(target_os = "macos")]
    let builder = keyring::macos::default_credential_builder();
    #[cfg(any(target_os = "linux", target_os = "freebsd", target_os = "openbsd"))]
    let builder = keyring::secret_service::default_credential_builder();
    #[cfg(any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos",
        target_os = "freebsd",
        target_os = "openbsd"
    ))]
    {
        let credential = builder
            .build(None, SERVICE, &account)
            .map_err(|_| storage_error("Secure credential storage is unavailable"))?;
        Ok(keyring::Entry::new_with_credential(credential))
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos",
        target_os = "freebsd",
        target_os = "openbsd"
    )))]
    {
        let _ = account;
        Err(storage_error(
            "Saving API keys is unavailable on this platform",
        ))
    }
}

fn locked() -> Result<std::sync::MutexGuard<'static, ()>, String> {
    VAULT
        .lock()
        .map_err(|_| "Secure storage is unavailable; restart the client".to_string())
}

pub fn get_api_key(provider: AiProviderKind) -> Result<Option<String>, String> {
    let _serialized = locked()?;
    match entry(provider)?.get_password() {
        Ok(key) if key.trim().is_empty() => Ok(None),
        Ok(key) => Ok(Some(key)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(storage_error("Could not read the saved API key")),
    }
}

pub fn set_api_key(provider: AiProviderKind, api_key: &str) -> Result<(), String> {
    let api_key = api_key.trim();
    if api_key.is_empty() {
        return Err("Enter an API key.".to_string());
    }
    if api_key.chars().any(char::is_control) {
        return Err("The API key contains control characters.".to_string());
    }
    let _serialized = locked()?;
    entry(provider)?
        .set_password(api_key)
        .map_err(|_| storage_error("Could not save the API key"))
}

pub fn delete_api_key(provider: AiProviderKind) -> Result<(), String> {
    let _serialized = locked()?;
    match entry(provider)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err(storage_error("Could not remove the saved API key")),
    }
}

pub fn has_api_key(provider: AiProviderKind) -> bool {
    matches!(get_api_key(provider), Ok(Some(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_provider_has_its_own_account() {
        assert_eq!(account(AiProviderKind::OpenAi), "api-key:open_ai");
        assert_eq!(account(AiProviderKind::Gemini), "api-key:gemini");
    }

    #[test]
    fn rejected_keys_are_never_echoed() {
        let error = set_api_key(AiProviderKind::OpenAi, "   ").unwrap_err();
        assert!(!error.is_empty());
        let error = set_api_key(AiProviderKind::OpenAi, "sk-SECRET\u{1}").unwrap_err();
        assert!(!error.contains("SECRET"));
    }
}
