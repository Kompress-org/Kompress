//! Shared native OS credential store initialization on top of `keyring-core`.
//!
//! Desktop targets and iOS lazily initialize their native store (Windows Credential
//! Manager, macOS Keychain, iOS Data Protection Keychain, or Linux/BSD Secret Service).
//! Android frontends register the application `Context` once at startup via
//! [`init_android_keyring`], backed by `android-native-keyring-store` (Android Keystore
//! + private SharedPreferences).

#[cfg(any(
    target_os = "linux",
    target_os = "windows",
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd",
    target_os = "openbsd"
))]
use std::sync::Mutex;

#[cfg(any(
    target_os = "linux",
    target_os = "windows",
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd",
    target_os = "openbsd"
))]
static INIT_LOCK: Mutex<()> = Mutex::new(());

#[cfg(target_os = "android")]
pub fn init_android_keyring(
    env: &mut jni::JNIEnv<'_>,
    context: &jni::objects::JObject<'_>,
) -> keyring_core::Result<()> {
    if keyring_core::get_default_store().is_some() {
        return Ok(());
    }
    let android_ctx = android_native_keyring_store::AndroidContext::new(env, context)?;
    let config = android_native_keyring_store::by_store::store::StoreConfig::default();
    let store = match android_native_keyring_store::Store::new_with_context(
        android_ctx.clone(),
        config.clone(),
    ) {
        Ok(store) => store,
        Err(keyring_core::Error::BadStoreFormat(_)) => {
            // Keystore key was wiped/invalidated while the SharedPreferences file remained.
            // Reset the unreadable store file so the user can sign in cleanly again.
            let _ = android_native_keyring_store::Store::delete_with_context(
                &android_ctx,
                &std::collections::HashMap::new(),
            );
            android_native_keyring_store::Store::new_with_context(android_ctx, config)?
        }
        Err(err) => return Err(err),
    };
    keyring_core::set_default_store(store);
    Ok(())
}

fn ensure_default_store() -> keyring_core::Result<()> {
    if keyring_core::get_default_store().is_some() {
        return Ok(());
    }
    #[cfg(any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "openbsd"
    ))]
    {
        let _guard = INIT_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if keyring_core::get_default_store().is_some() {
            return Ok(());
        }
        #[cfg(target_os = "windows")]
        let store = windows_native_keyring_store::Store::new()?;
        #[cfg(target_os = "macos")]
        let store = apple_native_keyring_store::keychain::Store::new()?;
        #[cfg(target_os = "ios")]
        let store = apple_native_keyring_store::protected::Store::new()?;
        #[cfg(any(target_os = "linux", target_os = "freebsd", target_os = "openbsd"))]
        let store = zbus_secret_service_keyring_store::Store::new()?;
        keyring_core::set_default_store(store);
        Ok(())
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "openbsd"
    )))]
    {
        Err(keyring_core::Error::NoDefaultStore)
    }
}

pub(crate) fn entry(service: &str, account: &str) -> keyring_core::Result<keyring_core::Entry> {
    ensure_default_store()?;
    #[cfg(target_os = "ios")]
    {
        let modifiers =
            std::collections::HashMap::from([("access-policy", "when-unlocked-this-device-only")]);
        keyring_core::Entry::new_with_modifiers(service, account, &modifiers)
    }
    #[cfg(not(target_os = "ios"))]
    {
        keyring_core::Entry::new(service, account)
    }
}
