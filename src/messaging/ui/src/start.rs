// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The first screen: who we are, and what this version does not protect.

use crate::Screen;
use crate::backend::{Joining, Refusal, Start};
use crate::fields::field;
use crate::inputs::Input;
use crate::joining::{Starting, choice, relay_note};
use crate::parts::{button, note, problem};
use crate::screen::Panel;
use crate::tr;
use rune::tok::{Theme, type_};
use rune::{Color, El, ScrollSpec, TextEdit, Tx, col, row, text};

/// Lines of text are hard to read if they are longer.
const WIDTH: f32 = 440.0;
/// About as high as the form with all its hints.
const HEIGHT: f32 = 640.0;
/// Narrower windows, such as on phones, need the space at the sides.
const NARROW: f32 = 480.0;

/// Yellow, because red is for what has to be fixed.
fn caution() -> Color {
    Color::srgb(0xFF_C9_6B)
}

const NEW: [Input; 4] = [
    Input::Name,
    Input::Relay,
    Input::Passphrase,
    Input::Repeated,
];

/// Without a relay field: the relay comes from the invite. See ADR-0061.
const JOINING: [Input; 5] = [
    Input::Name,
    Input::Invite,
    Input::Contact,
    Input::Passphrase,
    Input::Repeated,
];

impl Screen {
    const fn asked(&self) -> &'static [Input] {
        match (self.locked, self.starting) {
            (true, _) => &[Input::Passphrase],
            (false, Starting::Invite) => &JOINING,
            (false, Starting::Relay) => &NEW,
        }
    }

    /// Opens the client with what is in the form.
    pub fn start(&mut self, tx: &mut Tx) {
        if !self.are_complete(self.asked(), tx) {
            return;
        }
        match self.enter() {
            Ok(()) => {}
            Err(Refusal::Passphrase(problem)) => self.refuse(Input::Passphrase, problem, tx),
            Err(Refusal::Invite(problem)) => self.refuse(Input::Invite, problem, tx),
            Err(Refusal::Other(problem)) => self.problem = Some(problem),
        }
    }

    /// # Errors
    /// If the chats cannot be opened.
    pub fn enter(&mut self) -> Result<(), Refusal> {
        let is_joining = self.starting == Starting::Invite && !self.locked;
        let (name, relay) = (self.name.text.trim(), self.relay.text.trim());
        let invite = is_joining.then(|| Joining {
            invite: self.invite.text.trim(),
            inviter: self.contact_name.text.trim(),
        });
        let relay = if is_joining { "" } else { relay };
        let backend = self.passphrase.expose_secret(|passphrase| {
            (self.connect)(&Start {
                name,
                relay,
                passphrase,
                invite,
            })
        })?;
        if is_joining {
            self.invite = TextEdit::default();
            self.contact_name = TextEdit::default();
        }
        // The press that locked the app can still have opened a page.
        self.panel = Panel::Chat;
        self.used_at = backend.seconds();
        self.backend = Some(backend);
        self.tried = false;
        self.passphrase.clear();
        self.repeated.clear();
        self.refresh();
        Ok(())
    }
}

/// `window` is its width and height.
pub fn view(screen: &Screen, window: (f32, f32), theme: &Theme) -> El {
    let (width, height) = window;
    let side = if width < NARROW { 16.0 } else { 32.0 };
    let above = ((height - HEIGHT) / 2.0).max(24.0);
    let page = row()
        .w_full()
        .px(side)
        .py(above)
        .child(row().grow(1.0))
        .child(form(screen, theme).w((width - 2.0 * side).min(WIDTH)))
        .child(row().grow(1.0));
    let page = col().key("start-page").w_full().child(page);
    let page = page.scroll(ScrollSpec::default()).grow(1.0).min_h(0.0);
    col().w_full().h_full().fill(theme.bg).child(page)
}

fn form(screen: &Screen, theme: &Theme) -> El {
    let title = if screen.locked {
        tr!("app.name")
    } else {
        tr!("start.title")
    };
    let title = text(title).font(type_::TITLE).color(theme.text);
    let mut form = col().key("start-form").gap(18.0).child(title);
    form = if screen.locked {
        form.child(note(tr!("start.locked"), theme))
    } else {
        let warning = note(tr!("start.warning"), theme).color(caution());
        form.child(warning).child(choice(screen, theme))
    };
    for input in screen.asked() {
        let one = field(screen, *input, theme);
        form = form.child(if *input == Input::Invite {
            col()
                .w_full()
                .gap(8.0)
                .child(one)
                .child(relay_note(screen, theme))
        } else {
            one
        });
    }
    if let Some(problem) = problem(screen) {
        form = form.child(problem);
    }
    let label = if screen.locked {
        tr!("start.unlock")
    } else {
        tr!("start.button")
    };
    form.child(
        button("start", label)
            .w_full()
            .h(38.0)
            .on_press(Screen::start),
    )
}
