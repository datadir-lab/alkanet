// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The keychain of each system.

use keyring_core::CredentialStore;
use std::sync::Arc;

/// The login keychain, which iCloud does not copy to other devices.
#[cfg(target_os = "macos")]
pub fn store() -> Option<Arc<CredentialStore>> {
    let store: Arc<CredentialStore> = apple_native_keyring_store::keychain::Store::new().ok()?;
    Some(store)
}

/// The Credential Manager of the Windows account.
#[cfg(target_os = "windows")]
pub fn store() -> Option<Arc<CredentialStore>> {
    let store: Arc<CredentialStore> = windows_native_keyring_store::Store::new().ok()?;
    Some(store)
}

/// Only the Secret Service, such as GNOME Keyring or `KWallet`. Never the kernel's keys, which are lost when the
/// person logs out, and never a file.
#[cfg(target_os = "linux")]
pub fn store() -> Option<Arc<CredentialStore>> {
    // A bus that accepts connections but never answers must not stop the start of the app.
    let configuration = std::collections::HashMap::from([("connect-timeout", "2")]);
    let store: Arc<CredentialStore> =
        dbus_secret_service_keyring_store::Store::new_with_configuration(&configuration).ok()?;
    Some(store)
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub fn store() -> Option<Arc<CredentialStore>> {
    None
}
