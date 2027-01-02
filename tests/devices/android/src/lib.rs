// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A test app for Android phones. It shows the real chat screens of `src/messaging/ui` with the
//! pretended people of the desktop app, and a screen of text samples to type into. It has no network,
//! no keys and saves nothing.

mod chats;
#[expect(
    dead_code,
    reason = "shared with the desktop app, which uses more of it"
)]
#[path = "../../../../src/apps/desktop/src/pretended.rs"]
mod pretended;
#[expect(
    dead_code,
    reason = "shared with the desktop app, which uses more of it"
)]
#[path = "../../../../src/apps/desktop/src/pretended_album.rs"]
mod pretended_album;
#[path = "../../../../src/apps/desktop/src/pretended_calls.rs"]
mod pretended_calls;
#[path = "../../../../src/apps/desktop/src/pretended_notes.rs"]
mod pretended_notes;
#[expect(
    dead_code,
    reason = "shared with the desktop app, which uses more of it"
)]
#[path = "../../../../src/apps/desktop/src/pretended_voice.rs"]
mod pretended_voice;
pub mod samples;
#[cfg(test)]
mod tests;

pub use chats::{chats, conversation};
pub use samples::Samples;

use rune::{App, AppSpec};

/// The size that tests and the desktop preview use, in points.
pub const SIZE: (f32, f32) = (390.0, 844.0);

/// Starts the app: the text samples, with the chats on top. Back returns to the samples.
pub fn start() {
    alkanet_messaging_ui::words::use_system_language();
    let spec = AppSpec {
        setup: Some(|_, _| samples::open_chats()),
        ..AppSpec::new("Alkanet devices", SIZE, Samples::default, samples::view)
    };
    let app = App::new(spec);
    // Debug builds listen for adb forward. Rune drops the launch extra while the surface is not
    // ready yet, so the endpoint is set here. Release builds have no listener at all.
    #[cfg(feature = "inspect")]
    let app = app.inspect_socket(INSPECT_SOCKET);
    app.run();
}

/// Where a debug build listens for the inspector, reached with `adb forward`.
#[cfg(feature = "inspect")]
pub const INSPECT_SOCKET: &str = "localabstract:rune-inspect";

rune::android_main!(start);
