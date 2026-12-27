// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the list shows about a chat, and in which order.

use crate::screen::{Attention, Chat, Panel, Screen};
use crate::{tr, tr_count};
use alkanet_messaging_core::{Message, Standing};
use std::cmp::Reverse;

impl Chat {
    /// How many minutes ago a message was written. Its author chose the time, so it can be in the future.
    pub(crate) const fn age(&self, message: &Message) -> u64 {
        self.minute.saturating_sub(message.at / 60_000)
    }

    /// Whether something here waits for us.
    pub(crate) fn is_new(&self) -> bool {
        self.unread > 0 || self.standing == Standing::Requested || !self.suggestions.is_empty()
    }

    /// Requests are first, and then chats without a message, because they have just begun.
    fn place(&self) -> (bool, Option<Reverse<u64>>) {
        // Otherwise someone could stay at the top with a time in the future.
        let latest = (self.minute + 1) * 60_000;
        let last = self.messages.last();
        let last = last.map(|message| Reverse(message.at.min(latest)));
        (self.standing != Standing::Requested, last)
    }
}

pub fn sort(chats: &mut [Chat]) {
    chats.sort_by_key(Chat::place);
}

/// Without a clock, because that would need the time zone.
pub fn ago(minutes: u64) -> String {
    match minutes {
        0 => tr!("ago.now").to_owned(),
        1..60 => tr!("ago.minutes", count = minutes),
        60..1440 => tr!("ago.hours", count = minutes / 60),
        _ => tr_count!("ago.days", minutes / 1440),
    }
}

impl Screen {
    /// Messages in the open chat are not new any more, if the person can see them.
    pub(crate) fn look(&mut self) {
        let open = self
            .open
            .filter(|_| self.panel == Panel::Chat && self.attention == Attention::Here);
        let chat = self.chats.iter_mut().find(|chat| Some(chat.with) == open);
        let (Some(chat), Some(backend)) = (chat, &mut self.backend) else {
            return;
        };
        if chat.unread > 0 {
            backend.mark_read(chat.with);
            chat.unread = 0;
        }
    }

    /// The window got the focus, or lost it.
    pub fn set_focused(&mut self, focused: bool) {
        self.attention = if focused {
            Attention::Here
        } else {
            Attention::Elsewhere
        };
        self.look();
    }
}
