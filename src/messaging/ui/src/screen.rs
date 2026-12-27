// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What is on the screen, and what happens when a person acts.

use crate::backend::{Backend, Connect};
use crate::chats;
use crate::checking::Checked;
use crate::checks::Refused;
use crate::inputs::Input;
use crate::invites::Unused;
use alkanet_crypto_core::Identity;
use alkanet_messaging_core::{Doubt, Message, Obstacle, Standing, Suggestion, Way};
use alkanet_routes_core::Mode;
use rune::{SecretInput, TextEdit};

/// One contact and the messages with them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chat {
    pub with: Identity,
    /// What we call this person.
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
    pub checked: Option<Checked>,
    pub mode: Mode,
    /// The name that we told them, empty for none, or `None` if we do not know.
    pub told: Option<String>,
    /// The contact who introduced them.
    pub introduced_by: Option<Identity>,
    /// People whom they want us to meet.
    pub suggestions: Vec<Suggestion>,
    /// Whether they are told that messages arrived.
    pub receipts: bool,
    pub obstacle: Option<Obstacle>,
}

/// What the main area shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Panel {
    #[default]
    Chat,
    /// The ways to start a chat, and the invites that were not used yet.
    New,
    /// The question who an invite is for.
    Invite,
    /// An invite that we made. It is also on the clipboard.
    NewInvite(String),
    /// The form to use an invite.
    UseInvite,
    /// The question how we talk to the open contact.
    HowToCheck,
    /// The codes to compare.
    Check(Way),
    /// The codes were different.
    Different(Way),
    /// Our own name, and who knows it.
    Me,
    /// The question to whom we introduce the open contact.
    Introduce,
    /// The names for introducing the open contact to this one.
    IntroduceTo(Identity),
    /// The question whether to meet someone whom the open contact suggests.
    Meet(Suggestion),
    /// Settings for the open contact.
    About,
    /// The question whether to delete the open chat.
    Delete,
    /// The question whether the open chat may go around Tor.
    Direct,
}

/// Which window has the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Attention {
    Here,
    Elsewhere,
}

pub struct Screen {
    pub name: TextEdit,
    pub relay: TextEdit,
    pub passphrase: SecretInput,
    pub repeated: SecretInput,
    pub draft: TextEdit,
    /// Who the next invite is for.
    pub guest_name: TextEdit,
    pub contact_name: TextEdit,
    /// What the author of an invite is told about us.
    pub own_name: TextEdit,
    /// What we tell two people about each other.
    pub first_name: TextEdit,
    pub second_name: TextEdit,
    pub invite: TextEdit,
    pub invites: Vec<Unused>,
    /// The code that the open contact told us.
    pub code: TextEdit,
    pub own_code: String,
    /// The stranger whose own name is shown.
    pub revealed: Option<Identity>,
    pub panel: Panel,
    pub problem: Option<String>,
    /// Whether the person has used the form, so that its problems are shown.
    pub tried: bool,
    pub(crate) refused: Option<Refused>,
    /// The field whose explanation is open.
    pub tip: Option<Input>,
    /// Why changes cannot be saved at the moment.
    pub unsaved: Option<String>,
    pub tor_missing: bool,
    /// Whether there are saved chats to unlock.
    pub locked: bool,
    /// Our own name.
    pub me: String,
    pub(crate) attention: Attention,
    pub chats: Vec<Chat>,
    pub open: Option<Identity>,
    /// The fewest characters of a new passphrase.
    pub(crate) shortest: usize,
    pub(crate) connect: Connect,
    pub(crate) backend: Option<Box<dyn Backend>>,
}

impl Screen {
    /// `locked` says whether there are saved chats that need their passphrase. `shortest` is the fewest characters of a new one.
    #[must_use]
    pub fn new(connect: Connect, locked: bool, shortest: usize) -> Self {
        Self {
            name: TextEdit::default(),
            relay: TextEdit::default(),
            passphrase: SecretInput::empty().single_line(),
            repeated: SecretInput::empty().single_line(),
            draft: TextEdit::default(),
            guest_name: TextEdit::default(),
            contact_name: TextEdit::default(),
            own_name: TextEdit::default(),
            first_name: TextEdit::default(),
            second_name: TextEdit::default(),
            invite: TextEdit::default(),
            invites: Vec::new(),
            code: TextEdit::default(),
            own_code: String::new(),
            revealed: None,
            panel: Panel::Chat,
            problem: None,
            tried: false,
            refused: None,
            tip: None,
            unsaved: None,
            tor_missing: false,
            locked,
            me: String::new(),
            attention: Attention::Here,
            chats: Vec::new(),
            open: None,
            shortest,
            connect,
            backend: None,
        }
    }

    #[must_use]
    pub fn is_connected(&self) -> bool {
        self.backend.is_some()
    }

    #[must_use]
    pub fn open_chat(&self) -> Option<&Chat> {
        self.chats.iter().find(|chat| Some(chat.with) == self.open)
    }

    /// Fetches the chats. Returns whether anything changed.
    pub fn refresh(&mut self) -> bool {
        let Some(backend) = &self.backend else {
            return false;
        };
        let mut chats = backend.chats();
        chats::sort(&mut chats);
        self.me = backend.me();
        let now = (
            (chats, backend.invites()),
            (backend.problem(), backend.is_tor_missing()),
        );
        let shown = (
            (&self.chats, &self.invites),
            (&self.unsaved, &self.tor_missing),
        );
        if ((&now.0.0, &now.0.1), (&now.1.0, &now.1.1)) == shown {
            return false;
        }
        ((self.chats, self.invites), (self.unsaved, self.tor_missing)) = now;
        if self.open_chat().is_none() {
            self.open = self.chats.first().map(|chat| chat.with);
        }
        self.look();
        true
    }

    /// Deletes the open chat, after the person confirmed it.
    pub(crate) fn delete(&mut self) {
        let Some(with) = self.open else {
            return;
        };
        if self.attempt(|backend| backend.forget(with)).is_some() {
            self.draft = TextEdit::default();
            self.open = None;
            self.refresh();
            self.show(Panel::Chat);
        }
    }

    /// More protection applies at once. Less of it needs a confirmation first, see [`Panel::Direct`].
    pub(crate) fn set_mode(&mut self, mode: Mode) {
        let Some(with) = self.open else {
            return;
        };
        if self
            .attempt(|backend| backend.set_mode(with, mode))
            .is_some()
        {
            self.refresh();
            self.show(Panel::Chat);
        }
    }

    pub(crate) fn show(&mut self, panel: Panel) {
        self.panel = panel;
        self.problem = None;
        self.tried = false;
        self.tip = None;
    }

    pub(crate) fn show_chat(&mut self, with: Identity) {
        self.open = Some(with);
        self.show(Panel::Chat);
        self.look();
    }

    pub(crate) fn send(&mut self) {
        let text = self.draft.text.trim().to_owned();
        let Some(to) = self.open.filter(|_| !text.is_empty()) else {
            return;
        };
        if self.attempt(|backend| backend.write(to, &text)).is_some() {
            self.draft = TextEdit::default();
            self.problem = None;
            self.refresh();
        }
    }

    /// Runs an action, and shows what went wrong. What the person typed stays.
    pub(crate) fn attempt<T>(
        &mut self,
        action: impl FnOnce(&mut dyn Backend) -> Result<T, String>,
    ) -> Option<T> {
        let backend = self.backend.as_mut()?;
        action(backend.as_mut())
            .map_err(|problem| self.problem = Some(problem))
            .ok()
    }
}
