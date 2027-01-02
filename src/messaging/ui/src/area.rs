// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The main area: a conversation, or a page about something else.

use crate::chats::Chat;
use crate::narrow::back_button;
use crate::parts::{note, problem};
use crate::screen::{Panel, Screen};
use crate::{
    about, changing, chat, checking, forms, forwarding, introducing, invites, new_chat, opening,
    pictures, practising, public, relaying, sharing, telling, tr,
};
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::Standing;
use rune::tok::Theme;
use rune::{El, ScrollSpec, col, row};

/// Longer lines are hard to read.
const WIDTH: f32 = 480.0;

/// `width` is the width of the window.
pub fn view(screen: &Screen, width: f32, theme: &Theme) -> El {
    let area = col().grow(1.0).h_full().min_w(0.0);
    let body = col().w_full().max_w(WIDTH).gap(14.0);
    let body = match (&screen.panel, screen.open_chat()) {
        (Panel::New, _) | (_, None) if !screen.panel.is_independent() => {
            new_chat::view(body, screen, theme)
        }
        (Panel::Away, _) => body.child(note(tr!("sort.away"), theme).key("away")),
        (Panel::Invite, _) => invites::invite(body, screen, theme),
        (Panel::NewInvite(invite), _) => invites::new_invite(body, invite, theme),
        (Panel::Me, _) => telling::me(body, screen, theme),
        (Panel::NewPassphrase | Panel::SystemUnlock, _) => changing::view(body, screen, theme),
        (Panel::Public, _) => public::view(body, screen, theme),
        (Panel::Replace, _) => public::replace(body, theme),
        (Panel::GiveUp, _) => public::give_up(body, theme),
        (Panel::Relay, _) => relaying::form(body, screen, theme),
        (Panel::MoveRelay, _) => relaying::confirm(body, screen, theme),
        (Panel::UseInvite, _) => invites::use_invite(body, screen, theme),
        (Panel::Practice(practice), _) => practising::view(body, screen, *practice, width, theme),
        (Panel::HowToCheck, Some(chat)) => checking::how(body, chat, theme),
        (Panel::Check(way), Some(chat)) => checking::check(body, screen, chat, *way, theme),
        (Panel::Different(way), Some(chat)) => checking::different(body, chat, *way, theme),
        (Panel::Introduce, Some(chat)) => introducing::choose(body, screen, chat, theme),
        (Panel::IntroduceTo(_), Some(_)) => introducing::names(body, screen, theme),
        (Panel::Meet(suggestion), Some(chat)) => {
            introducing::meet(body, screen, (chat, suggestion), theme)
        }
        (Panel::Forward(..), Some(chat)) => forwarding::view(body, screen, chat, theme),
        (Panel::About, Some(chat)) => about::view(body, screen, chat, theme),
        (Panel::SendPicture(to) | Panel::Place(to), Some(chat)) if *to == chat.with => {
            sharing::before_sending(body, screen, &chat.name, theme)
        }
        (Panel::Picture(id), Some(chat)) => return picture(area, screen, chat, *id, theme),
        (Panel::Once, Some(chat)) => return opening::view(area, screen, chat, theme),
        (Panel::Delete, Some(chat)) => forms::delete(body, chat, theme),
        (Panel::Direct, Some(chat)) => forms::direct(body, chat, theme),
        (Panel::Unblock, Some(chat)) => forms::unblock(body, chat, theme),
        (_, Some(chat)) if chat.standing == Standing::Requested => {
            invites::request(body, screen, chat, theme)
        }
        (_, Some(chat)) => return chat::view(area, screen, chat, theme),
        (_, None) => body.child(note(tr!("new.first"), theme)),
    };
    let body = body.children(problem(screen));
    area.child(page(screen, body, theme))
}

/// A picture from the chat, large. The chat again if the picture is gone.
fn picture(area: El, screen: &Screen, chat: &Chat, id: EventId, theme: &Theme) -> El {
    let message = chat.messages.iter().find(|message| message.id == id);
    let Some(message) = message else {
        return chat::view(area, screen, chat, theme);
    };
    let area = area.child(bar(screen, theme));
    pictures::large(area, screen, message, theme)
}

/// With an arrow that leads back, always at the same place.
fn page(screen: &Screen, body: El, theme: &Theme) -> El {
    let body = row()
        .w_full()
        .px(20.0)
        .pb(24.0)
        .child(row().grow(1.0))
        .child(body.shrink().min_w(0.0))
        .child(row().grow(1.0));
    let body = col().key("page").w_full().child(body);
    let body = body.scroll(ScrollSpec::default()).grow(1.0).min_h(0.0);
    col()
        .w_full()
        .h_full()
        .child(bar(screen, theme))
        .child(body)
}

pub fn bar(screen: &Screen, theme: &Theme) -> El {
    let bar = row().w_full().h(56.0).px(12.0).center_y();
    if !screen.is_narrow() && matches!(screen.panel, Panel::Chat | Panel::Away) {
        bar
    } else {
        bar.child(back_button(theme))
    }
}

impl Panel {
    /// Whether it needs no open chat.
    const fn is_independent(&self) -> bool {
        matches!(
            self,
            Self::Invite
                | Self::Away
                | Self::NewInvite(_)
                | Self::Me
                | Self::NewPassphrase
                | Self::SystemUnlock
                | Self::UseInvite
                | Self::Public
                | Self::Replace
                | Self::GiveUp
                | Self::Relay
                | Self::MoveRelay
                | Self::Practice(_)
        )
    }

    /// Where the arrow leads.
    const fn before(&self) -> Self {
        match self {
            Self::Invite | Self::UseInvite => Self::New,
            Self::Public | Self::NewPassphrase | Self::SystemUnlock | Self::Relay => Self::Me,
            Self::MoveRelay => Self::Relay,
            Self::Replace | Self::GiveUp => Self::Public,
            Self::HowToCheck | Self::Introduce | Self::Delete | Self::Direct => Self::About,
            Self::Check(_) | Self::Different(_) => Self::HowToCheck,
            Self::IntroduceTo(_) => Self::Introduce,
            Self::Practice(practice) => practice.origin(),
            _ => Self::Chat,
        }
    }
}

impl Screen {
    pub(crate) fn back(&mut self) {
        match self.panel.before() {
            Panel::About => self.open_about(),
            Panel::Me => self.open_me(),
            before => self.show(before),
        }
    }
}
