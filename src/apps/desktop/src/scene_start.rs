// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How scenes with pretended people start.

use crate::pretended::{Pretended, chat_id};
use alkanet_messaging_ui::{Backend, Refusal, Screen, Start};

/// A locked app with this pretended backend, opened with the passphrase.
pub(crate) fn entered(screen: &mut Screen, make: impl Fn() -> Pretended + 'static) {
    let connect = Box::new(move |_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        Ok(Box::new(make()))
    });
    *screen = Screen::new(connect, true, 12);
    let _ = screen.enter();
}

/// The chats, with the first one open.
pub(crate) fn chat(screen: &mut Screen) {
    entered(screen, Pretended::default);
    screen.open = Some(chat_id(1));
    screen.refresh();
}
