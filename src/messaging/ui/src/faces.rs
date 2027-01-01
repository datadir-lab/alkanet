// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Choosing who gets our picture, and showing the pictures of others. See ADR-0062.

use crate::chat_id::Account;
use crate::chats::Chat;
use crate::parts::{face, note, quiet_button, section, warning};
use crate::pictures::Look;
use crate::screen::Screen;
use crate::tr;
use alkanet_messaging_core::Given;
use alkanet_pictures_core::Trouble;
use rune::tok::Theme;
use rune::{El, FileDialogOptions, Tx, col, row};
use std::path::Path;

/// What became of the file that was chosen last as our picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceChoice {
    /// It is being cleaned.
    Cleaning,
    /// It cannot be our picture.
    Failed(Trouble),
    /// It was cleaned, but could not be kept.
    NotSaved,
}

impl Screen {
    /// A contact's picture in the ring of their colour, or their letter. A locked app has no backend, so it shows
    /// no pictures (ADR-0049).
    pub(crate) fn face_of(&self, chat: &Chat, size: f32) -> El {
        let look = chat
            .portrait
            .and_then(|at| self.backend.as_ref()?.face(chat.with, at));
        let pixels = match &look {
            Some(Look::Ready(pixels)) => Some(pixels),
            _ => None,
        };
        face(chat.title(), chat.color(), size, pixels)
    }

    /// Our own picture in an account, or our letter.
    pub(crate) fn own_face(&self, account: Account, size: f32) -> El {
        let look = self
            .backend
            .as_ref()
            .and_then(|backend| backend.own_face(account));
        let pixels = match &look {
            Some(Look::Ready(pixels)) => Some(pixels),
            _ => None,
        };
        face(&self.me, 0, size, pixels)
    }

    fn choose_face(_: &mut Self, tx: &mut Tx) {
        let kinds = ["jpg", "jpeg", "png"].map(str::to_owned).to_vec();
        let options = FileDialogOptions {
            title: tr!("face.choose").to_owned(),
            filters: vec![(tr!("picture.kinds").to_owned(), kinds)],
            add_to_recent: false,
            ..FileDialogOptions::default()
        };
        tx.open_file(options, |screen: &mut Self, file, _| {
            if let Ok(Some(file)) = file {
                screen.choose_own_face(&file);
            }
        });
    }

    /// Makes a file our picture, once it is cleaned.
    pub fn choose_own_face(&mut self, file: &Path) {
        if let Some(backend) = &mut self.backend {
            backend.choose_face(Account::Private, file);
        }
    }

    fn give_picture(&mut self, is_given: bool) {
        let Some(with) = self.open else {
            return;
        };
        if self
            .attempt(|backend| backend.give_picture(with, is_given))
            .is_some()
        {
            self.problem = None;
            self.refresh();
        }
    }
}

/// The button to choose our picture, and why the last file did not become it. Nobody gets it before we say so.
pub fn choose(screen: &Screen, theme: &Theme) -> El {
    let choose = quiet_button("choose-face", tr!("face.choose"), theme);
    let area = col()
        .gap(8.0)
        .child(note(tr!("face.text"), theme))
        .child(row().child(choose.on_press(Screen::choose_face)));
    let choice = screen
        .backend
        .as_ref()
        .and_then(|backend| backend.face_choice(Account::Private));
    match choice.and_then(why_not) {
        Some(why) => area.child(warning(why.to_owned()).key("face-trouble")),
        None => area,
    }
}

/// Never the name of the file, because people share pictures of the screen.
fn why_not(choice: FaceChoice) -> Option<&'static str> {
    match choice {
        FaceChoice::Cleaning => None,
        FaceChoice::Failed(Trouble::Unknown) => Some(tr!("face.cannot-use")),
        FaceChoice::Failed(Trouble::TooLarge | Trouble::Slow) => Some(tr!("face.too-large")),
        FaceChoice::Failed(Trouble::Broken) => Some(tr!("picture.broken")),
        FaceChoice::Failed(Trouble::Missing) => Some(tr!("picture.no-helper")),
        FaceChoice::NotSaved => Some(tr!("face.not-saved")),
    }
}

/// Which of our pictures a contact has.
pub fn has(chat: &Chat, version: u64) -> String {
    let name = &chat.name;
    match chat.given_picture {
        Given::Unknown => tr!("face.unknown", name = name),
        Given::Nothing => tr!("face.none", name = name),
        Given::Picture(given) if given == version => tr!("face.current", name = name),
        Given::Picture(_) => tr!("face.older", name = name),
    }
}

/// What the open contact has of our picture, and how to change it.
pub fn give(screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let version = screen
        .backend
        .as_ref()
        .map_or(0, |backend| backend.picture_version(chat.with.account));
    let give = quiet_button("give-face", tr!("face.give"), theme);
    let mut buttons = row()
        .gap(8.0)
        .child(give.on_press(|screen: &mut Screen| screen.give_picture(true)));
    if !matches!(chat.given_picture, Given::Nothing) {
        let take = quiet_button("take-face", tr!("face.take"), theme);
        buttons = buttons.child(take.on_press(|screen: &mut Screen| screen.give_picture(false)));
    }
    section(tr!("about.faces"), theme)
        .child(note(has(chat, version), theme).key("has-face"))
        .child(note(tr!("face.kept"), theme))
        .child(buttons)
}
