// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What is on the screen, and what happens when a person acts.

use crate::backend::{Backend, Connect};
use crate::changing::Change;
use crate::chat_id::{Account, ChatId};
use crate::chats::{self, Chat};
use crate::checks::Refused;
use crate::finding::Finding;
use crate::inputs::Input;
use crate::invites::Unused;
use crate::noting::Purpose;
use crate::opening::Once;
use crate::public::Public;
use crate::renew;
use crate::searching::Wanted;
use crate::sharing::Sharing;
use crate::sound::{Draft, Playing};
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::{Habits, Message, Suggestion, Way};
use rune::{Pixels, SecretInput, TextEdit};

/// What the main area shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Panel {
    #[default]
    Chat,
    /// Nothing, after a chat was closed.
    Away,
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
    Practice(crate::practising::Practice),
    /// Our own name, and who knows it.
    Me,
    /// The question to whom we introduce the open contact.
    Introduce,
    /// The names for introducing the open contact to this one.
    IntroduceTo(ChatId),
    /// The question whether to meet someone whom the open contact suggests.
    Meet(Suggestion),
    /// Our public address, or the question whether to open one.
    Public,
    /// The question whether to replace the public address.
    Replace,
    /// The question whether to give up the public address.
    GiveUp,
    /// Settings for the open contact.
    About,
    /// The question whether to delete the open chat.
    Delete,
    /// The question whether the person asked a blocked contact in another way, and unblocks the chat.
    Unblock,
    /// The question whether the open chat may go around Tor.
    Direct,
    /// A picture from the open chat.
    Picture(EventId),
    /// The question to whom this message is forwarded, and the answer so far.
    Forward(EventId, Vec<ChatId>),
    /// What can be seen only now.
    Once,
    /// The chosen picture, before it is sent to this chat.
    SendPicture(ChatId),
    /// The question which place is sent to this chat.
    Place(ChatId),
    /// The form for a new passphrase, and how its change goes.
    NewPassphrase,
    /// The passphrase that lets the keychain open the chats.
    SystemUnlock,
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
    /// The passphrase in use, to change it.
    pub current: SecretInput,
    pub change: Option<Change>,
    pub draft: TextEdit,
    /// Who the next invite is for.
    pub guest_name: TextEdit,
    pub contact_name: TextEdit,
    /// What the author of an invite is told about us.
    pub own_name: TextEdit,
    /// What we tell two people about each other.
    pub first_name: TextEdit,
    pub second_name: TextEdit,
    /// Our name for people who ask at the public address.
    pub public_name: TextEdit,
    pub public: Option<Public>,
    /// How many given-up public addresses the relay may still show. No view shows it.
    pub taking_down: usize,
    /// People whom we look for at their public addresses.
    pub wanted: Vec<Wanted>,
    pub invite: TextEdit,
    pub invites: Vec<Unused>,
    /// The code that the open contact told us.
    pub code: TextEdit,
    pub practice_code: TextEdit,
    pub own_code: String,
    /// The picture of `own_code` that the other person scans.
    pub own_scan: Pixels,
    /// The stranger whose own name is shown.
    pub revealed: Option<ChatId>,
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
    /// See [`crate::Album::looks`].
    pub(crate) looks: u64,
    /// Our recording that was not sent yet.
    pub recording: Option<Draft>,
    pub playing: Option<Playing>,
    /// The message whose menu is open.
    pub marked: Option<EventId>,
    pub purpose: Option<Purpose>,
    pub once: Once,
    pub sharing: Sharing,
    pub finding: Finding,
    /// The message that we jumped to.
    pub found: Option<EventId>,
    /// Whether there are saved chats to unlock.
    pub locked: bool,
    pub habits: Habits,
    /// When someone used the app the last time, in seconds since 1970.
    pub used_at: u64,
    /// Our own name.
    pub me: String,
    pub(crate) attention: Attention,
    pub chats: Vec<Chat>,
    pub open: Option<ChatId>,
    /// The fewest characters of a new passphrase.
    pub(crate) shortest: usize,
    pub(crate) connect: Connect,
    pub(crate) backend: Option<Box<dyn Backend>>,
}

impl Screen {
    /// `locked` says whether there are saved chats that need their passphrase. `shortest` is the fewest characters of a new one.
    #[must_use]
    #[expect(clippy::too_many_lines, reason = "a line for each field")]
    pub fn new(connect: Connect, locked: bool, shortest: usize) -> Self {
        Self {
            name: TextEdit::default(),
            relay: TextEdit::default(),
            passphrase: SecretInput::empty().single_line(),
            repeated: SecretInput::empty().single_line(),
            current: SecretInput::empty().single_line(),
            change: None,
            draft: TextEdit::default(),
            guest_name: TextEdit::default(),
            contact_name: TextEdit::default(),
            own_name: TextEdit::default(),
            first_name: TextEdit::default(),
            second_name: TextEdit::default(),
            public_name: TextEdit::default(),
            public: None,
            taking_down: 0,
            wanted: Vec::new(),
            invite: TextEdit::default(),
            invites: Vec::new(),
            code: TextEdit::default(),
            practice_code: TextEdit::default(),
            own_code: String::new(),
            own_scan: Pixels::new(),
            revealed: None,
            panel: Panel::Chat,
            problem: None,
            tried: false,
            refused: None,
            tip: None,
            unsaved: None,
            tor_missing: false,
            looks: 0,
            recording: None,
            playing: None,
            marked: None,
            purpose: None,
            once: Once::default(),
            sharing: Sharing::default(),
            finding: Finding::default(),
            found: None,
            locked,
            habits: Habits::default(),
            used_at: 0,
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

    /// What a picture or a recording in the open chat holds. It may wait for the disk.
    #[must_use]
    pub fn bytes(&self, message: &Message) -> Option<Vec<u8>> {
        self.backend.as_ref()?.bytes(self.open?, message)
    }

    /// Fetches the chats. Returns whether anything changed.
    pub fn refresh(&mut self) -> bool {
        let Some(backend) = &mut self.backend else {
            return false;
        };
        let mut chats = backend.chats();
        backend.tidy(&chats);
        chats::sort(&mut chats);
        let changed = [
            renew(&mut self.chats, chats),
            renew(&mut self.invites, backend.invites()),
            renew(&mut self.public, backend.public()),
            renew(&mut self.taking_down, backend.taking_down()),
            renew(&mut self.wanted, backend.wanted()),
            renew(&mut self.me, backend.name(Account::Private)),
            renew(&mut self.habits, backend.habits()),
            renew(&mut self.unsaved, backend.problem()),
            renew(&mut self.looks, backend.looks()),
            renew(&mut self.recording, backend.draft()),
            renew(&mut self.playing, backend.playing()),
            renew(&mut self.tor_missing, backend.is_tor_missing()),
            renew(&mut self.change, backend.change()),
        ];
        self.changed();
        if !changed.contains(&true) {
            return false;
        }
        if self.open_chat().is_none() {
            let mut chats = self.chats.iter().filter(|chat| !chat.is_archived());
            self.open = chats.next().map(|chat| chat.with);
        }
        self.look();
        true
    }

    pub(crate) fn show(&mut self, panel: Panel) {
        match (&self.panel, &mut self.backend) {
            (Panel::SendPicture(_), Some(backend)) => {
                backend.put_back();
                self.once.picture = false;
            }
            (Panel::Once, Some(backend)) => {
                backend.close_once();
                self.playing = backend.playing();
            }
            _ => {}
        }
        self.panel = panel;
        self.sharing = Sharing::default();
        self.problem = None;
        self.tried = false;
        self.tip = None;
    }

    pub(crate) fn show_chat(&mut self, with: ChatId) {
        if self.open.replace(with) != Some(with) {
            // What was typed for one person must not end up with another.
            self.contact_name = TextEdit::default();
            self.forget_marks();
        }
        self.found = None;
        self.show(Panel::Chat);
        self.hush();
        self.look();
    }
}
