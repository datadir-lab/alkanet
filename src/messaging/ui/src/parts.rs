// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Small pieces that all screens share.

use crate::fields::wrong;
use crate::{Screen, tr};
use rune::tok::{Theme, radius, type_};
use rune::{Color, El, row, text};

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
        Some(tr!("chat.unsaved", reason = reason))
    })?;
    Some(warning(problem).key("problem"))
}

/// Something that a person must not overlook.
pub fn warning(content: String) -> El {
    text(content)
        .font(type_::BODY.lh(19.0))
        .color(wrong())
        .w_full()
        .wrap()
}
