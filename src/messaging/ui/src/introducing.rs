// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Introducing two contacts to each other, and meeting someone through a contact. See ADR-0037.

use crate::chat_id::ChatId;
use crate::chats::Chat;
use crate::fields::field;
use crate::forms::done;
use crate::inputs::Input;
use crate::parts::{button, heading, note, quiet_button};
use crate::screen::{Panel, Screen};
use crate::tr;
use alkanet_messaging_core::{Names, Standing, Suggestion};
use rune::tok::Theme;
use rune::{El, TextEdit, Tx, col, row};

impl Screen {
    fn name_of(&self, with: ChatId) -> Option<&str> {
        let chat = self.chats.iter().find(|chat| chat.with == with);
        chat.map(|chat| chat.name.as_str())
    }

    /// Our own names for people can be private, so the fields start empty.
    fn introduce_to(&mut self, second: ChatId) {
        self.first_name = TextEdit::default();
        self.second_name = TextEdit::default();
        self.show(Panel::IntroduceTo(second));
    }

    fn introduce(&mut self, tx: &mut Tx) {
        let (Some(first), &Panel::IntroduceTo(second)) = (self.open, &self.panel) else {
            return;
        };
        if !self.are_complete(&[Input::First, Input::Second], tx) {
            return;
        }
        let names = [&self.first_name, &self.second_name].map(|name| name.text.trim().to_owned());
        let pair = [(first, names[0].as_str()), (second, names[1].as_str())];
        if self.attempt(|backend| backend.introduce(pair)).is_some() {
            self.show(Panel::Chat);
        }
    }

    fn open_meet(&mut self, suggestion: Suggestion) {
        self.own_name = self.own_name_here();
        self.contact_name = TextEdit::new(suggestion.name.clone());
        self.show(Panel::Meet(suggestion));
    }

    fn meet(&mut self, tx: &mut Tx) {
        let (Some(from), Panel::Meet(suggestion)) = (self.open, self.panel.clone()) else {
            return;
        };
        if !self.are_complete(&[Input::Contact], tx) {
            return;
        }
        let [theirs, ours] =
            [Input::Contact, Input::Own].map(|input| self.text(input).text.clone());
        let names = Names {
            theirs: theirs.trim(),
            ours: ours.trim(),
        };
        if let Some(met) = self.attempt(|backend| backend.meet(from, &suggestion, names)) {
            self.contact_name = TextEdit::default();
            self.refresh();
            self.show_chat(met.unwrap_or(from));
        }
    }

    fn ignore(&mut self) {
        let (Some(from), Panel::Meet(suggestion)) = (self.open, self.panel.clone()) else {
            return;
        };
        if let Some(backend) = &mut self.backend {
            backend.ignore(from, &suggestion);
        }
        self.refresh();
        self.show(Panel::Chat);
    }
}

/// Whom to introduce the open contact to.
pub fn choose(area: El, screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    // Someone from the public address must not learn whom we know in private, and the other way round.
    let possible = |other: &&Chat| {
        other.with != chat.with
            && other.with.account == chat.with.account
            && other.standing == Standing::Confirmed
    };
    let mut others = col().key("others").w_full().gap(6.0);
    let mut count = 0;
    for (index, other) in screen
        .chats
        .iter()
        .enumerate()
        .filter(|(_, other)| possible(other))
    {
        let with = other.with;
        let choose = quiet_button("other", tr!("introduce.choose"), theme)
            .key(format!("introduce-{index}"))
            .on_press(move |screen: &mut Screen| screen.introduce_to(with));
        let name = note(other.name.clone(), theme).grow(1.0).min_w(0.0);
        others = others.child(row().w_full().gap(8.0).center_y().child(name).child(choose));
        count += 1;
    }
    let explanation = if count == 0 {
        tr!("introduce.nobody", name = chat.name)
    } else {
        tr!("introduce.text", name = chat.name)
    };
    area.child(heading(tr!("introduce.title", name = chat.name), theme))
        .child(note(explanation, theme))
        .child(others)
        .child(row().child(done(tr!("button.cancel"), theme)))
}

/// What each of the two is told.
pub fn names(area: El, screen: &Screen, theme: &Theme) -> El {
    let (first, second) = pair(screen);
    let send = button("send-introduction", tr!("introduce.send")).on_press(Screen::introduce);
    let explanation = tr!("introduce.order", first = first, second = second);
    area.child(heading(
        tr!("introduce.pair", first = first, second = second),
        theme,
    ))
    .child(note(explanation, theme))
    .child(field(screen, Input::First, theme))
    .child(field(screen, Input::Second, theme))
    .child(
        row()
            .gap(8.0)
            .child(send)
            .child(done(tr!("button.cancel"), theme)),
    )
}

/// What we call the two people.
fn pair(screen: &Screen) -> (&str, &str) {
    let name = |with: Option<ChatId>| with.and_then(|with| screen.name_of(with));
    let second = match screen.panel {
        Panel::IntroduceTo(second) => Some(second),
        _ => None,
    };
    (
        name(screen.open).unwrap_or_default(),
        name(second).unwrap_or_default(),
    )
}

/// The label of the field for what one person is told about the other.
pub fn label(screen: &Screen, is_first: bool) -> String {
    let (first, second) = pair(screen);
    if is_first {
        tr!("introduce.label", told = second, about = first)
    } else {
        tr!("introduce.label", told = first, about = second)
    }
}

/// People whom the open contact wants us to meet.
pub fn suggestions(area: El, chat: &Chat, theme: &Theme) -> El {
    let mut area = area;
    for (index, suggestion) in chat.suggestions.iter().enumerate() {
        let opened = suggestion.clone();
        let open = quiet_button("suggestion", tr!("meet.open"), theme)
            .key(format!("suggestion-{index}"))
            .on_press(move |screen: &mut Screen| screen.open_meet(opened.clone()));
        let sentence = tr!("meet.suggested", friend = chat.name, name = suggestion.name);
        let sentence = note(sentence, theme).grow(1.0).min_w(0.0);
        area = area.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(sentence)
                .child(open),
        );
    }
    area
}

/// The question whether to meet someone.
pub fn meet(
    area: El,
    screen: &Screen,
    (chat, suggestion): (&Chat, &Suggestion),
    theme: &Theme,
) -> El {
    let (friend, name) = (&chat.name, &suggestion.name);
    let what_happens = if suggestion.is_agreed() {
        tr!("meet.second", friend = friend, name = name)
    } else {
        tr!("meet.first", friend = friend, name = name)
    };
    let area = area
        .child(heading(tr!("meet.title", name = name), theme))
        .child(note(what_happens, theme))
        .child(note(tr!("meet.careful", friend = friend), theme))
        .child(field(screen, Input::Contact, theme));
    // They get no message from us before they agree, so there is nothing that could carry our name.
    let area = if suggestion.is_agreed() {
        area.child(field(screen, Input::Own, theme))
    } else {
        area
    };
    let agree = button("meet", tr!("meet.agree")).on_press(Screen::meet);
    let ignore = quiet_button("ignore", tr!("meet.ignore"), theme).on_press(Screen::ignore);
    let later = done(tr!("meet.later"), theme);
    area.child(row().gap(8.0).child(agree).child(ignore).child(later))
}

/// The same as [`origin`] in a few words, for the conversation.
pub fn brief(screen: &Screen, chat: &Chat) -> Option<String> {
    let friend = chat.introduced_by.filter(|_| chat.checked.is_none())?;
    Some(match screen.name_of(friend) {
        Some(friend) => tr!("origin.short", friend = friend),
        None => tr!("origin.short.deleted").to_owned(),
    })
}

/// Who introduced the open contact, until we have compared codes with them.
pub fn origin(area: El, screen: &Screen, chat: &Chat, theme: &Theme) -> El {
    let Some(friend) = chat.introduced_by.filter(|_| chat.checked.is_none()) else {
        return area;
    };
    let origin = match screen.name_of(friend) {
        Some(friend) => tr!("origin.known", friend = friend, name = chat.name),
        None => tr!("origin.deleted", name = chat.name),
    };
    area.child(note(origin, theme).key("origin"))
}
