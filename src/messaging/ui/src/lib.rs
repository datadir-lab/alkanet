// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The chat screens. The app provides a [`Backend`], and tests provide a pretended one.

mod about;
mod area;
mod backend;
mod bubble;
mod calling;
mod changing;
mod chat;
mod chat_id;
mod chats;
mod checking;
mod checks;
mod faces;
mod fading;
mod fields;
mod finding;
mod forms;
mod forwarding;
mod inputs;
mod introducing;
mod invites;
mod keychain;
mod locking;
mod new_chat;
mod notes;
mod noting;
mod opening;
mod panel;
mod parts;
mod pictures;
mod posting;
mod practising;
mod public;
mod scan_code;
mod screen;
mod searching;
mod sharing;
mod side;
mod signs;
mod sorting;
mod sound;
mod start;
mod telling;
mod updates;
mod voice;
pub mod words;

pub use backend::{Backend, Connect, Refusal, Start};
pub use calling::Calling;
pub use changing::{Change, Changing};
pub use chat_id::{Account, ChatId};
pub use chats::{Chat, Devices};
pub use checking::Checked;
pub use faces::FaceChoice;
pub use finding::Finding;
pub use inputs::Input;
pub use invites::Unused;
pub use keychain::{SystemUnlock, Unlocking};
pub use locking::{Hiding, Locking};
pub use noting::{Noting, Purpose};
pub use opening::{Once, Opening};
pub use pictures::{Album, Look, Size};
pub use practising::{Practice, Step};
pub use public::{Public, Visible};
pub use scan_code::OwnCode;
pub use screen::{Panel, Screen};
pub use searching::Wanted;
pub use sharing::Sharing;
pub use sound::{DRAFT_LINES, Draft, LINES, Line, Playing, Sound, Speed, Voice};
pub use updates::{Shown, Updating};

use rune::{Cx, El, tok};

/// Draws whatever the screen shows now.
pub fn view(screen: &Screen, cx: &mut Cx<Screen>) -> El {
    let theme = tok::theme(true);
    if screen.is_connected() {
        let all = rune::row()
            .w_full()
            .h_full()
            .fill(theme.bg)
            .child(side::view(screen, &theme))
            .child(area::view(screen, cx.window_size().0, &theme));
        locking::watched(all)
    } else {
        start::view(screen, cx.window_size(), &theme)
    }
}

/// Puts in the new value, and returns whether it is another one.
pub(crate) fn renew<T: PartialEq>(shown: &mut T, now: T) -> bool {
    let is_other = *shown != now;
    *shown = now;
    is_other
}
