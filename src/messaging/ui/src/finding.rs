// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Looks for chats and messages. It reads what is in memory, so nothing about it is on the disk. See ADR-0044.

use crate::chat_id::ChatId;
use crate::chats::{Chat, ago};
use crate::fields::{self, field};
use crate::inputs::Input;
use crate::parts::{avatar, note, quiet_button, section};
use crate::screen::Screen;
use crate::side::said;
use crate::tr;
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::Message;
use rune::tok::{Theme, radius, type_};
use rune::{El, ScrollSpec, TextEdit, Tx, col, row, text};

/// More would help nobody. Another word would.
const MOST: usize = 50;
/// How many characters are shown before the word that was found.
const BEFORE: usize = 20;

/// What we look for, and where.
#[derive(Default)]
pub struct Finding {
    pub is_open: bool,
    pub text: TextEdit,
    /// Only in this chat.
    pub within: Option<ChatId>,
    pub only_starred: bool,
    /// Whether the list shows the archived chats instead of the others.
    pub in_archive: bool,
}

/// A message that was found.
struct Hit<'a> {
    chat: &'a Chat,
    message: &'a Message,
}

impl Screen {
    pub(crate) fn find(&mut self, within: Option<ChatId>, tx: &mut Tx) {
        self.finding = Finding {
            is_open: true,
            within,
            ..Finding::default()
        };
        fields::focus(tx, Input::Search);
    }

    pub(crate) fn stop_finding(&mut self) {
        self.finding = Finding::default();
    }

    /// Shows one message of a chat, with what is around it.
    pub(crate) fn jump(&mut self, with: ChatId, of: EventId, tx: &mut Tx) {
        self.show_chat(with);
        let chat = self.open_chat();
        let mut messages = chat.into_iter().flat_map(|chat| &chat.messages);
        if let Some(index) = messages.position(|message| message.id == of) {
            self.found = Some(of);
            tx.scroll_center(format!("message-{index}"));
        }
    }

    /// The newest first.
    fn hits(&self) -> Vec<Hit<'_>> {
        let wanted = self.finding.text.text.trim().to_lowercase();
        let Finding {
            within,
            only_starred,
            ..
        } = self.finding;
        if wanted.is_empty() && !only_starred {
            return Vec::new();
        }
        let is_wanted = |message: &Message| {
            (!only_starred || message.notes.is_starred)
                && (wanted.is_empty() || message.text.to_lowercase().contains(&wanted))
        };
        let chats = self.chats.iter();
        let chats = chats.filter(|chat| within.is_none_or(|within| within == chat.with));
        let all = chats.flat_map(|chat| {
            let messages = chat.messages.iter();
            messages.map(move |message| Hit { chat, message })
        });
        let mut hits: Vec<_> = all.filter(|hit| is_wanted(hit.message)).collect();
        hits.sort_by_key(|hit| hit.chat.age(hit.message));
        hits.truncate(MOST);
        hits
    }

    /// Chats with a fitting name.
    fn named(&self) -> impl Iterator<Item = (usize, &Chat)> {
        let wanted = self.finding.text.text.trim().to_lowercase();
        let is_wide = self.finding.within.is_none() && !self.finding.only_starred;
        let is_wanted = move |chat: &Chat| {
            is_wide && !wanted.is_empty() && chat.title().to_lowercase().contains(&wanted)
        };
        let chats = self.chats.iter().enumerate();
        chats.filter(move |(_, chat)| is_wanted(chat))
    }
}

/// The field, and what was found so far.
pub fn view(screen: &Screen, draw: impl Fn(usize, &Chat) -> El, theme: &Theme) -> El {
    let hits = screen.hits();
    let mut chats = col().w_full().gap(2.0);
    let mut count = 0;
    for (index, chat) in screen.named() {
        chats = chats.child(draw(index, chat));
        count += 1;
    }
    let mut results = col().key("found").w_full().gap(10.0);
    if count > 0 {
        results = results.child(chats);
    }
    if !hits.is_empty() {
        let mut messages = section(tr!("find.messages"), theme);
        for (number, hit) in hits.iter().enumerate() {
            messages = messages.child(result(number, hit, screen, theme));
        }
        results = results.child(messages);
    } else if count == 0 {
        results = results.child(note(nothing(screen), theme).key("found-nothing"));
    }
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .child(field(screen, Input::Search, theme))
        .child(limits(screen, theme))
        .child(results.scroll(ScrollSpec::default()).grow(1.0).min_h(0.0))
}

fn nothing(screen: &Screen) -> &'static str {
    match (screen.finding.text.text.trim(), screen.finding.only_starred) {
        ("", true) => tr!("find.no-star"),
        ("", false) => tr!("find.begin"),
        _ => tr!("find.nothing"),
    }
}

/// Where we look. Pressing one changes it.
fn limits(screen: &Screen, theme: &Theme) -> El {
    let label = if screen.finding.only_starred {
        tr!("find.all")
    } else {
        tr!("find.starred")
    };
    let starred = quiet_button("only-starred", label, theme).on_press(|screen: &mut Screen| {
        screen.finding.only_starred = !screen.finding.only_starred;
    });
    let limits = row().gap(6.0).child(starred);
    if screen.finding.within.is_none() {
        return limits;
    }
    let wider = quiet_button("find-everywhere", tr!("find.everywhere"), theme);
    limits.child(wider.on_press(|screen: &mut Screen| screen.finding.within = None))
}

fn result(number: usize, hit: &Hit<'_>, screen: &Screen, theme: &Theme) -> El {
    let (with, of) = (hit.chat.with, hit.message.id);
    let line = excerpt(&said(hit.message), screen.finding.text.text.trim());
    let name = text(hit.chat.title().to_owned())
        .font(type_::LABEL)
        .color(theme.text)
        .grow(1.0)
        .min_w(0.0)
        .max_lines(1);
    let when = text(ago(hit.chat.age(hit.message)))
        .font(type_::SECTION)
        .color(theme.text_secondary);
    let words = text(line.clone())
        .font(type_::BODY.lh(18.0))
        .color(theme.text_secondary)
        .max_lines(2);
    let above = row().w_full().gap(6.0).center_y().child(name).child(when);
    row()
        .key(format!("found-{number}"))
        .role("button")
        .label(tr!("find.open", name = hit.chat.title(), text = line))
        .focusable(true)
        .w_full()
        .px(8.0)
        .py(8.0)
        .gap(10.0)
        .center_y()
        .radius(radius::MD)
        .hover_fill(theme.control_off)
        .on_press(move |screen: &mut Screen, tx: &mut Tx| screen.jump(with, of, tx))
        .child(avatar(hit.chat.title(), hit.chat.color(), 32.0))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(above)
                .child(words),
        )
}

/// The part of a text around the word, because the beginning of a long one would not show it.
fn excerpt(all: &str, wanted: &str) -> String {
    let wanted = wanted.to_lowercase();
    let mut starts = all.char_indices().map(|(at, _)| at);
    let begins = |at: &usize| all[*at..].to_lowercase().starts_with(&wanted);
    let Some(at) = starts.find(begins).filter(|at| *at > 0) else {
        return all.to_owned();
    };
    let (before, _) = all.split_at(at);
    let skipped = before.chars().count().saturating_sub(BEFORE);
    let rest: String = all.chars().skip(skipped).collect();
    if skipped == 0 {
        rest
    } else {
        format!("…{rest}")
    }
}
