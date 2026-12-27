// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The main area: a conversation, or one of the [`forms`].

use crate::about;
use crate::checking;
use crate::forms;
use crate::introducing;
use crate::invites;
use crate::parts::{accent, button, note, problem, quiet_button, warning};
use crate::screen::{Chat, Panel, Screen};
use crate::telling;
use crate::{tr, tr_count};
use alkanet_messaging_core::{Message, Obstacle, Standing, State};
use alkanet_routes_core::Mode;
use rune::tok::{Theme, radius, type_};
use rune::{Color, El, ScrollSpec, col, row, spacer, text, text_input};

pub fn view(screen: &Screen, theme: &Theme) -> El {
    let area = col().grow(1.0).h_full().min_w(0.0).padding(16.0).gap(12.0);
    let area = match (&screen.panel, screen.open_chat()) {
        (Panel::Invite, _) => invites::invite(area, screen, theme),
        (Panel::NewInvite(invite), _) => invites::new_invite(area, invite, theme),
        (Panel::Me, _) => telling::me(area, screen, theme),
        (Panel::UseInvite, _) => invites::use_invite(area, screen, theme),
        (Panel::HowToCheck, Some(chat)) => checking::how(area, chat, theme),
        (Panel::Check(way), Some(chat)) => checking::check(area, screen, chat, *way, theme),
        (Panel::Different(way), Some(chat)) => checking::different(area, chat, *way, theme),
        (Panel::Introduce, Some(chat)) => introducing::choose(area, screen, chat, theme),
        (Panel::IntroduceTo(_), Some(_)) => introducing::names(area, screen, theme),
        (Panel::Meet(suggestion), Some(chat)) => {
            introducing::meet(area, screen, (chat, suggestion), theme)
        }
        (Panel::About, Some(chat)) => about::view(area, screen, chat, theme),
        (Panel::Delete, Some(chat)) => forms::delete(area, chat, theme),
        (Panel::Direct, Some(chat)) => forms::direct(area, chat, theme),
        (_, Some(chat)) if chat.standing == Standing::Requested => {
            invites::request(area, screen, chat, theme)
        }
        (_, Some(chat)) => conversation(area, screen, chat, theme),
        (_, None) => area.child(note(tr!("chat.empty"), theme)),
    };
    let area = match problem(screen) {
        Some(problem) => area.child(problem),
        None => area,
    };
    let writable = |chat: &Chat| !matches!(chat.standing, Standing::Blocked | Standing::Requested);
    if screen.panel == Panel::Chat && screen.open_chat().is_some_and(writable) {
        area.child(composer(screen, theme))
    } else {
        area
    }
}

fn conversation(area: El, screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let mut messages = col().key("messages").w_full().gap(6.0);
    for (index, message) in chat.messages.iter().enumerate() {
        messages = messages.child(bubble(index, message, theme));
    }
    let area = area
        .child(header(chat, theme))
        .child(note(route(chat.mode), theme).key("route"));
    let area = match waiting(screen, chat) {
        Some(reason) => area.child(warning(reason).key(tr!("chat.state.waiting"))),
        None => area,
    };
    let area = match standing(chat) {
        Some(explanation) if chat.standing == Standing::Blocked => {
            area.child(warning(explanation).key("standing"))
        }
        Some(explanation) => area.child(note(explanation, theme).key("standing")),
        None => area,
    };
    // Who introduced someone says the same, and more.
    let is_new = chat.introduced_by.is_some() && chat.checked.is_none();
    let area = match checking::state(chat).filter(|_| !is_new) {
        Some(state) => area.child(note(state, theme).key("checked")),
        None => area,
    };
    let area =
        introducing::suggestions(introducing::origin(area, screen, chat, theme), chat, theme);
    let area = match invites::doubt(chat) {
        Some(doubt) => area.child(warning(doubt).key("doubt")),
        None => area,
    };
    let area = area.child(
        messages
            .scroll(ScrollSpec::stick_bottom())
            .grow(1.0)
            .min_h(0.0),
    );
    if chat.unreadable == 0 {
        return area;
    }
    let count = chat.unreadable;
    area.child(note(tr_count!("chat.unreadable", u64::from(count)), theme).key("unreadable"))
}

fn header(chat: &Chat, theme: &Theme) -> El {
    let check = quiet_button("check", tr!("chat.check"), theme);
    let more = quiet_button("about", tr!("chat.more"), theme)
        .on_press(|screen: &mut Screen| screen.open_about());
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            text(chat.name.clone())
                .key("open-name")
                .font(type_::TITLE)
                .color(theme.text)
                .grow(1.0)
                .min_w(0.0)
                .max_lines(1),
        )
        .child(mode_button(chat, theme))
        .child(check.on_press(Screen::start_check))
        .child(more)
}

/// What to tell a person before they trust the other side, if anything.
fn standing(chat: &Chat) -> Option<String> {
    let name = &chat.name;
    match chat.standing {
        Standing::Confirmed | Standing::Requested => None,
        Standing::Unconfirmed => Some(tr!("chat.unconfirmed", name = name)),
        Standing::Blocked => Some(tr!("chat.blocked", name = name)),
    }
}

fn route(mode: Mode) -> &'static str {
    match mode {
        Mode::Fast => tr!("chat.route.fast"),
        Mode::Private => tr!("chat.route.private"),
    }
}

fn mode_button(chat: &Chat, theme: &Theme) -> El {
    match chat.mode {
        Mode::Fast => quiet_button("mode", tr!("chat.use-tor"), theme)
            .on_press(|screen: &mut Screen| screen.set_mode(Mode::Private)),
        Mode::Private => quiet_button("mode", tr!("chat.leave-tor"), theme)
            .on_press(|screen: &mut Screen| screen.show(Panel::Direct)),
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

fn bubble(index: usize, message: &Message, theme: &Theme) -> El {
    let received = message.state == State::Received;
    let color = if received { theme.card } else { accent() };
    let content = text(message.text.clone())
        .font(type_::BODY.lh(19.0))
        .color(if received { theme.text } else { Color::WHITE })
        .wrap()
        .selectable(true);
    let bubble = col()
        .px(12.0)
        .py(8.0)
        .radius(radius::LG)
        .fill(color)
        .max_w(460.0)
        .child(content);
    let line = row()
        .key(format!("message-{index}"))
        .w_full()
        .gap(8.0)
        .center_y();
    if received {
        return line.child(bubble).child(spacer());
    }
    let state = text(describe(message.state))
        .font(type_::SECTION)
        .color(theme.text_secondary);
    line.child(spacer()).child(state).child(bubble)
}

fn describe(state: State) -> &'static str {
    match state {
        State::Waiting => tr!("chat.state.waiting"),
        State::Sent => tr!("chat.state.sent"),
        State::Delivered => tr!("chat.state.delivered"),
        State::Failed => tr!("chat.state.failed"),
        State::Received => "",
    }
}

fn composer(screen: &Screen, theme: &Theme) -> El {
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
        .min_h(40.0)
        .px(12.0)
        .py(9.0)
        .radius(radius::LG)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .child(input);
    let send = button("send", tr!("chat.send")).on_press(Screen::send);
    row().w_full().gap(8.0).center_y().child(input).child(send)
}
