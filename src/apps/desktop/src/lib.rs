// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Connects the chat screens to a running client.

mod accounts;
mod call_media;
#[cfg(any(test, feature = "tools"))]
mod call_scenes;
mod call_way;
mod calling;
mod capture;
#[cfg(test)]
mod capture_tests;
#[cfg(any(test, feature = "tools"))]
mod checking_scenes;
pub mod decoding;
mod errors;
#[cfg(test)]
mod face_tests;
mod faces;
mod folder;
mod habits;
mod keychain;
#[cfg(test)]
mod language_tests;
#[cfg(any(test, feature = "tools"))]
mod narrow_scenes;
#[cfg(test)]
mod narrow_tests;
mod notes;
mod opening;
mod passphrase;
pub mod pictures;
#[cfg(any(test, feature = "tools"))]
mod pretended;
#[cfg(any(test, feature = "tools"))]
mod pretended_album;
#[cfg(any(test, feature = "tools"))]
mod pretended_calls;
#[cfg(any(test, feature = "tools"))]
mod pretended_notes;
#[cfg(any(test, feature = "tools"))]
mod pretended_voice;
mod route;
mod running;
mod saved;
#[cfg(any(test, feature = "tools"))]
mod scene_start;
#[cfg(any(test, feature = "tools"))]
mod scenes;
#[cfg(any(test, feature = "tools"))]
mod scenes_capture;
#[cfg(any(test, feature = "tools"))]
mod scenes_copied;
#[cfg(any(test, feature = "tools"))]
mod scenes_keychain;
#[cfg(any(test, feature = "tools"))]
mod scenes_own_face;
pub mod sound;
#[cfg(any(test, feature = "tools"))]
mod start_scenes;
mod voice;
mod voice_lines;
#[cfg(test)]
mod warning_tests;

pub use call_media::{CallWay, Ended, Flowing, Join, Meeting, Sound};
pub use call_way::ThroughTor;
pub use folder::usual as usual_folder;

use crate::keychain::System;
use crate::running::Running;
use crate::sound::Sounds;
use alkanet_crypto_keychain::Keychain;
use alkanet_crypto_vault::MIN_PASSPHRASE;
use alkanet_messaging_ui::{Backend, Refusal, Screen, Start, tr};
use alkanet_pictures_helper::Helper;
use rune::{App, AppSpec, Tx, WakeKey};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// Called when a chat may have changed.
pub type Changed = Arc<dyn Fn() + Send + Sync>;

/// What the app uses of this device, besides the network and its folder.
#[derive(Clone)]
pub struct Equipment {
    /// Decodes pictures.
    pub helper: Option<Helper>,
    pub sounds: Sounds,
    /// How the sound of a call flows. In the app, [`ThroughTor`].
    pub calls: Rc<dyn CallWay>,
    /// Opens the chats when the app starts, if the person turned it on. See ADR-0070.
    pub keychain: Option<Keychain>,
}

/// A screen whose client uses a direct route, and saves everything in `folder`.
#[must_use]
pub fn screen(changed: Changed, folder: PathBuf, equipment: Equipment) -> Screen {
    let locked = alkanet_messaging_disk::exists(&folder);
    // It goes on while the app is locked, because two of them cannot use one folder.
    let tor = Arc::new(route::tor(&folder));
    let system = System::new(folder.clone(), equipment.keychain.clone());
    let run = Rc::new(move |opened| -> Box<dyn Backend> {
        let (equipment, tor) = (equipment.clone(), Arc::clone(&tor));
        Box::new(Running::start(opened, tor, equipment, &changed))
    });
    let first = locked
        .then(|| saved::open_with_system(&folder, &system))
        .flatten();
    let connect = {
        let run = Rc::clone(&run);
        move |start: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
            Ok(run(saved::open(&folder, start, &system)?))
        }
    };
    let mut screen = Screen::new(Box::new(connect), locked, MIN_PASSPHRASE);
    // Only here, when the app starts. After a lock, only the passphrase opens the chats (ADR-0049).
    if let Some(opened) = first {
        screen.open_with(opened.map(|opened| run(opened)));
    }
    screen
}

fn poll(screen: &mut Screen, _: f64, tx: &mut Tx) -> bool {
    const REST: WakeKey = WakeKey::new(1);
    let was_open = screen.is_connected();
    match screen.rest() {
        Some(left) => tx.wake_after_key(REST, Duration::from_secs(left)),
        None => tx.cancel_wake(REST),
    }
    let changed = screen.refresh() || was_open != screen.is_connected();
    capture::CAPTURE.with_borrow_mut(|capture| capture.follow(screen));
    changed
}

/// Wakes the window when a chat may have changed.
static WAKER: OnceLock<rune::Waker> = OnceLock::new();

/// Opens the window with the chats in `folder`, and returns when it is closed.
pub fn run(folder: PathBuf) {
    let changed = Arc::new(|| {
        if let Some(wake) = WAKER.get() {
            wake();
        }
    });
    let sounds = Sounds::of_this_device();
    let equipment = Equipment {
        helper: pictures::helper(),
        calls: Rc::new(ThroughTor(sounds.clone())),
        sounds,
        keychain: Keychain::of_this_computer(),
    };
    alkanet_messaging_ui::words::use_system_language();
    window(screen(changed, folder, equipment)).run();
}

/// The window, hidden from screenshots before its first picture (ADR-0065).
fn window(screen: Screen) -> App<Screen> {
    AppSpec {
        setup: Some(|_, waker| {
            let _ = WAKER.set(waker);
        }),
        poll: Some(poll),
        #[cfg(feature = "tools")]
        scenes: scenes_capture::all(),
        min_size: Some((640.0, 420.0)),
        on_key: Some(alkanet_messaging_ui::on_key),
        ..AppSpec::without_init(tr!("app.name"), (920.0, 620.0), alkanet_messaging_ui::view)
    }
    .with_state(screen)
    .exclude_from_capture(true)
    .on_window(|window| capture::CAPTURE.with_borrow_mut(|capture| capture.opened(window)))
    .on_focus(|screen: &mut Screen, focused, _| screen.set_focused(focused))
}
