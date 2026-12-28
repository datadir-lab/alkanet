// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How long messages stay in a chat. See ADR-0045.

use crate::chats::Chat;
use crate::parts::{note, pill, quiet_button, section};
use crate::screen::Screen;
use crate::tr;
use alkanet_envelope_core::Life;
use rune::tok::Theme;
use rune::{El, row};

impl Screen {
    fn set_life(&mut self, life: Option<Life>) {
        let Some(with) = self.open else {
            return;
        };
        self.problem = None;
        self.attempt(|backend| backend.set_life(with, life));
        self.refresh();
    }
}

fn words(life: Life) -> &'static str {
    match life {
        Life::Day => tr!("life.day"),
        Life::Week => tr!("life.week"),
        Life::Quarter => tr!("life.quarter"),
    }
}

/// In the chat, because both people have to know it while they write.
pub fn brief(chat: &Chat, theme: &Theme) -> Option<El> {
    let life = chat.wishes.life()?;
    let sentence = tr!("life.brief", time = words(life));
    Some(pill(sentence, theme).key("life"))
}

/// The part of a contact's page where the time is chosen.
pub fn view(chat: &Chat, theme: &Theme) -> El {
    let choices = [
        ("life-none", None),
        ("life-day", Some(Life::Day)),
        ("life-week", Some(Life::Week)),
        ("life-quarter", Some(Life::Quarter)),
    ];
    let mut buttons = row().gap(8.0);
    for (key, life) in choices {
        let label = life.map_or(tr!("life.none"), words);
        let button = quiet_button(key, label, theme);
        let button = button.on_press(move |screen: &mut Screen| screen.set_life(life));
        let is_ours = chat.wishes.ours == life;
        buttons = buttons.child(if is_ours {
            button.fill(crate::parts::accent())
        } else {
            button
        });
    }
    let theirs = match chat.wishes.theirs {
        Some(life) => tr!("life.theirs", name = chat.name, time = words(life)),
        None => tr!("life.theirs.none", name = chat.name),
    };
    section(tr!("life.title"), theme)
        .child(note(tr!("life.about"), theme))
        .child(buttons)
        .child(note(theirs, theme).key("life-theirs"))
        .child(note(tr!("life.limits"), theme))
}
