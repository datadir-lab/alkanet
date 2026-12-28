// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What can be done with one message: react, answer, change, copy and delete. See ADR-0043.

use crate::chat_id::ChatId;
use crate::chats::Chat;
use crate::noting::Purpose;
use crate::parts::{accent, note, quiet_button, round_button};
use crate::screen::Screen;
use crate::side::said;
use crate::signs::{CLOSE, MORE, sign};
use crate::{forwarding, tr};
use alkanet_envelope_core::{EventId, Place};
use alkanet_messaging_core::{Message, State};
use rune::tok::{Theme, type_};
use rune::{Color, El, TextEdit, Tx, col, row, text};

const REACTIONS: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🙏"];

type Action = fn(&mut dyn crate::Backend, ChatId, EventId) -> Result<(), String>;

impl Screen {
    /// Opens or closes what can be done with a message.
    fn mark(&mut self, id: EventId) {
        self.marked = (self.marked != Some(id)).then_some(id);
    }

    /// Runs something for the marked message of the open chat.
    fn with_marked(
        &mut self,
        act: impl FnOnce(&mut dyn crate::Backend, ChatId, EventId) -> Result<(), String>,
    ) {
        let (Some(chat), Some(id)) = (self.open, self.marked) else {
            return;
        };
        self.problem = None;
        if self.attempt(|backend| act(backend, chat, id)).is_some() {
            self.marked = None;
            if self.purpose.is_some_and(|purpose| purpose.of() == id) {
                self.set_purpose(None);
            }
        }
        self.refresh();
    }

    /// An unsent text stays, unless it was a change.
    fn set_purpose(&mut self, purpose: Option<Purpose>) {
        if matches!(self.purpose, Some(Purpose::Change(_))) {
            self.draft = TextEdit::default();
        }
        if let Some(Purpose::Change(id)) = purpose {
            let chat = self.open_chat();
            let mut messages = chat.into_iter().flat_map(|chat| &chat.messages);
            let before = messages.find(|message| message.id == id);
            let before = before.map_or_else(String::new, |message| message.text.clone());
            self.draft = TextEdit::new(&before);
        }
        self.purpose = purpose;
        self.marked = None;
    }

    /// What was meant for a message of one chat must not end up in another.
    pub(crate) fn forget_marks(&mut self) {
        self.set_purpose(None);
    }

    fn copy(&mut self, tx: &mut Tx) {
        let marked = self.marked.take();
        let chat = self.open_chat();
        let mut messages = chat.into_iter().flat_map(|chat| &chat.messages);
        if let Some(message) = messages.find(|message| Some(message.id) == marked) {
            tx.copy(message.text.clone());
        }
    }
}

/// Next to a bubble. A press of the other mouse button does the same.
pub fn more(message: &Message, theme: &Theme) -> El {
    let id = message.id;
    row()
        .key("more")
        .role("button")
        .label(tr!("note.more"))
        .focusable(true)
        .w(28.0)
        .h(28.0)
        .center()
        .radius(14.0)
        .hover_fill(theme.control_track)
        .on_press(move |screen: &mut Screen| screen.mark(id))
        .child(sign(&MORE, 20.0, theme.text_secondary))
}

pub fn opens_menu(bubble: El, message: &Message) -> El {
    let id = message.id;
    bubble.on_secondary_press(move |screen: &mut Screen, _, _| screen.mark(id))
}

/// What can be done with the marked message.
pub fn menu(chat: &Chat, message: &Message, theme: &Theme) -> El {
    let ours = message.is_ours();
    let mut signs = row().gap(4.0);
    for (index, sign) in REACTIONS.into_iter().enumerate() {
        signs = signs.child(reaction(index, sign, message, theme));
    }
    let actions = actions(chat, message, theme);
    let mut deleting = row().gap(6.0).child(deletes(
        "delete-here",
        tr!("note.delete"),
        theme,
        |backend, chat, id| backend.delete_message(chat, id),
    ));
    if ours {
        deleting = deleting.child(deletes(
            "take-back",
            tr!("note.take-back"),
            theme,
            |backend, chat, id| backend.take_back(chat, id),
        ));
    }
    let menu = col()
        .key("menu")
        .padding(8.0)
        .gap(8.0)
        .radius(14.0)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .child(signs)
        .child(actions)
        .child(keeping(message, theme))
        .child(deleting);
    let menu = if ours {
        menu.child(note(tr!("note.take-back.limits"), theme).w(300.0))
    } else {
        menu
    };
    let line = row().w_full().py(4.0);
    if message.state == State::Received {
        line.child(menu)
    } else {
        line.child(rune::spacer()).child(menu)
    }
}

/// Passing it on, and finding it again.
fn keeping(message: &Message, theme: &Theme) -> El {
    let is_starred = message.notes.is_starred;
    let star = if is_starred {
        tr!("note.unstar")
    } else {
        tr!("note.star")
    };
    let star = quiet_button("star", star, theme).on_press(move |screen: &mut Screen| {
        screen.with_marked(|backend, chat, id| backend.star(chat, id, !is_starred));
    });
    let keeping = forwarding::offer(message, theme).into_iter();
    keeping.fold(row().gap(6.0), El::child).child(star)
}

fn actions(chat: &Chat, message: &Message, theme: &Theme) -> El {
    let reply = quiet_button("reply", tr!("note.reply"), theme).on_press(|screen: &mut Screen| {
        let purpose = screen.marked.map(Purpose::Reply);
        screen.set_purpose(purpose);
    });
    let mut actions = row().gap(6.0).child(reply);
    if !message.text.is_empty() {
        actions =
            actions.child(quiet_button("copy", tr!("note.copy"), theme).on_press(Screen::copy));
    }
    let is_place = Place::read(&message.text).is_some();
    if message.is_changeable(chat.minute * 60_000) && !is_place {
        let change = quiet_button("change", tr!("note.change"), theme);
        actions = actions.child(change.on_press(|screen: &mut Screen| {
            let purpose = screen.marked.map(Purpose::Change);
            screen.set_purpose(purpose);
        }));
    }
    actions
}

fn deletes(key: &'static str, label: &'static str, theme: &Theme, action: Action) -> El {
    quiet_button(key, label, theme).on_press(move |screen: &mut Screen| screen.with_marked(action))
}

fn reaction(index: usize, sign: &'static str, message: &Message, theme: &Theme) -> El {
    let is_ours = message.notes.ours == sign;
    row()
        .key(format!("reaction-{index}"))
        .role("button")
        .label(tr!("note.react", sign = sign))
        .focusable(true)
        .w(36.0)
        .h(36.0)
        .center()
        .radius(18.0)
        .fill(if is_ours {
            accent()
        } else {
            theme.control_track
        })
        .on_press(move |screen: &mut Screen| {
            let sign = if is_ours { "" } else { sign };
            screen.with_marked(|backend, chat, id| backend.react(chat, id, sign));
        })
        .child(text(sign).font(type_::TITLE))
}

/// The reactions of both people, below a bubble.
pub fn reactions(message: &Message, theme: &Theme) -> Option<El> {
    let signs = [&message.notes.theirs, &message.notes.ours];
    let signs: Vec<&str> = signs
        .into_iter()
        .map(String::as_str)
        .filter(|sign| !sign.is_empty())
        .collect();
    if signs.is_empty() {
        return None;
    }
    let shown = row()
        .key("reactions")
        .role("image")
        .label(tr!("note.reactions", signs = signs.join(" ")))
        .px(8.0)
        .h(24.0)
        .center_y()
        .radius(12.0)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .child(text(signs.join(" ")).font(type_::LABEL));
    let line = row().w_full().px(8.0);
    Some(if message.state == State::Received {
        line.child(shown)
    } else {
        line.child(rune::spacer()).child(shown)
    })
}

/// The beginning of the message that another one answers. Pressing it leads there.
pub fn quote(chat: &Chat, of: EventId, colour: Color) -> El {
    let with = chat.with;
    let original = chat.messages.iter().find(|message| message.id == of);
    let words = match original {
        Some(message) => said(message),
        None => tr!("note.missing").to_owned(),
    };
    let words = text(words)
        .font(type_::LABEL.lh(16.0))
        .color(colour.alpha(0.8))
        .max_lines(2)
        .shrink()
        .min_w(0.0);
    row()
        .key("quote")
        .on_press(move |screen: &mut Screen, tx: &mut Tx| screen.jump(with, of, tx))
        .px(8.0)
        .gap(8.0)
        .shrink()
        .min_w(0.0)
        .child(row().w(2.0).h(18.0).radius(1.0).fill(colour))
        .child(words)
}

/// Above the text field, while it is for something else than a new message.
pub fn purpose(screen: &Screen, chat: &Chat, theme: &Theme) -> Option<El> {
    let purpose = screen.purpose?;
    let title = match purpose {
        Purpose::Reply(_) => tr!("note.replying"),
        Purpose::Change(_) => tr!("note.changing"),
    };
    let title = text(title).font(type_::LABEL).color(theme.text);
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .child(title)
        .child(quote(chat, purpose.of(), theme.text));
    let close = round_button("no-purpose", &CLOSE, tr!("button.cancel"), theme)
        .on_press(|screen: &mut Screen| screen.set_purpose(None));
    Some(
        row()
            .key("purpose")
            .w_full()
            .px(16.0)
            .pt(10.0)
            .gap(8.0)
            .center_y()
            .child(words)
            .child(close),
    )
}
