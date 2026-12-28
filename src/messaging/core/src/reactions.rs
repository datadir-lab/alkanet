// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What counts as a reaction. See ADR-0043.

use alkanet_envelope_core::MAX_REACTION;

/// Whether this is one sign, and not a text that pretends to be a reaction.
pub fn is_sign(reaction: &str) -> bool {
    let is_text = |letter: char| {
        letter.is_alphanumeric()
            || letter.is_whitespace()
            || letter.is_control()
            || matches!(letter, '\u{200B}' | '\u{200E}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}')
    };
    reaction.len() <= MAX_REACTION && !reaction.chars().any(is_text)
}
