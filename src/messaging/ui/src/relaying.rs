// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Moving to another relay, and how far every contact has come. See ADR-0073.

use crate::fields::field;
use crate::forms::done;
use crate::inputs::Input;
use crate::parts::{button, heading, note, quiet_button, section, warning};
use crate::screen::{Panel, Screen};
use crate::tr;
use alkanet_routes_core::{Mode, address};
use rune::tok::Theme;
use rune::{El, TextEdit, Tx, row};

/// How far a move to another relay has come.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moving {
    pub moved: usize,
    /// The names of the contacts that still write to an old relay.
    pub waiting: Vec<String>,
}

/// What the screens need to move to another relay. Errors are sentences for people.
pub trait Relaying {
    /// Moves to another relay. Every contact learns it in the chat.
    ///
    /// # Errors
    /// If the relay cannot be used, or is ours already.
    fn move_relay(&mut self, relay: &str) -> Result<(), String>;

    /// How far the last move has come, or `None` when every contact writes to our relay.
    fn moving(&self) -> Option<Moving> {
        None
    }

    /// Whether private mode could be used, because our relay has an onion address, but is not.
    fn could_be_private(&self) -> bool {
        false
    }

    /// Whether new contacts use Tor.
    fn uses_tor(&self) -> bool {
        false
    }

    /// Uses Tor for every contact, and for new ones.
    fn use_tor(&mut self) {}

    /// Whether our public address still uses an old relay.
    fn public_elsewhere(&self) -> bool {
        false
    }
}

impl Screen {
    fn open_relay(&mut self) {
        self.relay = TextEdit::new("");
        self.show(Panel::Relay);
    }

    /// Nothing moves before the person confirms.
    fn check_relay(&mut self, tx: &mut Tx) {
        if self.are_complete(&[Input::Relay], tx) {
            self.show(Panel::MoveRelay);
        }
    }

    fn move_relay(&mut self) {
        let relay = self.relay.text.trim().to_owned();
        if self.attempt(|backend| backend.move_relay(&relay)).is_some() {
            self.problem = None;
            self.refresh();
            self.open_me();
        }
    }

    fn use_tor(&mut self) {
        if let Some(backend) = &mut self.backend {
            backend.use_tor();
        }
        self.refresh();
        self.open_me();
    }
}

/// Our relay on our own page, how a move is going, and the way to change it.
pub fn summary(screen: &Screen, theme: &Theme) -> El {
    let Some(backend) = &screen.backend else {
        return section(tr!("relay.title"), theme);
    };
    let change = quiet_button("change-relay", tr!("relay.change"), theme);
    let mut part = section(tr!("relay.title"), theme)
        .child(note(tr!("relay.now", relay = shown(&backend.relay())), theme).key("our-relay"));
    if let Some(moving) = backend.moving() {
        let all = moving.moved + moving.waiting.len();
        let line = tr!("relay.moving", moved = moving.moved, all = all);
        let names = tr!("relay.waiting", names = moving.waiting.join(", "));
        part = part
            .child(note(line, theme).key("moving"))
            .child(note(names, theme));
    }
    if backend.public_elsewhere() {
        let replace = quiet_button("replace-public-relay", tr!("public.replace"), theme)
            .on_press(|screen: &mut Screen| screen.show(Panel::Replace));
        part = part
            .child(note(tr!("relay.public-old"), theme))
            .child(row().child(replace));
    }
    if backend.could_be_private() {
        let tor = button("use-tor", tr!("relay.use-tor")).on_press(Screen::use_tor);
        part = part
            .child(note(tr!("relay.tor-possible"), theme))
            .child(row().child(tor));
    }
    part.child(row().child(change.on_press(Screen::open_relay)))
}

/// The form for another relay, with what the mode can reach there.
pub fn form(area: El, screen: &Screen, theme: &Theme) -> El {
    let next = button("check-relay", tr!("relay.continue")).on_press(Screen::check_relay);
    let mut area = area
        .child(heading(tr!("relay.change.title"), theme))
        .child(note(tr!("relay.change.text"), theme))
        .child(note(tr!("relay.tip"), theme))
        .child(field(screen, Input::Relay, theme));
    if let Some(problem) = reach(screen) {
        area = area.child(warning(problem.to_owned()).key("relay-reach"));
    }
    area.child(
        row()
            .gap(8.0)
            .child(next)
            .child(done(tr!("button.cancel"), theme)),
    )
}

/// Why the new relay would not work in the mode that the app uses.
fn reach(screen: &Screen) -> Option<&'static str> {
    let relay = screen.relay.text.trim();
    let uses_tor = screen
        .backend
        .as_ref()
        .is_some_and(|backend| backend.uses_tor());
    alkanet_routes_core::key(relay)?;
    if uses_tor && address(relay, Mode::Private).is_none() {
        Some(tr!("relay.no-onion"))
    } else if !uses_tor && address(relay, Mode::Fast).is_none() {
        Some(tr!("relay.only-onion"))
    } else {
        None
    }
}

/// A relay as people read it: its addresses, without the long key after `#`.
fn shown(relay: &str) -> &str {
    relay.split('#').next().unwrap_or(relay)
}

/// The question whether to move, with what every contact learns.
pub fn confirm(area: El, screen: &Screen, theme: &Theme) -> El {
    let relay = shown(screen.relay.text.trim());
    let confirm = button("move-relay", tr!("relay.move")).on_press(Screen::move_relay);
    area.child(heading(tr!("relay.confirm.title"), theme))
        .child(note(tr!("relay.confirm.to", relay = relay), theme))
        .child(note(tr!("relay.confirm.text"), theme))
        .child(
            row()
                .gap(8.0)
                .child(confirm)
                .child(done(tr!("button.cancel"), theme)),
        )
}
