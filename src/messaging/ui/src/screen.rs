// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What is on the screen, and what happens when a person acts.

use alkanet_crypto_core::Identity;
use alkanet_messaging_core::{Message, Obstacle, Standing};
use alkanet_routes_core::Mode;
use rune::{SecretInput, TextEdit, Tx};

const INCOMPLETE_RELAY: &str =
    "The relay address is not complete. It ends with # and 64 digits and letters.";

/// One contact and the messages with them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chat {
    pub with: Identity,
    pub name: String,
    pub messages: Vec<Message>,
    /// Messages that arrived but could not be opened.
    pub unreadable: u32,
    pub standing: Standing,
    pub mode: Mode,
    pub obstacle: Option<Obstacle>,
}

/// The running client. Errors are sentences for people.
pub trait Backend {
    fn chats(&self) -> Vec<Chat>;

    /// # Errors
    /// If keys cannot be created.
    fn invite(&mut self) -> Result<String, String>;

    /// # Errors
    /// If the invite is damaged or was used by us before.
    fn accept(&mut self, name: &str, invite: &str) -> Result<Identity, String>;

    /// # Errors
    /// If the text is too long, or the contact is unknown.
    fn write(&mut self, to: Identity, text: &str) -> Result<(), String>;

    /// # Errors
    /// If there is nothing to compare yet.
    fn safety_number(&mut self, contact: Identity) -> Result<String, String>;

    /// Changes how messages with this contact travel.
    ///
    /// # Errors
    /// If the contact is unknown.
    fn set_mode(&mut self, contact: Identity, mode: Mode) -> Result<(), String>;

    /// Whether Tor was needed, and did not answer.
    fn is_tor_missing(&self) -> bool;

    /// Deletes the contact and the chat for good.
    ///
    /// # Errors
    /// If the contact is unknown.
    fn forget(&mut self, contact: Identity) -> Result<(), String>;

    /// Why changes cannot be saved at the moment, if they cannot.
    fn problem(&self) -> Option<String>;
}

/// What the first screen asked for. Without saved chats, all of it is new. Otherwise only the passphrase
/// matters.
pub struct Start<'a> {
    pub name: &'a str,
    pub relay: &'a str,
    pub passphrase: &'a str,
}

/// Opens the saved chats, or creates them.
pub type Connect = Box<dyn Fn(&Start<'_>) -> Result<Box<dyn Backend>, String>>;

/// What the main area shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Panel {
    #[default]
    Chat,
    /// An invite that we made. It is also on the clipboard.
    NewInvite(String),
    /// The form to use an invite.
    UseInvite,
    /// The number to compare with the open contact.
    Safety(String),
    /// The question whether to delete the open chat.
    Delete,
    /// The question whether the open chat may go around Tor.
    Direct,
}

pub struct Screen {
    pub name: TextEdit,
    pub relay: TextEdit,
    pub passphrase: SecretInput,
    pub repeated: SecretInput,
    pub draft: TextEdit,
    pub contact_name: TextEdit,
    pub invite: TextEdit,
    pub panel: Panel,
    pub problem: Option<String>,
    /// Why changes cannot be saved at the moment.
    pub unsaved: Option<String>,
    pub tor_missing: bool,
    /// Whether there are saved chats to unlock.
    pub locked: bool,
    pub chats: Vec<Chat>,
    pub open: Option<Identity>,
    connect: Connect,
    backend: Option<Box<dyn Backend>>,
}

impl Screen {
    /// `locked` says whether there are saved chats that need their passphrase.
    #[must_use]
    pub fn new(connect: Connect, locked: bool) -> Self {
        Self {
            name: TextEdit::default(),
            relay: TextEdit::default(),
            passphrase: SecretInput::empty().single_line(),
            repeated: SecretInput::empty().single_line(),
            draft: TextEdit::default(),
            contact_name: TextEdit::default(),
            invite: TextEdit::default(),
            panel: Panel::Chat,
            problem: None,
            unsaved: None,
            tor_missing: false,
            locked,
            chats: Vec::new(),
            open: None,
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
        let (chats, unsaved) = (backend.chats(), backend.problem());
        let tor_missing = backend.is_tor_missing();
        if chats == self.chats && unsaved == self.unsaved && tor_missing == self.tor_missing {
            return false;
        }
        (self.chats, self.unsaved, self.tor_missing) = (chats, unsaved, tor_missing);
        if self.open_chat().is_none() {
            self.open = self.chats.first().map(|chat| chat.with);
        }
        true
    }

    /// Opens the client with what is in the form.
    pub fn start(&mut self) {
        let (name, relay) = (self.name.text.trim(), self.relay.text.trim());
        if !self.locked && (name.is_empty() || relay.is_empty()) {
            self.problem = Some("Please enter a name and a relay.".to_owned());
            return;
        }
        if !self.locked && alkanet_routes_core::key(relay).is_none() {
            self.problem = Some(INCOMPLETE_RELAY.to_owned());
            return;
        }
        if !self.locked && !self.passphrase.ct_eq(&self.repeated) {
            self.problem = Some("The two passphrases are different.".to_owned());
            return;
        }
        let opened = self.passphrase.expose_secret(|passphrase| {
            (self.connect)(&Start {
                name,
                relay,
                passphrase,
            })
        });
        match opened {
            Ok(backend) => {
                self.backend = Some(backend);
                self.problem = None;
                self.passphrase.clear();
                self.repeated.clear();
                self.refresh();
            }
            Err(problem) => self.problem = Some(problem),
        }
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
    }

    pub(crate) fn show_chat(&mut self, with: Identity) {
        self.open = Some(with);
        self.show(Panel::Chat);
    }

    pub(crate) fn make_invite(&mut self, tx: &mut Tx) {
        if let Some(invite) = self.attempt(|backend| backend.invite()) {
            tx.copy(invite.clone());
            self.show(Panel::NewInvite(invite));
        }
    }

    pub(crate) fn use_invite(&mut self) {
        let (name, invite) = (self.contact_name.text.trim(), self.invite.text.trim());
        if name.is_empty() || invite.is_empty() {
            self.problem = Some("Please enter a name and paste the invite.".to_owned());
            return;
        }
        let (name, invite) = (name.to_owned(), invite.to_owned());
        if let Some(with) = self.attempt(|backend| backend.accept(&name, &invite)) {
            self.contact_name = TextEdit::default();
            self.invite = TextEdit::default();
            self.refresh();
            self.show_chat(with);
        }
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

    pub(crate) fn compare(&mut self) {
        let Some(with) = self.open else {
            return;
        };
        if let Some(number) = self.attempt(|backend| backend.safety_number(with)) {
            self.show(Panel::Safety(number));
        }
    }

    /// Runs an action, and shows what went wrong. What the person typed stays.
    fn attempt<T>(
        &mut self,
        action: impl FnOnce(&mut dyn Backend) -> Result<T, String>,
    ) -> Option<T> {
        let backend = self.backend.as_mut()?;
        action(backend.as_mut())
            .map_err(|problem| self.problem = Some(problem))
            .ok()
    }
}
