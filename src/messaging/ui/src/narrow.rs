// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! On a narrow window, such as a phone, one screen at a time: the list of chats, or what the main
//! area shows. Back leads to the list. See ADR-0039.

use crate::parts::round_button;
use crate::screen::{Attention, Panel, Screen};
use crate::signs::BACK;
use crate::{ChatId, tr};
use rune::tok::Theme;
use rune::{Cx, El, Key, KeyEvent, ScrollPos, TextEdit, Tx};
use std::cell::Cell;

/// Narrower windows show one screen at a time. Material's limit for compact windows. The desktop
/// app is never narrower, and beside the list a chat still gets 320 points.
pub const NARROW: f32 = 600.0;

/// What the person can see. The view learns the width before it draws, so that the first picture
/// is right too.
#[derive(Debug)]
pub(crate) struct Seen {
    pub(crate) attention: Attention,
    /// The width of the window, once it was drawn.
    width: Cell<Option<f32>>,
    /// Whether the main area is shown instead of the list.
    is_area: Cell<bool>,
    /// How far the list was scrolled, and whether it has to go there again.
    list_at: Cell<(f32, bool)>,
}

impl Default for Seen {
    fn default() -> Self {
        Self {
            attention: Attention::Here,
            width: Cell::default(),
            is_area: Cell::default(),
            list_at: Cell::default(),
        }
    }
}

impl Screen {
    /// Whether the window shows one screen at a time.
    pub(crate) fn is_narrow(&self) -> bool {
        self.seen.width.get().is_some_and(|width| width < NARROW)
    }

    /// Whether a narrow window shows the list.
    /// Nothing else is shown without an open chat, so a closed chat leads to the list.
    pub(crate) fn is_listed(&self) -> bool {
        self.is_narrow() && (!self.seen.is_area.get() || self.panel == Panel::Away)
    }

    /// Whether the person can see the main area. Not before the window was laid out.
    pub(crate) fn sees_area(&self) -> bool {
        self.seen.width.get().is_some() && !self.is_listed()
    }

    /// The window is drawn with this width.
    pub(crate) fn note_width(&self, width: f32) {
        let was_wide = self.seen.width.get().is_some_and(|was| was >= NARROW);
        self.seen.width.set(Some(width));
        if was_wide && self.is_narrow() {
            // What was open stays open.
            self.seen.is_area.set(true);
        }
    }

    /// Shows the main area, also in a narrow window.
    pub(crate) fn show_area(&mut self) {
        self.seen.is_area.set(true);
    }

    pub(crate) fn show_list(&mut self) {
        self.seen.is_area.set(false);
        let (at, _) = self.seen.list_at.get();
        self.seen.list_at.set((at, true));
    }

    /// The list scrolled, or was drawn again: it goes back to where it was.
    pub(crate) fn list_scrolled(&self, at: ScrollPos, tx: &mut Tx) {
        match self.seen.list_at.get() {
            (was, true) => {
                self.seen.list_at.set((was, false));
                tx.scroll_to("contacts", 0.0, was);
            }
            _ => self.seen.list_at.set((at.offset[1], false)),
        }
        tx.live_only();
    }

    /// What pressing a chat in the list does.
    pub fn show_chat(&mut self, with: ChatId) {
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

    /// What the arrow at the top left does. Only a narrow window has it on a chat.
    pub(crate) fn go_back(&mut self) {
        if matches!(self.panel, Panel::Chat | Panel::Away) {
            self.show_list();
        } else {
            self.back();
        }
    }
}

/// Keys that nothing else took. Android's Back arrives as Escape, and leaves the app if it is not
/// taken, so the list never takes it.
pub fn on_key(screen: &mut Screen, event: &KeyEvent, _: &mut Tx) -> bool {
    if event.key != Key::Escape || !screen.is_connected() || !screen.is_narrow() {
        return false;
    }
    if screen.tip.take().is_some() {
        return true;
    }
    if screen.is_listed() {
        return false;
    }
    screen.go_back();
    true
}

/// The arrow that leads back, where a narrow window needs it.
pub fn back_button(theme: &Theme) -> El {
    round_button("back", &BACK, tr!("button.back"), theme).on_press(Screen::go_back)
}

/// Keeps what is inside away from the system bars and the keyboard.
pub fn kept_inside(inside: El, cx: &Cx<Screen>, theme: &Theme) -> El {
    let [top, right, bottom, left] = cx.safe_area();
    let bottom = bottom.max(cx.keyboard_inset());
    rune::col()
        .key("window")
        .w_full()
        .h_full()
        .fill(theme.bg)
        .pt(top)
        .pr(right)
        .pb(bottom)
        .pl(left)
        // What the person sees may have changed, and with it what is read.
        .on_layout(|screen: &mut Screen, _| screen.look())
        .on_key(on_key)
        .child(inside)
}
