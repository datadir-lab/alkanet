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
pub static PLACE: Icon = sign!(
    "place",
    r#"<path d="M12 21c4-5 6-8 6-11a6 6 0 10-12 0c0 3 2 6 6 11zM12 10v.01"/>"#
);
pub static LOCK: Icon = sign!(
    "lock",
    r#"<path d="M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3"/>"#
);
pub static MICROPHONE: Icon = sign!(
    "microphone",
    r#"<path d="M12 15a3 3 0 003-3V6a3 3 0 00-6 0v6a3 3 0 003 3M6 11v1a6 6 0 0012 0v-1M12 18v3"/>"#
);
pub static STOP: Icon = sign!("stop", r#"<path d="M7 7h10v10H7z"/>"#);
pub static PLAY: Icon = sign!("play", r#"<path d="M8 5l11 7-11 7z"/>"#);
pub static PAUSE: Icon = sign!("pause", r#"<path d="M9 6v12M15 6v12"/>"#);
pub static TRASH: Icon = sign!(
    "trash",
    r#"<path d="M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13M10 11v5M14 11v5"/>"#
);
pub static SEARCH: Icon = sign!(
    "search",
    r#"<path d="M20 20l-4.5-4.5M17 10.5a6.5 6.5 0 1 1-13 0 6.5 6.5 0 0 1 13 0z"/>"#
);
pub static STAR: Icon = sign!(
    "star",
    r#"<path d="M12 4l2.5 5.2 5.5.8-4 4 1 5.6-5-2.7-5 2.7 1-5.6-4-4 5.5-.8z"/>"#
);
pub static PIN: Icon = sign!("pin", r#"<path d="M9 4h6M10 4v6l-3 4h10l-3-4V4M12 14v6"/>"#);
pub static MUTED: Icon = sign!(
    "muted",
    r#"<path d="M7 16V11a5 5 0 0 1 8-4M17 11v5M5 16h12M10 19h4M4 4l16 16"/>"#
);
pub static MORE: Icon = sign!("more", r#"<path d="M6 12v.01M12 12v.01M18 12v.01"/>"#);
pub static CLOSE: Icon = sign!("close", r#"<path d="M6 6l12 12M18 6L6 18"/>"#);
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
