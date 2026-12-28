// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Signs that people know from other messengers. Each one is drawn next to a label, or has one for screen readers.

use rune::{Color, El, Icon, icon};

macro_rules! sign {
    ($name:literal, $lines:literal) => {
        Icon {
            name: $name,
            view: 24.0,
            body: concat!(
                r#"<g fill="none" stroke="currentColor" stroke-width="2"
                stroke-linecap="round" stroke-linejoin="round">"#,
                $lines,
                "</g>"
            ),
        }
    };
}

pub static PLUS: Icon = sign!("plus", r#"<path d="M12 5v14M5 12h14"/>"#);
pub static BACK: Icon = sign!("back", r#"<path d="M15 5l-7 7 7 7"/>"#);
pub static NEXT: Icon = sign!("next", r#"<path d="M9 5l7 7-7 7"/>"#);
pub static SEND: Icon = sign!("send", r#"<path d="M12 19V5M5 12l7-7 7 7"/>"#);
pub static INVITE: Icon = sign!(
    "invite",
    r#"<path d="M4 20c0-4 3-6 6-6s6 2 6 6M10 11a4 4 0 100-8 4 4 0 000 8M19 8v6M16 11h6"/>"#
);
pub static PASTE: Icon = sign!(
    "paste",
    r#"<path d="M9 4h6v3H9zM9 5H6v16h12V5h-3M9 12h6M9 16h4"/>"#
);
pub static PICTURE: Icon = sign!(
    "picture",
    r#"<path d="M4 5h16v14H4zM4 16l5-5 4 4 2-2 5 5M15.5 9v.01"/>"#
);
pub static WAITING: Icon = sign!(
    "waiting",
    r#"<path d="M12 21a9 9 0 100-18 9 9 0 000 18M12 7v5l3 2"/>"#
);
pub static SENT: Icon = sign!("sent", r#"<path d="M5 13l4 4L19 7"/>"#);
pub static DELIVERED: Icon = sign!("delivered", r#"<path d="M2 13l4 4L16 7M11 16l1 1L22 7"/>"#);
pub static FAILED: Icon = sign!(
    "failed",
    r#"<path d="M12 21a9 9 0 100-18 9 9 0 000 18M12 7v6M12 16.5v.5"/>"#
);

pub fn sign(which: &'static Icon, size: f32, color: Color) -> El {
    icon(which, size).color(color)
}
