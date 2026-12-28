// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A conversation. What needs an answer or an action is above the messages, and everything else about the contact
//! is one press on their name away.

use crate::chats::{Chat, ago};
use crate::parts::{accent, avatar, note, pill, problem, warning};
use crate::screen::Screen;
use crate::signs::{DELIVERED, FAILED, NEXT, SEND, SENT, WAITING, sign};
use crate::{checking, introducing, invites, pictures, voice};
use crate::{tr, tr_count};
use alkanet_envelope_core::Media;
use alkanet_messaging_core::{Message, Obstacle, Standing, State};
use alkanet_routes_core::Mode;
use rune::tok::{Theme, type_};
use rune::{Color, El, Icon, ScrollSpec, col, hairline, row, spacer, text, text_input};

/// In minutes. After a longer pause, the time is written between two messages.
const PAUSE: u64 = 60;

pub fn view(area: El, screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let area = area
        .child(header(chat, theme))
        .child(hairline(theme.card_border));
    let area = notices(area, screen, chat, theme);
    let area = area.child(
        messages(screen, chat, theme)
            .scroll(ScrollSpec::stick_bottom())
            .grow(1.0)
            .min_h(0.0),
    );
    let area = match problem(screen) {
        Some(problem) => area.child(row().w_full().px(16.0).py(6.0).child(problem)),
        None => area,
    };
    // Whoever has a public address decides first whether we can write.
    if chat.standing == Standing::Blocked || chat.asked {
        area
    } else {
        pictures::takes_files(area.child(composer(screen, theme)), chat.with)
    }
}

fn header(chat: &Chat, theme: &Theme) -> El {
    let name = text(chat.name.clone())
        .key("open-name")
        .font(type_::TITLE.lh(18.0))
        .color(theme.text)
        .max_lines(1);
    let state = text(state(chat))
        .key("checked")
        .font(type_::LABEL.lh(16.0))
        .color(theme.text_secondary)
        .max_lines(1);
    row()
        .key("about")
        .role("button")
        .label(tr!("chat.about", name = chat.name))
        .focusable(true)
        .w_full()
        .h(60.0)
        .px(16.0)
        .gap(12.0)
        .center_y()
        .on_press(Screen::open_about)
        .child(avatar(&chat.name, chat.color(), 38.0))
        .child(col().grow(1.0).min_w(0.0).gap(1.0).child(name).child(state))
        .child(sign(&NEXT, 16.0, theme.text_secondary))
}

/// Who this is and how messages travel, as briefly as possible.
fn state(chat: &Chat) -> String {
    let who = match chat.standing {
        Standing::Blocked => tr!("chat.short.blocked"),
        Standing::Unconfirmed | Standing::Requested => tr!("chat.short.unconfirmed"),
        Standing::Confirmed => checking::brief(chat),
    };
    let route = match chat.mode {
        Mode::Fast => tr!("chat.short.fast"),
        Mode::Private => tr!("chat.short.private"),
    };
    tr!("chat.short", who = who, route = route)
}

/// Only what a person has to know or do now.
fn notices(area: El, screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let mut notices = col().w_full().px(16.0).gap(8.0);
    let mut count = 0;
    let blocked = (chat.standing == Standing::Blocked)
        .then(|| ("standing", tr!("chat.blocked", name = chat.name)));
    let waiting = waiting(screen, chat).map(|reason| ("waiting", reason));
    let doubt = invites::doubt(chat).map(|doubt| ("doubt", doubt));
    for (key, text) in [blocked, waiting, doubt].into_iter().flatten() {
        notices = notices.child(warning(text).key(key));
        count += 1;
    }
    if count == 0 && chat.suggestions.is_empty() {
        return area;
    }
    area.child(introducing::suggestions(notices, chat, theme).py(10.0))
        .child(hairline(theme.card_border))
}

/// Why messages do not move, if we know that they cannot.
fn waiting(screen: &Screen, chat: &Chat) -> Option<String> {
    let name = &chat.name;
    match chat.obstacle {
        Some(Obstacle::TheirRelay) => Some(tr!("chat.wait.their-relay", name = name)),
        Some(Obstacle::OurRelay) => Some(tr!("chat.wait.our-relay", name = name)),
        None if screen.tor_missing && chat.mode == Mode::Private => {
            Some(tr!("chat.wait.tor").to_owned())
        }
        None => None,
    }
}

fn messages(screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let mut messages = col().key("messages").w_full().px(16.0).py(12.0).gap(4.0);
    messages = messages.child(pill(tr!("chat.encrypted").to_owned(), theme));
    if chat.is_public() {
        messages = messages.child(pill(tr!("public.origin").to_owned(), theme));
    }
    if let Some(origin) = introducing::brief(screen, chat) {
        messages = messages.child(pill(origin, theme).key("origin"));
    }
    let mut before = None;
    let pictures = chat.messages.iter().filter(|one| is_picture(one));
    let mut older = pictures.count().saturating_sub(pictures::NEWEST);
    for (index, message) in chat.messages.iter().enumerate() {
        let age = chat.age(message);
        if before.is_none_or(|before: u64| before.saturating_sub(age) >= PAUSE) {
            messages = messages.child(pill(ago(age), theme));
        }
        before = Some(age);
        let content = match &message.attachment {
            Some(recording) if recording.media() == Media::Voice => {
                voice::in_chat(screen, message, recording, theme)
            }
            Some(picture) => {
                let is_new = older == 0;
                older = older.saturating_sub(1);
                pictures::in_chat(screen, message, picture, is_new, theme)
            }
            None => words(message, theme),
        };
        messages = messages.child(bubble(index, message, content, theme));
    }
    if chat.standing == Standing::Unconfirmed {
        let waiting = if chat.asked {
            tr!("public.waiting", name = chat.name)
        } else {
            tr!("chat.unconfirmed.short", name = chat.name)
        };
        messages = messages.child(pill(waiting, theme).key("standing"));
    }
    match chat.unreadable {
        0 => messages,
        count => messages
            .child(note(tr_count!("chat.unreadable", u64::from(count)), theme).key("unreadable")),
    }
}

fn is_picture(message: &Message) -> bool {
    let attachment = message.attachment.as_ref();
    attachment.is_some_and(|attachment| attachment.media() == Media::Picture)
}

fn words(message: &Message, theme: &Theme) -> El {
    let received = message.state == State::Received;
    let content = text(message.text.clone())
        .font(type_::BODY.lh(19.0))
        .color(if received { theme.text } else { Color::WHITE })
        .shrink()
        .min_w(0.0)
        .wrap()
        .selectable(true);
    row().px(8.0).py(4.0).shrink().min_w(0.0).child(content)
}

fn bubble(index: usize, message: &Message, content: El, theme: &Theme) -> El {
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
    let Some((which, label)) = progress(message.state) else {
        return line.child(bubble).child(spacer());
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
    line.child(bubble.child(mark))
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

fn composer(screen: &Screen, theme: &Theme) -> El {
    let recording = screen.recording.as_ref();
    if let Some(draft) = recording.filter(|draft| Some(draft.to) == screen.open) {
        return voice::recorder(screen, draft, theme);
    }
    let input = text_input(&screen.draft, type_::BODY.lh(20.0))
        .key("draft")
        .label(tr!("chat.message"))
        .grow(1.0)
        .color(theme.text)
        .placeholder(tr!("chat.message"), theme.text_secondary)
        .on_edit(|screen: &mut Screen| &mut screen.draft)
        .on_submit(|screen: &mut Screen, _| screen.send());
    let input = row()
        .grow(1.0)
        .min_w(0.0)
        .min_h(40.0)
        .px(16.0)
        .py(9.0)
        .radius(20.0)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .child(input);
    let is_empty = screen.draft.text.trim().is_empty();
    let send = if is_empty {
        voice::microphone()
    } else {
        voice::sending_button("send", &SEND, tr!("chat.send")).on_press(Screen::send)
    };
    row()
        .w_full()
        .px(16.0)
        .py(12.0)
        .gap(8.0)
        .items_end()
        .child(pictures::attach_button(theme))
        .child(input)
        .child(send)
}
