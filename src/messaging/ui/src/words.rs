// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! All texts that people see. They are in `locales`, one file for each language. See ADR-0034.

pub use rune_i18n::{Key, PluralKey};

use rune_i18n::{I18n, system_languages};

include!(concat!(env!("OUT_DIR"), "/i18n.rs"));

/// The texts in the chosen language.
pub static WORDS: I18n = I18n::new(&CATALOG);

/// Uses the language of the system, if we have it.
pub fn use_system_language() {
    let wanted = system_languages();
    let best = WORDS.negotiate(wanted.iter().map(AsRef::as_ref));
    WORDS.set_locale(best);
}

/// The text with this key, and with its gaps filled: `tr!("delete.text", name = chat.name)`.
#[macro_export]
macro_rules! tr {
    ($key:literal) => {
        $crate::words::WORDS.text(const { $crate::words::Key::named($crate::words::KEYS, $key) })
    };
    ($key:literal, $($gap:ident = $value:expr),+) => {
        $crate::words::WORDS.format(
            const { $crate::words::Key::named($crate::words::KEYS, $key) },
            &[$((stringify!($gap), &$value)),+],
        )
    };
}

/// The text for a number of things: `tr_count!("check.days", days)`. The number is the gap `count`.
#[macro_export]
macro_rules! tr_count {
    ($key:literal, $count:expr $(, $gap:ident = $value:expr)*) => {
        $crate::words::WORDS.plural_format(
            const { $crate::words::PluralKey::named($crate::words::PLURALS, $key) },
            $count,
            &[$((stringify!($gap), &$value)),*],
        )
    };
}
