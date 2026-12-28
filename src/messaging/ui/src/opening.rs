// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures and recordings that can be opened once. See ADR-0046.

use crate::area::bar;
use crate::chat_id::ChatId;
use crate::chats::Chat;
use crate::parts::{accent, note, quiet_button};
use crate::screen::{Panel, Screen};
use crate::signs::{MICROPHONE, PICTURE, sign};
use crate::{chat, pictures, tr, voice};
use alkanet_envelope_core::{EventId, Media};
use alkanet_messaging_core::{Attachment, Message};
use rune::tok::{Theme, type_};
use rune::{Color, El, col, row, text};

/// What is erased before it is shown.
pub trait Opening {
    /// Takes something out of its chat, where it is erased.
    ///
    /// # Errors
    /// If it was opened already, or cannot be shown here. Then it stays.
    fn open_once(&mut self, chat: ChatId, message: &Message) -> Result<(), String>;

    /// What was taken out. It is only in memory.
    fn opened(&self) -> Option<(ChatId, &Message)>;

    /// Forgets it.
    fn close_once(&mut self);
}

/// Whether what we send next opens once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Once {
    pub picture: bool,
    pub voice: bool,
}

impl Screen {
    fn open_once(&mut self, id: EventId) {
        let Some(chat) = self.open_chat().cloned() else {
            return;
        };
        let mut messages = chat.messages.iter();
        let Some(message) = messages.find(|message| message.id == id) else {
            return;
        };
        self.problem = None;
        let opened = self.attempt(|backend| backend.open_once(chat.with, message));
        if opened.is_some() {
            self.show(Panel::Once);
        }
        self.refresh();
    }

    /// The message with this ID, also if it was just taken out of its chat.
    pub(crate) fn playable(&self, id: EventId) -> Option<(ChatId, Message)> {
        let opened = self.backend.as_ref().and_then(|backend| backend.opened());
        if let Some((chat, message)) = opened.filter(|(_, message)| message.id == id) {
            return Some((chat, message.clone()));
        }
        let chat = self.open_chat()?;
        let message = chat.messages.iter().find(|message| message.id == id)?;
        Some((chat.with, message.clone()))
    }
}

/// Switches it on and off before something is sent.
pub fn choice(key: &'static str, is_on: bool, toggle: fn(&mut Once), theme: &Theme) -> El {
    let button = quiet_button(key, tr!("once.choose"), theme);
    let button = button.on_press(move |screen: &mut Screen| toggle(&mut screen.once));
    if is_on { button.fill(accent()) } else { button }
}

/// What it cannot do. It is shown as long as it is switched on.
pub fn limits(theme: &Theme) -> El {
    note(tr!("once.limits"), theme).key("once-limits")
}

/// What a bubble holds in the place of a picture or recording.
pub fn in_chat(message: &Message, attachment: &Attachment, colour: Color) -> El {
    let is_picture = attachment.media() == Media::Picture;
    let (which, title) = if is_picture {
        (&PICTURE, tr!("once.picture"))
    } else {
        (&MICROPHONE, tr!("once.voice"))
    };
    let can_open = message.opens_once();
    let hint = if can_open {
        tr!("once.press").to_owned()
    } else if message.is_ours() {
        tr!("once.ours").to_owned()
    } else {
        let (arrived, parts) = (attachment.arrived(), attachment.parts());
        tr!("once.arriving", arrived = arrived, parts = parts)
    };
    let hint = text(hint).font(type_::LABEL).color(colour.alpha(0.7));
    let words = col()
        .gap(4.0)
        .child(text(title).font(type_::BODY.lh(19.0)).color(colour))
        .child(hint);
    let shown = row()
        .key("once")
        .px(8.0)
        .py(6.0)
        .gap(10.0)
        .center_y()
        .child(sign(which, 24.0, colour))
        .child(words);
    if !can_open {
        return shown;
    }
    let id = message.id;
    shown
        .key("open-once")
        .role("button")
        .label(title)
        .focusable(true)
        .on_press(move |screen: &mut Screen| screen.open_once(id))
}

/// The only time that it is shown.
pub fn view(area: El, screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let backend = screen.backend.as_ref();
    let Some((_, message)) = backend.and_then(|backend| backend.opened()) else {
        return chat::view(area, screen, chat, theme);
    };
    let area = area.child(bar(screen, theme));
    let last = note(tr!("once.last"), theme).key("once-last");
    let area = area.child(row().w_full().px(20.0).pb(12.0).child(last));
    match &message.attachment {
        Some(recording) if recording.media() == Media::Voice => {
            let player = voice::in_chat(screen, message, recording, theme);
            area.child(row().w_full().px(20.0).child(player))
        }
        _ => pictures::large(area, screen, message, theme),
    }
}
