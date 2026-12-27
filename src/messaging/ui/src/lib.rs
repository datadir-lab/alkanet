// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The chat screens. The app provides a [`Backend`], and tests provide a pretended one.

mod about;
mod backend;
mod chat;
mod checking;
mod forms;
mod invites;
mod parts;
mod screen;
mod side;
mod start;

pub use backend::{Backend, Connect, Start};
pub use checking::Checked;
pub use invites::Unused;
pub use screen::{Chat, Panel, Screen};

use rune::{Cx, El, tok};

/// Draws whatever the screen shows now.
pub fn view(screen: &Screen, _: &mut Cx<Screen>) -> El {
    let theme = tok::theme(true);
    if screen.is_connected() {
        rune::row()
            .w_full()
            .h_full()
            .fill(theme.bg)
            .child(side::view(screen, &theme))
            .child(chat::view(screen, &theme))
    } else {
        start::view(screen, &theme)
    }
}
