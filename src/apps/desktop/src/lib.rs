// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Connects the chat screens to a running client.

mod accounts;
pub mod decoding;
mod errors;
mod folder;
#[cfg(test)]
mod language_tests;
pub mod pictures;
#[cfg(any(test, feature = "tools"))]
mod pretended;
#[cfg(any(test, feature = "tools"))]
mod pretended_album;
mod route;
mod running;
mod saved;
#[cfg(any(test, feature = "tools"))]
mod scenes;
#[cfg(test)]
mod warning_tests;

pub use folder::usual as usual_folder;

use crate::running::Running;
use alkanet_crypto_vault::MIN_PASSPHRASE;
use alkanet_messaging_ui::{Backend, Refusal, Screen, Start, tr};
use alkanet_pictures_helper::Helper;
use rune::{AppSpec, Tx};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

/// Called when a chat may have changed.
pub type Changed = Arc<dyn Fn() + Send + Sync>;

/// A screen whose client uses a direct route, and saves everything in `folder`. `helper` decodes pictures.
#[must_use]
pub fn screen(changed: Changed, folder: PathBuf, helper: Option<Helper>) -> Screen {
    let locked = alkanet_messaging_disk::exists(&folder);
    let connect = move |start: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        let opened = saved::open(&folder, start)?;
        let tor = Arc::new(route::tor(&folder));
        Ok(Box::new(Running::start(
            opened,
            tor,
            helper.clone(),
            &changed,
        )))
    };
    Screen::new(Box::new(connect), locked, MIN_PASSPHRASE)
}

/// Opens the window with the chats in `folder`, and returns when it is closed.
pub fn run(folder: PathBuf) {
    static WAKER: OnceLock<rune::Waker> = OnceLock::new();
    let changed = Arc::new(|| {
        if let Some(wake) = WAKER.get() {
            wake();
        }
    });
    alkanet_messaging_ui::words::use_system_language();
    AppSpec {
        setup: Some(|_, waker| {
            let _ = WAKER.set(waker);
        }),
        poll: Some(|screen: &mut Screen, _, _: &mut Tx| screen.refresh()),
        #[cfg(feature = "tools")]
        scenes: scenes::SCENES,
        min_size: Some((640.0, 420.0)),
        ..AppSpec::without_init(tr!("app.name"), (920.0, 620.0), alkanet_messaging_ui::view)
    }
    .with_state(screen(changed, folder, pictures::helper()))
    .on_focus(|screen: &mut Screen, focused, _| screen.set_focused(focused))
    .run();
}
