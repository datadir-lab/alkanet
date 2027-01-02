// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A conversation. What needs an answer or an action is above the messages, and everything else about the contact
//! is one press on their name away.

use crate::chats::{Block, Chat, Devices, ago};
use crate::narrow::back_button;
use crate::parts::{note, pill, problem, quiet_button, warning};
use crate::screen::{Panel, Screen};
use crate::signs::{NEXT, SEND, sign};
use crate::{
    bubble, calling, checking, fading, introducing, invites, notes, pictures, sharing, voice,
};
use crate::{tr, tr_count};
use alkanet_messaging_core::{Change, Obstacle, Standing};
use alkanet_routes_core::Mode;
use rune::tok::{Theme, type_};
use rune::{El, ScrollSpec, col, hairline, row, text, text_input};

/// In minutes. After a longer pause, the time is written between two messages.
const PAUSE: u64 = 60;

pub fn view(area: El, screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let area = area
        .child(header(screen, chat, theme))
        .child(hairline(theme.card_border));
    let area = calling::bar(area, chat, theme);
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
        let purpose = notes::purpose(screen, chat, theme);
        let choices = sharing::choices(screen, theme);
        let above = [purpose, choices].into_iter().flatten();
        let area = above.fold(area, El::child);
        pictures::takes_files(area.child(composer(screen, theme)), chat.with)
    }
}

fn header(screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let face = screen.face_of(chat, 38.0);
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
    let about = row()
        .key("about")
        .role("button")
        .label(tr!("chat.about", name = chat.name))
        .focusable(true)
        .grow(1.0)
        .min_w(0.0)
        .h(60.0)
        .px(16.0)
        .gap(12.0)
        .center_y()
        .on_press(Screen::open_about)
        .child(face)
        .child(col().grow(1.0).min_w(0.0).gap(1.0).child(name).child(state))
        .child(sign(&NEXT, 16.0, theme.text_secondary));
    let header = row().w_full().center_y();
    if screen.is_narrow() {
        header.pl(12.0).child(back_button(theme)).child(about)
    } else {
        header.child(about)
    }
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
    let blocked = (chat.standing == Standing::Blocked).then(|| {
        let text = if chat.copies.block == Block::Copy {
            tr!("chat.copied").to_string()
        } else {
            tr!("chat.blocked", name = chat.name).to_string()
        };
        ("standing", text)
    });
    for device in &chat.copies.own {
        notices = notices.child(warning(tr!("chat.own_copied", name = device)).key("own-copied"));
        count += 1;
    }
    let waiting = waiting(screen, chat).map(|reason| ("waiting", reason));
    let doubt = invites::doubt(chat).map(|doubt| ("doubt", doubt));
    let lists = lists(chat).map(|reason| ("lists", reason));
    for (key, text) in [blocked, waiting, lists, doubt].into_iter().flatten() {
        notices = notices.child(warning(text).key(key));
        count += 1;
    }
    if chat.standing == Standing::Blocked {
        let unblock = quiet_button("unblock", tr!("chat.unblock"), theme)
            .on_press(|screen: &mut Screen| screen.show(Panel::Unblock));
        notices = notices.child(row().child(unblock));
    }
    if count == 0 && chat.suggestions.is_empty() {
        return area;
    }
    area.child(introducing::suggestions(notices, chat, theme).py(10.0))
        .child(hairline(theme.card_border))
}

/// What we know is missing about the contact's devices.
fn lists(chat: &Chat) -> Option<String> {
    if chat.standing == Standing::Blocked {
        None
    } else {
        match chat.devices {
            Devices::Old => Some(tr!("chat.list.old", name = chat.name)),
            Devices::Awaited => Some(tr!("chat.list.waiting", name = chat.name)),
            Devices::Known => None,
        }
    }
}

/// One line in the chat about news of the contact's account.
fn line(chat: &Chat, change: Change) -> String {
    let name = &chat.name;
    match change {
        Change::MainReplaced => tr!("chat.news.main", name = name),
        Change::PhraseReplaced => tr!("chat.news.phrase", name = name),
        Change::Devices { added, removed: 0 } => {
            tr_count!("chat.news.added", u64::from(added), name = name)
        }
        Change::Devices { added: 0, removed } => {
            tr_count!("chat.news.removed", u64::from(removed), name = name)
        }
        Change::Devices { .. } => tr!("chat.news.devices", name = name),
        Change::Conflict => tr!("chat.news.conflict", name = name),
        Change::Unblocked => tr!("chat.news.unblocked", name = name),
        Change::Copied => tr!("chat.news.copied", name = name),
    }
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
    messages = fading::brief(chat, theme)
        .into_iter()
        .fold(messages, El::child);
    if let Some(origin) = introducing::brief(screen, chat) {
        messages = messages.child(pill(origin, theme).key("origin"));
    }
    let mut before = None;
    let pictures = chat.messages.iter().filter(|one| bubble::is_picture(one));
    let mut older = pictures.count().saturating_sub(pictures::NEWEST);
    let mut lines = chat.lines.iter().peekable();
    for (index, message) in chat.messages.iter().enumerate() {
        let earlier = std::iter::from_fn(|| lines.next_if(|news| news.at <= message.at));
        let earlier = earlier.map(|news| pill(line(chat, news.change), theme).key("news"));
        messages = earlier.fold(messages, El::child);
        let age = chat.age(message);
        if before.is_none_or(|before: u64| before.saturating_sub(age) >= PAUSE) {
            messages = messages.child(pill(ago(age), theme));
        }
        before = Some(age);
        let is_new = older == 0;
        older = older.saturating_sub(usize::from(bubble::is_picture(message)));
        let shown = bubble::content(screen, chat, message, is_new, theme);
        messages = messages.child(if screen.found == Some(message.id) {
            bubble::bubble(index, message, shown, theme)
                .fill(theme.control_track)
                .radius(16.0)
        } else {
            bubble::bubble(index, message, shown, theme)
        });
        let reactions = notes::reactions(message, theme);
        messages = reactions.into_iter().fold(messages, El::child);
        if screen.marked == Some(message.id) {
            messages = messages.child(notes::menu(chat, message, theme));
        }
    }
    let later = lines.map(|news| pill(line(chat, news.change), theme).key("news"));
    ending(later.fold(messages, El::child), chat, theme)
}

/// What comes after the last message.
fn ending(mut messages: El, chat: &Chat, theme: &Theme) -> El {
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
        .child(sharing::open_button(theme))
        .child(input)
        .child(send)
}
