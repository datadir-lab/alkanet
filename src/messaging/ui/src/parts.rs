// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Small pieces that all screens share.

use crate::fields::wrong;
use crate::signs::sign;
use crate::{Chat, Screen, tr};
use rune::tok::{TextStyle, Theme, radius, type_};
use rune::{Color, El, Icon, Pixels, SurfaceFit, col, row, text};

/// For the names of pages.
const HEADING: TextStyle = TextStyle::new(17.0, 600.0);

/// Behind white letters, all with a contrast of at least 4.5 to 1.
const COLORS: [u32; 8] = [
    0x8E_44_AD, 0xB0_3A_5B, 0x1F_7A_5C, 0xA3_4E_12, 0x2C_6F_A8, 0x6A_5A_CD, 0x7A_6A_00, 0x4F_70_30,
];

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

pub fn heading(content: impl Into<String>, theme: &Theme) -> El {
    text(content.into())
        .font(HEADING.lh(24.0))
        .color(theme.text)
        .w_full()
        .wrap()
}

/// A part of a page, with what belongs together.
pub fn section(title: &'static str, theme: &Theme) -> El {
    col()
        .w_full()
        .padding(16.0)
        .gap(10.0)
        .radius(radius::LG)
        .fill(theme.card)
        .child(text(title).font(type_::TITLE).color(theme.text))
}

/// A few words in the middle of a conversation, which nobody wrote.
pub fn pill(content: String, theme: &Theme) -> El {
    let words = text(content)
        .font(type_::LABEL.lh(17.0))
        .color(theme.text_secondary)
        .align(rune::Align::Center)
        .shrink()
        .min_w(0.0)
        .wrap();
    let words = row()
        .px(12.0)
        .py(5.0)
        .max_w(420.0)
        .shrink()
        .min_w(0.0)
        .radius(radius::LG)
        .fill(theme.card)
        .child(words);
    row().w_full().py(4.0).justify_center().child(words)
}

/// A sign alone. The label is for screen readers.
pub fn round_button(
    key: &'static str,
    which: &'static Icon,
    label: &'static str,
    theme: &Theme,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .w(36.0)
        .h(36.0)
        .center()
        .radius(18.0)
        .fill(theme.control_track)
        .press_scale(0.95)
        .child(sign(which, 18.0, theme.text))
}

/// The first letter of a name, until there are pictures.
pub fn avatar(name: &str, color: usize, size: f32) -> El {
    let first = name.chars().find(|letter| letter.is_alphanumeric());
    let first: String = first.into_iter().flat_map(char::to_uppercase).collect();
    let letter = TextStyle::new(size * 0.42, 600.0);
    row()
        .w(size)
        .h(size)
        .center()
        .radius(size / 2.0)
        .fill(Color::srgb(COLORS[color % COLORS.len()]))
        .child(text(first).font(letter).color(Color::WHITE))
}

/// A picture that someone gave us, inside a ring in the colour of their identity, so that a copy of another
/// contact's picture does not look the same (ADR-0056). Their letter if there is no picture.
pub fn face(name: &str, color: usize, size: f32, picture: Option<&Pixels>) -> El {
    let Some(picture) = picture else {
        return avatar(name, color, size);
    };
    let ring = (size * 0.08).max(2.0);
    let inner = size - 2.0 * ring;
    let shown = col()
        .role("image")
        .label(tr!("face.label"))
        .w(inner)
        .h(inner)
        .radius(inner / 2.0)
        .pixels_fit(picture, SurfaceFit::Fill);
    row()
        .w(size)
        .h(size)
        .center()
        .radius(size / 2.0)
        .fill(Color::srgb(COLORS[color % COLORS.len()]))
        .child(shown)
}

impl Chat {
    /// It depends on who this is and not on the name, so two people with one name usually look different.
    pub(crate) fn color(&self) -> usize {
        self.with.with.0.last().copied().unwrap_or_default().into()
    }
}
