// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The one field that all forms use: label, hint, input, and what is wrong with it. See ADR-0035.

use crate::inputs::{Input, Words};
use crate::{Screen, tr};
use rune::tok::{Theme, radius, type_};
use rune::{Color, El, Key, Tx, col, row, secret_input, text, text_input};

/// Draws a field with everything that belongs to it.
pub fn field(screen: &Screen, input: Input, theme: &Theme) -> El {
    let words = input.words(screen);
    let problem = screen.problem_of(input);
    let edit = if input.is_secret() {
        secret_edit(screen, input)
    } else {
        text_input(screen.text(input), type_::BODY.lh(20.0))
            .single_line()
            .on_edit(move |screen: &mut Screen| screen.text_mut(input))
    };
    let edit = edit
        .key(input.key())
        .label(words.label.clone())
        .grow(1.0)
        .min_w(0.0)
        .color(theme.text)
        .placeholder(words.example, theme.text_secondary)
        .append_control_description(&words.hint)
        .append_control_description(problem.as_deref().unwrap_or_default());
    let mut whole = col()
        .w_full()
        .gap(6.0)
        .child(heading(screen, input, &words, theme));
    if !words.hint.is_empty() {
        whole = whole.child(small(words.hint, theme.text_secondary));
    }
    whole = whole.child(frame(screen, input, edit, problem.is_some(), theme));
    match problem {
        Some(problem) => whole.child(mistake(input, problem)),
        None => whole,
    }
}

/// The label, and a question mark if there is more to know.
fn heading(screen: &Screen, input: Input, words: &Words, theme: &Theme) -> El {
    let label = text(words.label.clone())
        .font(type_::LABEL)
        .color(theme.text);
    let line = row().w_full().gap(6.0).center_y().child(label);
    if words.tip.is_empty() {
        return line;
    }
    line.child(help(screen, input, words, theme))
}

/// It opens when the pointer rests on it. Pressing it also works, for fingers and keyboards.
fn help(screen: &Screen, input: Input, words: &Words, theme: &Theme) -> El {
    let sign = row()
        .w(18.0)
        .h(18.0)
        .center()
        .radius(9.0)
        .border(1.0, theme.text_secondary)
        .child(text("?").font(type_::SECTION).color(theme.text_secondary));
    row()
        .key(format!("help-{}", input.key()))
        .role("button")
        .label(tr!("field.help", field = words.label.as_str()))
        .focusable(true)
        .w(24.0)
        .h(24.0)
        .center()
        .help(words.tip)
        .help_delay(0.2)
        // Below, it would cover the field that it explains.
        .help_above()
        .help_open(screen.tip == Some(input))
        .on_press(move |screen: &mut Screen| {
            screen.tip = (screen.tip != Some(input)).then_some(input);
        })
        .on_key(|screen: &mut Screen, event, _| {
            event.key == Key::Escape && screen.tip.take().is_some()
        })
        .on_focus_change(|screen: &mut Screen, focused, _| {
            if !focused {
                screen.tip = None;
            }
        })
        .child(sign)
}

/// Shows dots, cannot be copied, and is erased from memory afterwards.
fn secret_edit(screen: &Screen, input: Input) -> El {
    secret_input(screen.secret(input), type_::BODY.lh(20.0))
        .on_secret_edit(move |screen: &mut Screen| screen.secret_mut(input))
        .on_submit(Screen::start)
}

fn frame(screen: &Screen, input: Input, edit: El, is_wrong: bool, theme: &Theme) -> El {
    let (width, color) = if is_wrong {
        (2.0, wrong())
    } else {
        (1.0, theme.card_border)
    };
    let frame = row()
        .w_full()
        .h(38.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .radius(radius::MD)
        .fill(theme.card)
        .border(width, color)
        .child(edit);
    if input == Input::Passphrase {
        frame.child(reveal(screen, theme))
    } else {
        frame
    }
}

/// Shows or hides both passphrases, so that people can look for a mistake.
fn reveal(screen: &Screen, theme: &Theme) -> El {
    let label = if screen.passphrase.is_revealed() {
        tr!("field.hide")
    } else {
        tr!("field.show")
    };
    row()
        .key("reveal-passphrase")
        .role("button")
        .label(label)
        .focusable(true)
        .h(28.0)
        .px(6.0)
        .center_y()
        .on_press(|screen: &mut Screen| {
            screen.passphrase.toggle_visibility();
            screen.repeated.toggle_visibility();
        })
        .child(text(label).font(type_::LABEL).color(theme.text_secondary))
}

/// Not only red, because not everyone sees that.
fn mistake(input: Input, problem: String) -> El {
    let sign = row()
        .w(18.0)
        .h(18.0)
        .center()
        .radius(9.0)
        .border(1.5, wrong());
    let sign = sign.child(text("!").font(type_::LABEL).color(wrong()));
    row()
        .key(format!("problem-{}", input.key()))
        .w_full()
        .gap(6.0)
        .child(sign)
        .child(small(problem, wrong()).grow(1.0).min_w(0.0))
}

fn small(content: String, color: Color) -> El {
    text(content)
        .font(type_::BODY.lh(18.0))
        .color(color)
        .w_full()
        .wrap()
}

/// Red that can be read on our dark background, with a contrast of about 7 to 1.
pub fn wrong() -> Color {
    Color::srgb(0xFF_8A_80)
}

/// Marks the first field with a problem, so that people can type at once.
pub fn focus(tx: &mut Tx, input: Input) {
    tx.focus(input.key(), true);
    // In the middle, so that the label above and the problem below are visible too.
    tx.scroll_center(input.key());
}
