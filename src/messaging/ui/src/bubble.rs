// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! One message in a conversation.

use crate::chats::Chat;
use crate::parts::accent;
use crate::screen::Screen;
use crate::side::said;
use crate::signs::{DELIVERED, FAILED, SENT, STAR, WAITING, sign};
use crate::{notes, opening, pictures, sharing, tr, voice};
use alkanet_envelope_core::{Media, Place};
use alkanet_messaging_core::{Message, State};
use rune::tok::{Theme, type_};
use rune::{Color, El, Icon, col, row, spacer, text};

/// The message itself, with what it answers.
pub fn content(screen: &Screen, chat: &Chat, message: &Message, is_new: bool, theme: &Theme) -> El {
    let colour = colour(message, theme);
    if message.notes.is_gone {
        let gone = text(said(message)).font(type_::BODY.lh(19.0));
        return row()
            .key("gone")
            .px(8.0)
            .py(4.0)
            .child(gone.color(colour.alpha(0.7)));
    }
    let shown = match &message.attachment {
        Some(attachment) if message.notes.is_once => opening::in_chat(message, attachment, colour),
        Some(recording) if recording.media() == Media::Voice => {
            voice::in_chat(screen, message, recording, theme)
        }
        Some(picture) => pictures::in_chat(screen, message, picture, is_new, theme),
        None => match Place::read(&message.text) {
            Some(place) => sharing::in_chat(&place, colour, theme),
            None => words(message, theme),
        },
    };
    let quote = message.notes.answers;
    let quote = quote.map(|of| notes::quote(chat, of, colour));
    let marks = marks(message, colour);
    let origin = message.is_forwarded().then(|| {
        let origin = text(tr!("note.forwarded")).font(type_::LABEL);
        let line = row().key("forwarded").px(8.0).pt(2.0);
        line.child(origin.color(colour.alpha(0.7)))
    });
    if quote.is_none() && marks.is_none() && origin.is_none() {
        return shown;
    }
    let all = [origin, quote, Some(shown), marks].into_iter().flatten();
    all.fold(col().pt(4.0).gap(2.0).shrink().min_w(0.0), El::child)
}

/// Whether it was changed, and whether we starred it.
fn marks(message: &Message, colour: Color) -> Option<El> {
    let colour = colour.alpha(0.7);
    let changed = (message.notes.changed_at > 0).then(|| {
        let changed = text(tr!("note.changed")).font(type_::LABEL);
        changed.color(colour).key("changed")
    });
    let starred = message.notes.is_starred.then(|| {
        let star = row().key("starred").role("image");
        star.label(tr!("note.starred"))
            .child(sign(&STAR, 13.0, colour))
    });
    if changed.is_none() && starred.is_none() {
        return None;
    }
    let line = row().px(8.0).pb(4.0).gap(6.0).center_y();
    Some(
        [starred, changed]
            .into_iter()
            .flatten()
            .fold(line, El::child),
    )
}

const fn colour(message: &Message, theme: &Theme) -> Color {
    match message.state {
        State::Received => theme.text,
        _ => Color::WHITE,
    }
}

pub fn is_picture(message: &Message) -> bool {
    let attachment = message.attachment.as_ref();
    attachment.is_some_and(|attachment| attachment.media() == Media::Picture)
}

fn words(message: &Message, theme: &Theme) -> El {
    let content = text(message.text.clone())
        .font(type_::BODY.lh(19.0))
        .color(colour(message, theme))
        .shrink()
        .min_w(0.0)
        .wrap()
        .selectable(true);
    row().px(8.0).py(4.0).shrink().min_w(0.0).child(content)
}

pub fn bubble(index: usize, message: &Message, content: El, theme: &Theme) -> El {
    let received = message.state == State::Received;
    let color = if received { theme.card } else { accent() };
    let bubble = row()
        .px(4.0)
        .py(4.0)
        .gap(8.0)
        .items_end()
        .radius(16.0)
        .fill(color)
        .max_w(460.0)
        .shrink()
        .min_w(0.0)
        .child(content);
    let line = row()
        .key(format!("message-{index}"))
        .w_full()
        .gap(8.0)
        .center_y();
    let more = (!message.notes.is_gone).then(|| notes::more(message, theme));
    let Some((which, label)) = progress(message.state) else {
        let line = line.child(notes::opens_menu(bubble, message));
        let line = more.into_iter().fold(line, El::child);
        return line.child(spacer());
    };
    let mark = row()
        .role("image")
        .label(label)
        .h(24.0)
        .pr(6.0)
        .center_y()
        .child(sign(which, 14.0, Color::WHITE));
    let line = line.child(spacer());
    let line = if message.state == State::Failed {
        line.child(text(label).font(type_::LABEL).color(crate::fields::wrong()))
    } else {
        line
    };
    let line = more.into_iter().fold(line, El::child);
    line.child(notes::opens_menu(bubble.child(mark), message))
}

/// How far one of our messages got.
fn progress(state: State) -> Option<(&'static Icon, &'static str)> {
    Some(match state {
        State::Waiting => (&WAITING, tr!("chat.state.waiting")),
        State::Sent => (&SENT, tr!("chat.state.sent")),
        State::Delivered => (&DELIVERED, tr!("chat.state.delivered")),
        State::Failed => (&FAILED, tr!("chat.state.failed")),
        State::Received => return None,
    })
}
