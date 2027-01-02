// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What can be sent besides texts and recordings: a picture, a place, or a contact. See ADR-0048.

use crate::fields::field;
use crate::forms::done;
use crate::inputs::Input;
use crate::parts::{button, heading, note, quiet_button, round_button};
use crate::screen::{Panel, Screen};
use crate::signs::{PLACE, PLUS, sign};
use crate::{pictures, tr};
use alkanet_envelope_core::{Place, Position};
use rune::tok::{Theme, type_};
use rune::{Color, El, TextEdit, Tx, col, row, text};

/// What is chosen to be sent.
#[derive(Default)]
pub struct Sharing {
    /// Whether the choices are shown.
    pub is_open: bool,
    pub spot: TextEdit,
    pub position: TextEdit,
    /// The update that we write, and what the Updates page shows.
    pub posting: crate::updates::Posting,
}

impl Screen {
    fn open_place(&mut self) {
        if let Some(to) = self.open {
            self.show(Panel::Place(to));
        }
    }

    fn send_place(&mut self, tx: &mut Tx) {
        let Panel::Place(to) = self.panel else {
            return;
        };
        if !self.are_complete(&[Input::Position], tx) {
            return;
        }
        let Some(position) = Position::read(&self.sharing.position.text) else {
            return;
        };
        let name = self.sharing.spot.text.trim().to_owned();
        let place = Place { name, position }.text();
        if self.attempt(|backend| backend.write(to, &place)).is_some() {
            self.show(Panel::Chat);
            self.refresh();
        }
    }
}

pub fn open_button(theme: &Theme) -> El {
    round_button("attach", &PLUS, tr!("share.open"), theme)
        .w(40.0)
        .h(40.0)
        .radius(20.0)
        .on_press(|screen: &mut Screen| screen.sharing.is_open = !screen.sharing.is_open)
}

/// Above the text field, after the button was pressed.
pub fn choices(screen: &Screen, theme: &Theme) -> Option<El> {
    if !screen.sharing.is_open {
        return None;
    }
    let picture = quiet_button("share-picture", tr!("share.picture"), theme);
    let picture = picture.on_press(|screen: &mut Screen, tx: &mut Tx| {
        screen.sharing.is_open = false;
        screen.attach(tx);
    });
    let place = quiet_button("share-place", tr!("share.place"), theme);
    let contact = quiet_button("share-contact", tr!("share.contact"), theme);
    let choices = row().key("choices").w_full().px(16.0).pt(10.0).gap(8.0);
    Some(
        choices
            .child(picture)
            .child(place.on_press(Screen::open_place))
            .child(contact.on_press(|screen: &mut Screen| screen.show(Panel::Introduce))),
    )
}

/// The last chance not to send it.
pub fn before_sending(area: El, screen: &Screen, name: &str, theme: &Theme) -> El {
    if matches!(screen.panel, Panel::Place(_)) {
        place(area, screen, name, theme)
    } else {
        pictures::before_sending(area, screen, name, theme)
    }
}

/// The question where it is.
fn place(area: El, screen: &Screen, name: &str, theme: &Theme) -> El {
    let send = button("send-place", tr!("chat.send")).on_press(Screen::send_place);
    let cancel = done(tr!("button.cancel"), theme);
    area.child(heading(tr!("place.title", name = name), theme))
        .child(note(tr!("place.text"), theme))
        .child(field(screen, Input::Position, theme))
        .child(field(screen, Input::Spot, theme))
        .child(row().gap(8.0).child(send).child(cancel))
}

/// A place in a bubble. Nothing is loaded for it, so that no map service learns where it is.
pub fn in_chat(place: &Place, colour: Color, theme: &Theme) -> El {
    let position = place.position.to_string();
    let copied = position.clone();
    let copy = quiet_button("copy-place", tr!("place.copy"), theme)
        .on_press(move |_: &mut Screen, tx: &mut Tx| tx.copy(copied.clone()));
    let name = if place.name.is_empty() {
        tr!("place.unnamed")
    } else {
        &place.name
    };
    let name = text(name.to_owned())
        .font(type_::BODY.lh(19.0))
        .color(colour)
        .shrink()
        .min_w(0.0)
        .wrap()
        .selectable(true);
    let position = text(position)
        .font(type_::LABEL.lh(17.0))
        .color(colour.alpha(0.8))
        .selectable(true);
    let words = col().gap(2.0).shrink().min_w(0.0).child(name);
    let words = words.child(position);
    let above = row().gap(8.0).shrink().min_w(0.0).center_y();
    let above = above.child(sign(&PLACE, 24.0, colour)).child(words);
    let card = col().key("place").px(8.0).py(6.0).gap(8.0);
    card.shrink()
        .min_w(0.0)
        .child(above)
        .child(row().child(copy))
}
