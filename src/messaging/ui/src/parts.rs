// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Small pieces that all screens share.

use crate::Screen;
use rune::tok::{Theme, radius, type_};
use rune::{Color, El, SecretInput, TextEdit, row, secret_input, text, text_input};

/// Behind white text, with a contrast of about 6 to 1.
pub fn accent() -> Color {
    Color::srgb(0x1F_5F_BF)
}

pub fn button(key: &'static str, label: &'static str) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(32.0)
        .px(14.0)
        .center()
        .radius(radius::MD)
        .fill(accent())
        .press_scale(0.97)
        .child(text(label).font(type_::LABEL).color(Color::WHITE))
}

pub fn quiet_button(key: &'static str, label: &'static str, theme: &Theme) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(32.0)
        .px(12.0)
        .center_y()
        .radius(radius::MD)
        .fill(theme.control_track)
        .press_scale(0.97)
        .child(text(label).font(type_::LABEL).color(theme.text))
}

/// A field with one line. `edit` says which text it changes.
pub fn field(
    key: &'static str,
    label: &'static str,
    value: &TextEdit,
    theme: &Theme,
    edit: fn(&mut Screen) -> &mut TextEdit,
) -> El {
    let input = text_input(value, type_::BODY.lh(20.0))
        .key(key)
        .label(label)
        .single_line()
        .grow(1.0)
        .color(theme.text)
        .placeholder(label, theme.text_secondary)
        .on_edit(edit);
    frame(input, theme)
}

/// A field that shows dots, cannot be copied, and is erased from memory afterwards.
pub fn secret_field(
    key: &'static str,
    label: &'static str,
    value: &SecretInput,
    theme: &Theme,
    edit: fn(&mut Screen) -> &mut SecretInput,
) -> El {
    let input = secret_input(value, type_::BODY.lh(20.0))
        .key(key)
        .label(label)
        .grow(1.0)
        .color(theme.text)
        .placeholder(label, theme.text_secondary)
        .on_secret_edit(edit)
        .on_submit(|screen: &mut Screen, _| screen.start());
    frame(input, theme)
}

fn frame(input: El, theme: &Theme) -> El {
    row()
        .w_full()
        .h(36.0)
        .px(12.0)
        .center_y()
        .radius(radius::MD)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .child(input)
}

/// Text that wraps, for explanations.
pub fn note(content: impl Into<String>, theme: &Theme) -> El {
    text(content.into())
        .font(type_::BODY.lh(19.0))
        .color(theme.text_secondary)
        .w_full()
        .wrap()
}

/// What went wrong, if anything did.
pub fn problem(screen: &Screen) -> Option<El> {
    let problem = screen.problem.clone().or_else(|| {
        let reason = screen.unsaved.as_ref()?;
        let effect = "Nothing is sent, because it cannot be saved. Please restart the app.";
        Some(format!("{effect} ({reason})"))
    })?;
    Some(warning(problem).key("problem"))
}

/// Something that a person must not overlook.
pub fn warning(content: String) -> El {
    text(content)
        .font(type_::BODY.lh(19.0))
        .color(Color::srgb(0xFF_8A_80))
        .w_full()
        .wrap()
}
