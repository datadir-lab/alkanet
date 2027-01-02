// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The real chat screens, fed by pretended people. Nothing leaves the phone and nothing is saved.

use crate::pretended::{Pretended, chat_id};
use alkanet_messaging_ui::{Backend, Refusal, Screen, Start};

/// Long enough for the screens, which ask for nothing because the chats start open.
const MIN_PASSPHRASE: usize = 12;

/// The chat list, already open, with the pretended people of the desktop app.
#[must_use]
pub fn chats() -> Screen {
    let connect = Box::new(|_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        Ok(Box::new(Pretended::default()))
    });
    let mut screen = Screen::new(connect, true, MIN_PASSPHRASE);
    let _ = screen.enter();
    screen.refresh();
    screen
}

/// The conversation with the first pretended person, as if it was pressed in the list. On a phone
/// this shows the conversation instead of the list.
#[must_use]
pub fn conversation() -> Screen {
    let mut screen = chats();
    screen.show_chat(chat_id(1));
    screen.refresh();
    screen
}
