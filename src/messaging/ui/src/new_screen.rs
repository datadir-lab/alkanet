// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! An empty screen, before anything is opened.

use crate::backend::Connect;
use crate::finding::Finding;
use crate::joining::Starting;
use crate::opening::Once;
use crate::screen::{Attention, Panel, Screen};
use crate::sharing::Sharing;
use alkanet_messaging_core::Habits;
use rune::{SecretInput, TextEdit};

impl Screen {
    /// `locked` says whether there are saved chats that need their passphrase. `shortest` is the fewest characters of a new one.
    #[must_use]
    #[allow(clippy::too_many_lines, reason = "one-line-per-field")]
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
            own_code: crate::scan_code::OwnCode::default(),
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
            starting: Starting::Invite,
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
}
