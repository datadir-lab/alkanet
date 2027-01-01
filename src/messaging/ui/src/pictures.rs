// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures in chats: choosing one, looking at it before it is sent, and showing what arrived. See ADR-0041.

use crate::chat_id::{Account, ChatId};
use crate::faces::FaceChoice;
use crate::opening::{self, Once};
use crate::parts::{button, heading, note, quiet_button, warning};
use crate::screen::{Panel, Screen};
use crate::signs::PICTURE;
use crate::tr;
use alkanet_messaging_core::{Attachment, Message};
use alkanet_pictures_core::Trouble;
use rune::tok::Theme;
use rune::{El, FileDialogOptions, Pixels, SurfaceFit, Tx, col, row};
use std::path::Path;

/// How large a picture is needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    InChat,
    Large,
    /// The picture of a person, in a small round place (ADR-0062).
    Face,
}

/// What can be seen of a picture now.
#[derive(Clone)]
pub enum Look {
    /// It is being decoded.
    Soon,
    Ready(Pixels),
    Never(Trouble),
}

/// Where decoded pictures come from. Nothing here waits.
pub trait Album {
    /// A picture that arrived whole. Starts to decode it if nobody has yet.
    fn look(&self, chat: ChatId, message: &Message, size: Size) -> Look;

    /// Grows whenever a picture can be seen that could not be before.
    fn looks(&self) -> u64;

    /// Prepares a file of our own for sending.
    fn choose(&mut self, file: &Path);

    /// What the chosen picture will look like for others.
    fn chosen(&self) -> Option<Look>;

    /// Forgets the chosen picture.
    fn put_back(&mut self);

    /// Sends the chosen picture, perhaps so that it can be opened once.
    ///
    /// # Errors
    /// If it is not ready, or the contact is unknown or blocked.
    fn send_chosen(&mut self, to: ChatId, is_once: bool) -> Result<(), String>;

    /// The picture that a contact gave us, decoded for a small round place (ADR-0062). `None` if there is none
    /// to show, so that the letter stays.
    fn face(&self, _chat: ChatId, _given_at: u64) -> Option<Look> {
        None
    }

    /// Our own picture in an account, as contacts would see it.
    fn own_face(&self, _account: Account) -> Option<Look> {
        None
    }

    /// Changes whenever our picture in that account changes.
    fn picture_version(&self, _account: Account) -> u64 {
        0
    }

    /// Makes a file of our own the picture of an account. Nobody is told.
    fn choose_face(&mut self, _account: Account, _file: &Path) {}

    /// What became of the last file chosen as the picture of an account. `None` once it is the picture.
    fn face_choice(&self, _account: Account) -> Option<FaceChoice> {
        None
    }

    /// What a picture or a recording holds, read now from where it is kept (ADR-0054). Screens do not call this,
    /// because it may wait for the disk.
    fn bytes(&self, _chat: ChatId, _message: &Message) -> Option<Vec<u8>> {
        None
    }
}

/// The longest sides of a picture in a chat.
const WIDEST: f32 = 280.0;
const HIGHEST: f32 = 300.0;
/// Fits into the smallest window, together with the button to send.
const PREVIEW: (f32, f32) = (320.0, 190.0);
/// Older pictures are decoded only when someone presses them.
pub const NEWEST: usize = 40;

impl Screen {
    /// Lets the person choose a file for the open chat.
    pub(crate) fn attach(&mut self, tx: &mut Tx) {
        let Some(to) = self.open else {
            return;
        };
        let kinds = ["jpg", "jpeg", "png"].map(str::to_owned).to_vec();
        let options = FileDialogOptions {
            title: tr!("picture.choose").to_owned(),
            filters: vec![(tr!("picture.kinds").to_owned(), kinds)],
            // Otherwise the system keeps a list of what was sent.
            add_to_recent: false,
            ..FileDialogOptions::default()
        };
        tx.open_file(options, move |screen: &mut Self, file, _| {
            if let Ok(Some(file)) = file {
                screen.prepare(to, &file);
            }
        });
    }

    /// Shows a file before it is sent, if its chat is still open.
    pub fn prepare(&mut self, to: ChatId, file: &Path) {
        if self.open != Some(to) {
            return;
        }
        if let Some(backend) = &mut self.backend {
            backend.choose(file);
            self.show(Panel::SendPicture(to));
        }
    }

    fn send_picture(&mut self) {
        let Panel::SendPicture(to) = self.panel else {
            return;
        };
        let is_once = self.once.picture;
        if self
            .attempt(|backend| backend.send_chosen(to, is_once))
            .is_some()
        {
            self.show(Panel::Chat);
            self.refresh();
        }
    }
}

/// Takes files that are dropped on a chat.
pub fn takes_files(area: El, to: ChatId) -> El {
    area.on_drop_files(move |screen: &mut Screen, files, _| {
        if let Some(file) = files.first() {
            screen.prepare(to, file);
        }
    })
}

/// The picture as others will see it, and the last chance not to send it.
pub fn before_sending(area: El, screen: &Screen, name: &str, theme: &Theme) -> El {
    let look = screen.backend.as_ref().and_then(|backend| backend.chosen());
    let title = match look {
        Some(Look::Never(_)) => tr!("picture.not-sent").to_owned(),
        _ => tr!("picture.send-to", name = name),
    };
    let area = area.child(heading(title, theme));
    let (shown, is_ready) = match look {
        Some(Look::Ready(pixels)) => (framed(&pixels, PREVIEW), true),
        Some(Look::Never(trouble)) => {
            let why = match trouble {
                Trouble::Unknown => tr!("picture.unknown"),
                Trouble::TooLarge | Trouble::Slow => tr!("picture.too-large"),
                Trouble::Broken => tr!("picture.broken"),
                Trouble::Missing => tr!("picture.no-helper"),
            };
            (warning(why.to_owned()).key("picture-trouble"), false)
        }
        Some(Look::Soon) | None => (waiting(tr!("picture.preparing"), theme), false),
    };
    let cancel = quiet_button("keep-picture", tr!("button.cancel"), theme).on_press(Screen::back);
    let area = area.child(shown);
    if !is_ready {
        return area.child(row().child(cancel));
    }
    let is_once = screen.once.picture;
    let toggle = |once: &mut Once| once.picture = !once.picture;
    let send = button("send-picture", tr!("chat.send")).on_press(Screen::send_picture);
    let buttons = row().gap(8.0).child(send).child(cancel);
    let buttons = buttons.child(opening::choice("once-picture", is_once, toggle, theme));
    // Only one of them, so that the buttons fit into the smallest window.
    let words = if is_once {
        opening::limits(theme)
    } else {
        note(tr!("picture.cleaned"), theme)
    };
    area.child(words).child(buttons)
}

/// One picture, as large as the window allows.
pub fn large(area: El, screen: &Screen, message: &Message, theme: &Theme) -> El {
    let look = look(screen, message, Size::Large);
    area.child(match look {
        Look::Ready(pixels) => col()
            .key("large-picture")
            .role("image")
            .label(tr!("picture.label"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .pixels_fit(&pixels, SurfaceFit::Fit),
        Look::Soon => waiting(tr!("picture.opening"), theme),
        Look::Never(_) => note(tr!("picture.never"), theme),
    })
}

/// What a bubble holds in the place of text. `is_new` is false for pictures that nobody has scrolled to for long.
pub fn in_chat(
    screen: &Screen,
    message: &Message,
    picture: &Attachment,
    is_new: bool,
    theme: &Theme,
) -> El {
    let (arrived, parts) = (picture.arrived(), usize::from(picture.parts()));
    if arrived < parts {
        let text = tr!("chat.picture.arriving", arrived = arrived, parts = parts);
        return waiting(&text, theme);
    }
    if !is_new {
        return opens(waiting(tr!("picture.older"), theme), message);
    }
    match look(screen, message, Size::InChat) {
        Look::Ready(pixels) => opens(framed(&pixels, (WIDEST, HIGHEST)), message),
        Look::Soon => waiting(tr!("picture.opening"), theme),
        Look::Never(_) => waiting(tr!("picture.never"), theme),
    }
}

/// The picture of an update, which is in no open chat.
pub fn of_update(screen: &Screen, (chat, message): &(ChatId, Message), theme: &Theme) -> El {
    let is_whole = message
        .attachment
        .as_ref()
        .is_some_and(Attachment::is_whole);
    let backend = screen.backend.as_ref().filter(|_| is_whole);
    match backend.map_or(Look::Soon, |backend| {
        backend.look(*chat, message, Size::InChat)
    }) {
        Look::Ready(pixels) => framed(&pixels, (WIDEST, HIGHEST)),
        Look::Soon => waiting(tr!("picture.opening"), theme),
        Look::Never(_) => waiting(tr!("picture.never"), theme),
    }
}

fn look(screen: &Screen, message: &Message, size: Size) -> Look {
    match (&screen.backend, screen.open) {
        (Some(backend), Some(chat)) => backend.look(chat, message, size),
        _ => Look::Soon,
    }
}

fn opens(shown: El, message: &Message) -> El {
    let id = message.id;
    shown
        .role("button")
        .label(tr!("picture.open"))
        .focusable(true)
        .on_press(move |screen: &mut Screen| screen.show(Panel::Picture(id)))
}

/// All of it, never larger than `most` and never blown up.
fn framed(pixels: &Pixels, most: (f32, f32)) -> El {
    let (width, height) = pixels.size();
    let side = |side: u32| f32::from(u16::try_from(side).unwrap_or(u16::MAX)).max(1.0);
    let (width, height) = (side(width), side(height));
    let scale = (most.0 / width).min(most.1 / height).min(1.0);
    col()
        .key("picture")
        .role("image")
        .label(tr!("picture.label"))
        .w((width * scale).max(24.0))
        .h((height * scale).max(24.0))
        .radius(12.0)
        .pixels_fit(pixels, SurfaceFit::Fit)
}

/// A quiet place for a picture that cannot be seen now.
fn waiting(why: &str, theme: &Theme) -> El {
    col()
        .key("no-picture")
        .w(WIDEST)
        .h(120.0)
        .px(16.0)
        .gap(8.0)
        .center()
        .radius(12.0)
        .fill(theme.control_track)
        .child(crate::signs::sign(&PICTURE, 28.0, theme.text_secondary))
        .child(note(why.to_owned(), theme).align(rune::Align::Center))
}
