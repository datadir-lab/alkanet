// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the list shows about a chat, and in which order.

use crate::chat_id::{Account, ChatId};
use crate::checking::Checked;
use crate::screen::{Attention, Panel, Screen};
use crate::{tr, tr_count};
use alkanet_messaging_core::{
    Doubt, Given, Label, Labels, Line, Message, Obstacle, Phase, Standing, Suggestion, Wishes,
};
use alkanet_routes_core::Mode;
use std::cmp::Reverse;

/// One contact and the messages with them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chat {
    pub with: ChatId,
    /// What we call this person. Empty if they asked at our public address, until we accept them.
    pub name: String,
    /// What they call themselves, or empty.
    pub claimed: String,
    pub doubts: Vec<Doubt>,
    pub messages: Vec<Message>,
    /// How many of them are new to us.
    pub unread: usize,
    /// The time now, in minutes since 1970.
    pub minute: u64,
    /// Messages that arrived but could not be opened.
    pub unreadable: u32,
    pub standing: Standing,
    /// Whether we asked at their public address, and have no answer yet.
    pub asked: bool,
    pub checked: Option<Checked>,
    pub mode: Mode,
    /// The name that we told them, empty for none, or `None` if we do not know.
    pub told: Option<String>,
    /// Which of our pictures they have (ADR-0062).
    pub given_picture: Given,
    /// When they gave us the picture that we keep, or `None`.
    pub portrait: Option<u64>,
    /// The contact who introduced them.
    pub introduced_by: Option<ChatId>,
    /// People whom they want us to meet.
    pub suggestions: Vec<Suggestion>,
    /// Whether they are told that messages arrived.
    pub receipts: bool,
    /// Whether calls with them are allowed here.
    pub calls: bool,
    /// The call with them, if one rings or runs.
    pub call: Option<Phase>,
    pub labels: Labels,
    /// How long messages stay.
    pub wishes: Wishes,
    pub obstacle: Option<Obstacle>,
    /// News about their account, shown between the messages.
    pub lines: Vec<Line>,
    pub devices: Devices,
    /// Devices that seem to run twice (ADR-0072).
    pub copies: Copies,
}

/// Devices that seem to run twice, for example because someone copied one (ADR-0072).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Copies {
    /// Why the chat is blocked, if it is.
    pub block: Block,
    /// Our own devices that seem to run twice and wrote to this chat, by a short name.
    pub own: Vec<String>,
}

/// Why a blocked chat is blocked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Block {
    /// Two different versions of their account exist.
    #[default]
    Conflict,
    /// One of their devices seems to run twice, for example because someone copied it (ADR-0072).
    Copy,
}

/// What we know is missing about a contact's list of devices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Devices {
    #[default]
    Known,
    /// They named a newer list than we have, and we wait for it.
    Awaited,
    /// Their list is so old that only their main device is written to.
    Old,
}

impl Chat {
    /// What to call this person where a name is needed.
    pub(crate) fn title(&self) -> &str {
        if self.name.is_empty() {
            tr!("public.stranger")
        } else {
            &self.name
        }
    }

    pub(crate) fn is_public(&self) -> bool {
        self.with.account == Account::Public
    }

    /// How many minutes ago a message was written. Its author chose the time, so it can be in the future.
    pub(crate) const fn age(&self, message: &Message) -> u64 {
        self.minute.saturating_sub(message.at / 60_000)
    }

    /// Whether something here waits for us.
    pub(crate) fn is_new(&self) -> bool {
        self.unread > 0
            || self.is_for_later()
            || self.standing == Standing::Requested
            || !self.suggestions.is_empty()
    }

    pub(crate) const fn is_for_later(&self) -> bool {
        self.labels.has(Label::Unread)
    }

    pub(crate) const fn is_archived(&self) -> bool {
        self.labels.has(Label::Archived)
    }

    /// Requests are first, then pinned chats, and then chats without a message, because they have just begun.
    fn place(&self) -> (bool, bool, Option<Reverse<u64>>) {
        // Otherwise someone could stay at the top with a time in the future.
        let latest = (self.minute + 1) * 60_000;
        let last = self.messages.last();
        let last = last.map(|message| Reverse(message.at.min(latest)));
        let is_pinned = self.labels.has(Label::Pinned);
        (self.standing != Standing::Requested, !is_pinned, last)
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
        let open = self.open.filter(|_| {
            self.panel == Panel::Chat && self.seen.attention == Attention::Here && self.sees_area()
        });
        let chat = self.chats.iter_mut().find(|chat| Some(chat.with) == open);
        let (Some(chat), Some(backend)) = (chat, &mut self.backend) else {
            return;
        };
        if chat.unread > 0 || chat.is_for_later() {
            backend.mark_read(chat.with);
            chat.labels = chat.labels.with(Label::Unread, false);
            chat.unread = 0;
        }
    }

    /// The window got the focus, or lost it.
    pub fn set_focused(&mut self, focused: bool) {
        self.seen.attention = if focused {
            Attention::Here
        } else {
            Attention::Elsewhere
        };
        self.look();
    }
}
