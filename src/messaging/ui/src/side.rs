// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The list of chats, like in other messengers.

use crate::chats::{Chat, ago};
use crate::finding;
use crate::locking::lock_button;
use crate::parts::{accent, heading, quiet_button, round_button};
use crate::screen::{Panel, Screen};
use crate::signs::{CLOSE, MUTED, PIN, PLUS, SEARCH, sign};
use crate::{tr, tr_count};
use alkanet_envelope_core::{Media, Place};
use alkanet_messaging_core::{Attachment, Habits, Label, Message, Standing};
use rune::tok::{Theme, radius, type_};
use rune::{Color, El, ScrollSpec, Tx, col, row, text};

const WIDTH: f32 = 280.0;

pub fn view(screen: &Screen, theme: &Theme) -> El {
    let draw = |index, chat: &Chat| {
        let is_open =
            screen.panel == Panel::Chat && screen.open == Some(chat.with) && !screen.is_narrow();
        let face = screen.face_of(chat, 42.0);
        contact(index, chat, (is_open, screen.habits), face, theme)
    };
    let list = if screen.finding.is_open {
        finding::view(screen, draw, theme)
    } else {
        list(screen, draw, theme)
    };
    let side = if screen.is_narrow() {
        col().w_full()
    } else {
        col().w(WIDTH)
    };
    side.h_full()
        .padding(10.0)
        .gap(10.0)
        .fill(theme.card)
        .child(header(screen, theme))
        .child(updates_button(theme))
        .child(list)
}

fn list(screen: &Screen, draw: impl Fn(usize, &Chat) -> El, theme: &Theme) -> El {
    let mut chats = col().key("contacts").w_full().gap(2.0);
    let mut has_archive = screen.finding.in_archive;
    for (index, chat) in screen.chats.iter().enumerate() {
        has_archive |= chat.is_archived();
        if chat.is_archived() == screen.finding.in_archive {
            chats = chats.child(draw(index, chat));
        }
    }
    if has_archive {
        chats = chats.child(archive(screen, theme));
    }
    chats
        .scroll(ScrollSpec::default())
        .on_scroll_offset_state(|screen: &mut Screen, at, tx| screen.list_scrolled(at, tx))
        .grow(1.0)
        .min_h(0.0)
}

/// Leads to the archived chats, and back.
fn archive(screen: &Screen, theme: &Theme) -> El {
    let label = if screen.finding.in_archive {
        tr!("side.no-archive")
    } else {
        tr!("side.archive")
    };
    let button = quiet_button("archived", label, theme);
    let button = button.on_press(|screen: &mut Screen| {
        screen.finding.in_archive = !screen.finding.in_archive;
    });
    row().w_full().py(8.0).child(button)
}

/// Leads to the updates of the last day, which are not in any chat.
fn updates_button(theme: &Theme) -> El {
    let button = quiet_button("updates", tr!("side.updates"), theme);
    let button = button.on_press(Screen::show_updates);
    row().w_full().px(4.0).child(button)
}

fn header(screen: &Screen, theme: &Theme) -> El {
    let me = row()
        .key("me")
        .role("button")
        .label(tr!("side.me"))
        .focusable(true)
        .radius(18.0)
        .on_press(Screen::open_me)
        .child(screen.own_face(crate::chat_id::Account::Private, 36.0));
    let new = round_button("new-chat", &PLUS, tr!("side.new"), theme)
        .on_press(|screen: &mut Screen| screen.show(Panel::New));
    let find = if screen.finding.is_open {
        let close = round_button("stop-finding", &CLOSE, tr!("find.stop"), theme);
        close.on_press(Screen::stop_finding)
    } else {
        let open = round_button("find", &SEARCH, tr!("find.label"), theme);
        open.on_press(|screen: &mut Screen, tx: &mut Tx| screen.find(None, tx))
    };
    row()
        .w_full()
        .px(4.0)
        .gap(8.0)
        .center_y()
        .child(me)
        .child(heading(tr!("side.title"), theme).grow(1.0).min_w(0.0))
        .child(find)
        .child(lock_button(theme))
        .child(new)
}

fn contact(
    index: usize,
    chat: &Chat,
    (open, habits): (bool, Habits),
    face: El,
    theme: &Theme,
) -> El {
    let with = chat.with;
    row()
        .key(format!("contact-{index}"))
        .role("button")
        .label(label(chat))
        .focusable(true)
        .w_full()
        .px(8.0)
        .py(9.0)
        .gap(10.0)
        .center_y()
        .radius(radius::MD)
        .fill(if open {
            theme.control_off
        } else {
            Color::TRANSPARENT
        })
        .on_press(move |screen: &mut Screen| screen.show_chat(with))
        .child(face)
        .child(summary(chat, habits, theme))
}

/// The name and the last message, with when it was.
fn summary(chat: &Chat, habits: Habits, theme: &Theme) -> El {
    let last = chat.messages.last();
    let (line, color) = match (chat.standing, chat.suggestions.first()) {
        (Standing::Requested, _) if chat.is_public() => {
            (tr!("side.public-request").to_owned(), theme.text)
        }
        (Standing::Requested, _) => (tr!("side.request").to_owned(), theme.text),
        (_, Some(met)) => (tr!("side.suggestion", name = met.name), theme.text),
        _ if habits.hides_messages && last.is_some() => {
            (tr!("side.hidden").to_owned(), theme.text_secondary)
        }
        _ => (
            last.map_or_else(|| begun(chat).to_owned(), said),
            theme.text_secondary,
        ),
    };
    let when = last.map(|message| ago(chat.age(message)));
    let above = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            text(chat.title().to_owned())
                .font(type_::TITLE)
                .color(theme.text)
                .grow(1.0)
                .min_w(0.0)
                .max_lines(1),
        )
        .child(
            text(when.unwrap_or_default())
                .font(type_::SECTION)
                .color(theme.text_secondary),
        );
    let below = below(chat, (line, color), theme);
    col()
        .gap(3.0)
        .grow(1.0)
        .min_w(0.0)
        .child(above)
        .child(below)
}

/// The last message, and what we did with this chat.
fn below(chat: &Chat, (line, color): (String, Color), theme: &Theme) -> El {
    let below = row().w_full().gap(6.0).center_y().child(
        text(line)
            .font(type_::BODY)
            .color(color)
            .grow(1.0)
            .min_w(0.0)
            .max_lines(1),
    );
    let signs = [(Label::Muted, &MUTED), (Label::Pinned, &PIN)];
    let signs = signs
        .into_iter()
        .filter(|(label, _)| chat.labels.has(*label));
    let below = signs.fold(below, |below, (_, which)| {
        below.child(sign(which, 14.0, theme.text_secondary))
    });
    if chat.is_new() {
        below.child(badge(chat, theme))
    } else {
        below
    }
}

/// What to say about a chat without messages.
fn begun(chat: &Chat) -> &'static str {
    match chat.standing {
        Standing::Unconfirmed => tr!("chat.short.unconfirmed"),
        Standing::Blocked => tr!("chat.short.blocked"),
        Standing::Confirmed | Standing::Requested => tr!("side.begun"),
    }
}

/// How many messages are new. A request has none, but also waits for us.
fn badge(chat: &Chat, theme: &Theme) -> El {
    let is_quiet = chat.labels.has(Label::Muted) && chat.standing != Standing::Requested;
    let count = match chat.unread {
        0 => String::new(),
        count @ 1..100 => count.to_string(),
        _ => "99+".to_owned(),
    };
    let size = if count.is_empty() { 10.0 } else { 18.0 };
    row()
        .h(size)
        .min_w(size)
        .px(if count.len() > 1 { 5.0 } else { 0.0 })
        .center()
        .radius(size / 2.0)
        .fill(if is_quiet {
            theme.control_track
        } else {
            accent()
        })
        .child(text(count).font(type_::SECTION).color(Color::WHITE))
}

fn label(chat: &Chat) -> String {
    match chat.unread {
        0 => chat.title().to_owned(),
        count => tr_count!("side.unread", count as u64, name = chat.name),
    }
}

pub fn said(message: &Message) -> String {
    if message.notes.is_gone && message.notes.is_once {
        return tr!("once.opened").to_owned();
    }
    if message.notes.is_gone {
        return tr!("note.gone").to_owned();
    }
    match message.attachment.as_ref().map(Attachment::media) {
        Some(Media::Picture) => tr!("side.picture").to_owned(),
        Some(Media::Voice) => tr!("side.voice").to_owned(),
        None => match Place::read(&message.text) {
            Some(place) if place.name.is_empty() => tr!("place.unnamed").to_owned(),
            Some(place) => tr!("side.place", name = place.name),
            None => message.text.clone(),
        },
    }
}
