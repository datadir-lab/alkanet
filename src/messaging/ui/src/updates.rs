// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Updates for chosen contacts, which stay one day: what the running client offers, and what a person does with
//! them. See ADR-0066.

use crate::chat_id::ChatId;
use crate::screen::{Panel, Screen};
use crate::tr;
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::Message;
use rune::{FileDialogOptions, TextEdit, Tx};
use std::path::Path;

/// One update as it is shown. Nothing says who looked at it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub id: EventId,
    /// Who wrote it, or `None` if we did.
    pub from: Option<ChatId>,
    /// What its author calls themselves, or our name for them.
    pub name: String,
    /// Minutes since it was written, and until it disappears.
    pub age: u64,
    pub left: u64,
    /// Empty if it is a picture.
    pub text: String,
    /// The chat and the message there that holds the picture, if it is one.
    pub picture: Option<(ChatId, Message)>,
    /// Of ours: how many of the chosen contacts got it, and how many were chosen.
    pub delivered: usize,
    pub sent_to: usize,
}

/// What the Updates page holds.
#[derive(Debug, Default)]
pub struct Posting {
    pub text: TextEdit,
    pub updates: Vec<Shown>,
    pub chosen: Vec<ChatId>,
    /// Whether a picture was chosen, and waits to be posted.
    pub has_picture: bool,
}

/// The part of the running client that knows updates. Errors are sentences for people.
pub trait Updating {
    /// Newest first.
    fn updates(&self) -> Vec<Shown>;
    /// Who gets our updates. Nobody at first.
    fn audience(&self) -> Vec<ChatId>;
    /// # Errors
    /// If they have not accepted us, or too many are chosen.
    fn set_audience(&mut self, with: ChatId, chosen: bool) -> Result<(), String>;
    /// # Errors
    /// If nobody is chosen, or the text is too long.
    fn post(&mut self, text: &str) -> Result<(), String>;
    /// Posts the picture that was chosen with [`crate::Album::choose`], without what it says about its origin.
    ///
    /// # Errors
    /// If nobody is chosen, or it is not ready or no picture.
    fn post_chosen(&mut self) -> Result<(), String>;
    /// # Errors
    /// If it is gone already.
    fn take_back_update(&mut self, id: EventId) -> Result<(), String>;
    /// # Errors
    /// If there is no such contact.
    fn hide_updates(&mut self, with: ChatId, hidden: bool) -> Result<(), String>;
}

impl Screen {
    pub(crate) fn show_updates(&mut self) {
        self.show(Panel::Updates);
        self.refresh();
    }

    pub(crate) fn post(&mut self) {
        let text = self.sharing.posting.text.text.trim().to_owned();
        self.tried = true;
        if text.is_empty() {
            return;
        }
        if self.attempt(|backend| backend.post(&text)).is_some() {
            self.sharing.posting.text = TextEdit::default();
            self.tried = false;
        }
        self.refresh();
    }

    /// Shows the picture before it is posted.
    pub fn choose_for_update(&mut self, file: &Path) {
        if let Some(backend) = &mut self.backend {
            backend.choose(file);
            self.sharing.posting.has_picture = true;
        }
    }

    pub(crate) fn post_picture(&mut self) {
        if self.attempt(|backend| backend.post_chosen()).is_some() {
            self.sharing.posting.has_picture = false;
            if let Some(backend) = &mut self.backend {
                backend.put_back();
            }
        }
        self.refresh();
    }

    pub(crate) fn toggle_chosen(&mut self, with: ChatId) {
        let chosen = !self.sharing.posting.chosen.contains(&with);
        self.problem = None;
        self.attempt(|backend| backend.set_audience(with, chosen));
        self.refresh();
    }

    pub(crate) fn take_back_update(&mut self, id: EventId) {
        self.attempt(|backend| backend.take_back_update(id));
        self.refresh();
    }

    pub(crate) fn hide_updates(&mut self, with: ChatId) {
        self.attempt(|backend| backend.hide_updates(with, true));
        self.refresh();
    }
}

/// Lets the person choose a picture for everyone chosen.
pub(crate) fn choose_picture(tx: &mut Tx) {
    let kinds = ["jpg", "jpeg", "png"].map(str::to_owned).to_vec();
    let options = FileDialogOptions {
        title: tr!("picture.choose").to_owned(),
        filters: vec![(tr!("picture.kinds").to_owned(), kinds)],
        // Otherwise the system keeps a list of what was sent.
        add_to_recent: false,
        ..FileDialogOptions::default()
    };
    tx.open_file(options, move |screen: &mut Screen, file, _| {
        if let Ok(Some(file)) = file {
            screen.choose_for_update(&file);
        }
    });
}
