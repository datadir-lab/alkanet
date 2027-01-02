// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The keychain of the computer opens the chats when the app starts, and only then. See ADR-0070 and ADR-0049.

use crate::app::{App, Folder, PASSPHRASE, nowhere};
use alkanet_crypto_keychain::KeychainError;
use alkanet_messaging_ui::SystemUnlock;
use rune::TextEdit;

const WARNING: &str = "Anyone who can use this computer account can then open your chats.";

fn start(folder: std::sync::Arc<Folder>) -> App {
    let mut app = App::open(folder);
    app.runtime
        .update(|screen, _| screen.relay = TextEdit::default());
    app.press("with-relay");
    app.fill("name", "Ana");
    app.fill("relay", &nowhere());
    app.fill("passphrase", PASSPHRASE);
    app.fill("repeated", PASSPHRASE);
    app.press("start");
    assert!(app.runtime.state.is_connected(), "{}", app.seen());
    app
}

fn turn_on(app: &mut App) {
    app.press("me");
    app.press("keychain-switch");
    app.fill("current-passphrase", PASSPHRASE);
    app.press("keychain-on");
    assert_eq!(
        app.runtime.state.system_unlock(),
        SystemUnlock::On,
        "{}",
        app.problem()
    );
}

fn slot(app: &App) -> std::path::PathBuf {
    app.folder.0.join("keys.system")
}

#[test]
fn the_switch_warns_and_needs_the_passphrase() {
    let mut app = start(Folder::new());
    app.press("me");
    assert!(
        app.runtime.find("keychain-warning").is_some(),
        "{}",
        app.seen()
    );
    assert!(alkanet_messaging_ui::tr!("keychain.warning").starts_with(WARNING));
    assert_eq!(app.runtime.state.system_unlock(), SystemUnlock::Off);
    app.press("keychain-switch");
    assert!(app.runtime.find("current-passphrase").is_some());
    app.fill("current-passphrase", "not the passphrase");
    app.press("keychain-on");
    app.runtime.update(|screen, _| screen.current.clear());
    assert_eq!(
        app.runtime.state.system_unlock(),
        SystemUnlock::Off,
        "a wrong passphrase turns nothing on"
    );
    assert!(!slot(&app).exists());
    app.press("cancel-keychain");
}

#[test]
fn turning_off_deletes_the_slot_and_the_entry() {
    let mut app = start(Folder::new());
    turn_on(&mut app);
    let file = std::fs::read(slot(&app)).unwrap();
    let name: [u8; 16] = file[..16].try_into().unwrap();
    let keychain = app.folder.1.clone().unwrap();
    assert!(keychain.load(&name).is_ok());
    app.press("keychain-switch");
    assert_eq!(app.runtime.state.system_unlock(), SystemUnlock::Off);
    assert!(!slot(&app).exists(), "turning off deletes the slot");
    assert_eq!(
        keychain.load(&name),
        Err(KeychainError::Missing),
        "and the entry"
    );
    let app = app.restart();
    assert!(
        !app.runtime.state.is_connected(),
        "the keychain opens nothing any more"
    );
}

#[test]
fn without_a_keychain_the_switch_is_absent_and_says_why() {
    let mut app = start(Folder::with(None));
    app.press("me");
    assert_eq!(app.runtime.state.system_unlock(), SystemUnlock::Unavailable);
    assert!(app.runtime.find("keychain-switch").is_none());
    assert!(
        app.runtime.find("keychain-missing").is_some(),
        "{}",
        app.seen()
    );
}

#[test]
fn the_keychain_opens_the_chats_when_the_app_starts() {
    let mut app = start(Folder::new());
    turn_on(&mut app);
    let app = app.restart();
    assert!(app.runtime.state.is_connected(), "{}", app.seen());
    assert_eq!(app.runtime.state.me, "Ana");
}

#[test]
fn a_broken_slot_asks_for_the_passphrase_with_a_note() {
    let mut app = start(Folder::new());
    turn_on(&mut app);
    let mut damaged = std::fs::read(slot(&app)).unwrap();
    let last = damaged.len() - 1;
    damaged[last] ^= 1;
    std::fs::write(slot(&app), &damaged).unwrap();
    let mut app = app.restart();
    assert!(!app.runtime.state.is_connected());
    assert!(app.problem().contains("keychain"), "{}", app.problem());
    app.fill("passphrase", PASSPHRASE);
    app.press("start");
    assert!(
        app.runtime.state.is_connected(),
        "the passphrase still works"
    );
    let app = app.restart();
    assert!(
        app.runtime.state.is_connected(),
        "the passphrase wrote the slot again"
    );
}

/// ADR-0049: after a lock, only the passphrase opens the chats, and the keychain is not read.
#[test]
fn a_locked_app_never_reads_the_keychain() {
    let mut app = start(Folder::new());
    turn_on(&mut app);
    let mut app = app.restart();
    assert!(app.runtime.state.is_connected());
    let keychain = app.folder.1.clone().unwrap();
    let loads = keychain.loads();
    app.press("lock");
    let screen = &app.runtime.state;
    assert!(!screen.is_connected() && screen.locked, "{}", app.seen());
    assert!(app.runtime.find("passphrase").is_some());
    app.fill("passphrase", "not the passphrase");
    app.press("start");
    assert!(!app.runtime.state.is_connected());
    app.runtime.update(|screen, _| screen.passphrase.clear());
    app.fill("passphrase", PASSPHRASE);
    app.press("start");
    assert!(app.runtime.state.is_connected());
    assert_eq!(
        keychain.loads(),
        loads,
        "the keychain was read after the lock"
    );
}
