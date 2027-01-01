// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The Updates page, and the question who gets our updates. See ADR-0066.

use crate::chats::ago;
use crate::fields::field;
use crate::inputs::Input;
use crate::parts::{button, heading, note, quiet_button, section};
use crate::screen::{Panel, Screen};
use crate::updates::{Shown, choose_picture};
use crate::{tr, tr_count};
use alkanet_messaging_core::{MAX_CHOSEN, Standing};
use rune::tok::{Theme, radius, type_};
use rune::{El, Tx, col, row, text};

pub fn page(body: El, screen: &Screen, theme: &Theme) -> El {
    if screen.panel == Panel::Audience {
        audience(body, screen, theme)
    } else {
        view(body, screen, theme)
    }
}

fn view(body: El, screen: &Screen, theme: &Theme) -> El {
    let chosen = screen.sharing.posting.chosen.len();
    let body = body.child(heading(tr!("updates.title"), theme));
    let body = if chosen == 0 {
        let choose = button("choose-audience", tr!("updates.choose"));
        body.child(note(tr!("updates.nobody"), theme).key("updates-nobody"))
            .child(row().child(choose.on_press(|screen: &mut Screen| screen.show(Panel::Audience))))
    } else {
        let change = quiet_button("change-audience", tr!("updates.change"), theme);
        let change = change.on_press(|screen: &mut Screen| screen.show(Panel::Audience));
        let post = button("post", tr!("updates.post")).on_press(Screen::post);
        let picture = quiet_button("post-picture", tr!("updates.picture"), theme);
        let picture = picture.on_press(|_: &mut Screen, tx: &mut Tx| choose_picture(tx));
        body.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    note(
                        tr_count!("updates.chosen", u64::try_from(chosen).unwrap_or(u64::MAX)),
                        theme,
                    )
                    .grow(1.0)
                    .min_w(0.0),
                )
                .child(change),
        )
        .child(field(screen, Input::Update, theme))
        .child(row().gap(8.0).child(post).child(picture))
        .child(chosen_picture(screen, theme))
    };
    let mut list = col().key("updates").w_full().gap(10.0);
    for (index, update) in screen.sharing.posting.updates.iter().enumerate() {
        list = list.child(card(screen, index, update, theme));
    }
    if screen.sharing.posting.updates.is_empty() {
        list = list.child(note(tr!("updates.none"), theme).key("updates-none"));
    }
    body.child(list).child(note(tr!("updates.limits"), theme))
}

fn card(screen: &Screen, index: usize, update: &Shown, theme: &Theme) -> El {
    let author = match update.from {
        Some(_) => update.name.clone(),
        None => tr!("updates.you").to_owned(),
    };
    let when = format!(
        "{} · {}",
        ago(update.age),
        tr!("updates.left", hours = update.left.div_ceil(60))
    );
    let top = row()
        .w_full()
        .gap(8.0)
        .child(
            text(author)
                .font(type_::LABEL)
                .color(theme.text)
                .grow(1.0)
                .min_w(0.0),
        )
        .child(text(when).font(type_::BODY).color(theme.text_secondary));
    let content = if let Some(picture) = &update.picture {
        crate::pictures::of_update(screen, picture, theme)
    } else {
        text(update.text.clone())
            .font(type_::BODY.lh(20.0))
            .color(theme.text)
            .w_full()
    };
    let below = actions(index, update, theme);
    col()
        .key(format!("update-{index}"))
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(radius::MD)
        .fill(theme.card)
        .child(top)
        .child(content)
        .child(below)
}

/// The picture that waits to be posted, if there is one.
fn chosen_picture(screen: &Screen, theme: &Theme) -> El {
    if !screen.sharing.posting.has_picture {
        return row();
    }
    let post = button("post-chosen", tr!("updates.post-picture")).on_press(Screen::post_picture);
    col()
        .key("update-picture")
        .w_full()
        .gap(8.0)
        .child(note(tr!("updates.picture-chosen"), theme))
        .child(row().child(post))
}

/// What can be done with it. Of theirs, only hiding: nothing goes back to them.
fn actions(index: usize, update: &Shown, theme: &Theme) -> El {
    let id = update.id;
    match update.from {
        None => {
            let got = tr!("updates.got", got = update.delivered, of = update.sent_to);
            let back = quiet_button("take-back-update", tr!("updates.take-back"), theme);
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    note(got, theme)
                        .key(format!("update-got-{index}"))
                        .grow(1.0),
                )
                .child(back.key(format!("take-back-{index}")).on_press(
                    move |screen: &mut Screen| {
                        screen.take_back_update(id);
                    },
                ))
        }
        Some(from) => {
            let hide = quiet_button("hide-updates", tr!("updates.hide"), theme);
            let hide = hide.key(format!("hide-{index}"));
            row().child(hide.on_press(move |screen: &mut Screen| screen.hide_updates(from)))
        }
    }
}

/// Only accepted contacts can be chosen. They are not told, and nobody is chosen at first.
fn audience(body: El, screen: &Screen, theme: &Theme) -> El {
    let chosen = &screen.sharing.posting.chosen;
    let count = tr!("audience.count", count = chosen.len(), most = MAX_CHOSEN);
    let mut list = col().key("audience").w_full().gap(4.0);
    let open = screen
        .chats
        .iter()
        .filter(|chat| chat.with.account == crate::Account::Private);
    let open =
        open.filter(|chat| !matches!(chat.standing, Standing::Requested | Standing::Blocked));
    for (index, chat) in open.enumerate() {
        let is_chosen = chosen.contains(&chat.with);
        let label = if is_chosen {
            tr!("audience.chosen")
        } else {
            tr!("audience.choose")
        };
        let with = chat.with;
        let toggle = quiet_button("choose-contact", label, theme).key(format!("choose-{index}"));
        let toggle = toggle.on_press(move |screen: &mut Screen| screen.toggle_chosen(with));
        let toggle = if is_chosen {
            toggle.fill(crate::parts::accent())
        } else {
            toggle
        };
        list = list.child(
            row()
                .w_full()
                .gap(8.0)
                .py(4.0)
                .center_y()
                .child(
                    text(chat.title().to_owned())
                        .color(theme.text)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(toggle),
        );
    }
    body.child(heading(tr!("audience.title"), theme))
        .child(note(tr!("audience.about"), theme))
        .child(
            section(tr!("audience.people"), theme)
                .child(note(count, theme))
                .child(list),
        )
}
