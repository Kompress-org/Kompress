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

#[cfg(all(
    test,
    any(target_os = "linux", target_os = "freebsd", target_os = "openbsd")
))]
mod tests {
    use super::*;

    // The bus address comes from the process environment, so the test runs itself in a child.
    #[test]
    fn unreachable_session_bus_is_reported_as_an_error() {
        const TEST: &str = concat!(
            module_path!(),
            "::unreachable_session_bus_is_reported_as_an_error"
        );
        const CHILD: &str = "KOMPRESS_KEYRING_TEST_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", TEST.split_once("::").unwrap().1])
                .env(CHILD, "1")
                .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent/bus")
                .output()
                .unwrap();
            let output = String::from_utf8_lossy(&child.stdout);
            assert!(
                child.status.success() && output.contains("1 passed"),
                "{output}"
            );
            return;
        }

        let open = || entry("kompress.test", "account").unwrap_err();
        assert!(matches!(open(), keyring_core::Error::PlatformFailure(_)));
        // SSH tunnels read the keyring from a Tokio thread.
        let runtime = tokio::runtime::Runtime::new().unwrap();
        assert!(matches!(
            runtime.block_on(async { open() }),
            keyring_core::Error::PlatformFailure(_)
        ));
        assert!(keyring_core::get_default_store().is_none());
    }

    // Credentials saved by earlier releases are found only by these attributes.
    #[test]
    #[ignore = "writes to the unlocked Secret Service of the current user"]
    fn entries_are_stored_by_service_and_username() {
        let account = uuid::Uuid::new_v4().to_string();
        let saved = entry("kompress.test", &account).unwrap();
        saved.set_secret(b"secret").unwrap();
        let secret = saved.get_secret();
        let attributes = saved.get_attributes();
        saved.delete_credential().unwrap();

        assert_eq!(secret.unwrap(), b"secret");
        let attributes = attributes.unwrap();
        assert_eq!(attributes["service"], "kompress.test");
        assert_eq!(attributes["username"], account);
        assert!(!attributes.contains_key("target"));
    }
}
