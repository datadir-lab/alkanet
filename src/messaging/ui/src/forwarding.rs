// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Choosing to whom a message is forwarded. See ADR-0047.

use crate::chat_id::ChatId;
use crate::chats::Chat;
use crate::forms::done;
use crate::parts::{accent, button, heading, note, quiet_button};
use crate::screen::{Panel, Screen};
use crate::tr;
use alkanet_messaging_core::{MAX_FORWARDS, Message, Standing};
use rune::tok::Theme;
use rune::{El, col, row};

impl Screen {
    /// Asks to whom the marked message goes.
    pub(crate) fn choose_receivers(&mut self) {
        if let Some(id) = self.marked.take() {
            self.show(Panel::Forward(id, Vec::new()));
        }
    }

    fn toggle_receiver(&mut self, with: ChatId) {
        let Panel::Forward(_, chosen) = &mut self.panel else {
            return;
        };
        self.problem = None;
        if let Some(place) = chosen.iter().position(|other| *other == with) {
            chosen.remove(place);
        } else if chosen.len() < MAX_FORWARDS {
            chosen.push(with);
        } else {
            self.problem = Some(tr!("forward.most", most = MAX_FORWARDS));
        }
    }

    fn forward(&mut self) {
        let (Some(from), Panel::Forward(id, chosen)) = (self.open, self.panel.clone()) else {
            return;
        };
        self.problem = None;
        let sent = self.attempt(|backend| backend.forward((from, id), &chosen));
        if sent.is_none() {
            return;
        }
        self.refresh();
        match chosen[..] {
            [only] => self.show_chat(only),
            _ => self.show(Panel::Chat),
        }
    }
}

/// Whether a message can go from one chat to the other.
fn is_possible(from: &Chat, to: &Chat) -> bool {
    // Otherwise two people could find out that our private and our public account belong together.
    to.with.account == from.with.account && matches!(to.standing, Standing::Confirmed)
}

pub fn view(area: El, screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let Panel::Forward(id, chosen) = &screen.panel else {
        return area;
    };
    let message = chat.messages.iter().find(|message| message.id == *id);
    let is_ours = message.is_some_and(|message| message.is_ours() && !message.is_forwarded());
    let explanation = if is_ours {
        tr!("forward.ours")
    } else {
        tr!("forward.theirs")
    };
    let mut people = col().key("receivers").w_full().gap(6.0);
    let possible = screen.chats.iter().filter(|other| is_possible(chat, other));
    let mut count = 0;
    for (index, other) in possible.enumerate() {
        people = people.child(receiver(index, other, chosen, theme));
        count += 1;
    }
    if count == 0 {
        people = people.child(note(tr!("forward.nobody"), theme));
    }
    let buttons = row().gap(8.0);
    let buttons = if chosen.is_empty() {
        buttons
    } else {
        buttons.child(button("forward-now", tr!("chat.send")).on_press(Screen::forward))
    };
    area.child(heading(tr!("forward.title"), theme))
        .child(note(explanation, theme))
        .child(buttons.child(done(tr!("button.cancel"), theme)))
        .child(people)
}

fn receiver(index: usize, chat: &Chat, chosen: &[ChatId], theme: &Theme) -> El {
    let with = chat.with;
    let is_chosen = chosen.contains(&with);
    let label = if is_chosen {
        tr!("forward.chosen")
    } else {
        tr!("forward.choose")
    };
    let choose = quiet_button("receiver", label, theme)
        .key(format!("receiver-{index}"))
        .on_press(move |screen: &mut Screen| screen.toggle_receiver(with));
    let choose = if is_chosen {
        choose.fill(accent())
    } else {
        choose
    };
    let name = note(chat.title().to_owned(), theme).grow(1.0).min_w(0.0);
    row().w_full().gap(8.0).center_y().child(name).child(choose)
}

/// Whether the menu of a message offers to forward it.
pub fn offer(message: &Message, theme: &Theme) -> Option<El> {
    let button = quiet_button("forward", tr!("note.forward"), theme);
    let is_possible = message.is_forwardable();
    is_possible.then(|| button.on_press(Screen::choose_receivers))
}
