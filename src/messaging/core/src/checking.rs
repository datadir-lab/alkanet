// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Finding out whether a contact is who we think, by comparing codes. See ADR-0031.

use crate::client::{Client, CommandError};
use crate::records::Part;
use crate::who::Standing;
use alkanet_crypto_core::{CryptoError, Identity, Sessions};
use alkanet_envelope_core::{FormatError, Reader, Writer};
use alloc::string::String;

/// People read codes in groups of this many digits.
const GROUP: usize = 5;

/// What a code to scan starts with. The number is the version: a scanner refuses any other. See
/// `docs/protocol/scan-code.md`.
pub const SCAN_MARKER: &str = "ALKANET-CHECK-1:";

/// The text of the picture that the other person scans: the marker and the digits, nothing else.
#[must_use]
pub fn scan_text(code: &str) -> String {
    let mut text = String::from(SCAN_MARKER);
    text.extend(code.chars().filter(char::is_ascii_digit));
    text
}

/// How two people talked while they compared codes. A chat is no way to do it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    /// A voice or a face can be imitated, so this counts less.
    Call,
    Together,
}

/// A comparison that succeeded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Check {
    pub way: Way,
    /// Milliseconds since 1970.
    pub at: u64,
}

/// What comparing a code showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compared {
    /// The contact is who we think.
    Same,
    /// Someone may be in between, or a digit is wrong.
    Different,
    /// It has too few or too many digits.
    Incomplete,
    /// This is our own code.
    Own,
    /// It was written in a chat, where someone in between could have written it.
    FromChat,
    /// A scanner read something that is not a code of ours, such as a web link, or a code of another version.
    NotACode,
}

impl<S: Sessions> Client<S> {
    /// The code of our account. The other person enters it on their device.
    ///
    /// # Errors
    /// If the code cannot be made.
    pub fn code(&self) -> Result<String, CryptoError> {
        self.sessions.safety_code(self.own.id())
    }

    /// Compares what the other person says is their code with what we know about them. The right code is never
    /// shown, so nobody can confirm it without asking.
    ///
    /// # Errors
    /// If there is no such contact, or we do not know yet that this device belongs to their account.
    pub fn compare(
        &mut self,
        with: Identity,
        entered: &str,
        check: Check,
    ) -> Result<Compared, CommandError> {
        let contact = self.contacts.get(&with);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        let theirs = match (contact.standing(with), contact.account()) {
            (Standing::Confirmed, Some(theirs)) => theirs,
            (Standing::Blocked, _) => return Err(CommandError::Blocked),
            _ => return Err(CommandError::Unconfirmed),
        };
        let expected = self.sessions.safety_code(theirs)?;
        let judged = judge(entered, &self.code()?, &expected);
        if matches!(judged, Compared::Own | Compared::Incomplete) {
            return Ok(judged);
        }
        if self.is_written_somewhere(&digits(entered)) {
            return Ok(Compared::FromChat);
        }
        if judged != Compared::Same {
            return Ok(judged);
        }
        if let Some(contact) = self.contacts.get_mut(&with) {
            let better = contact.check.filter(|earlier| earlier.way > check.way);
            contact.check = better.or(Some(check));
            self.unsaved.mark(Part::Contact(with));
        }
        Ok(Compared::Same)
    }

    /// Compares what a scanner read from the other person's screen. Scanning counts as a check in person.
    ///
    /// # Errors
    /// The same as [`Client::compare`].
    pub fn compare_scanned(
        &mut self,
        with: Identity,
        scanned: &str,
        at: u64,
    ) -> Result<Compared, CommandError> {
        let code = scanned.strip_prefix(SCAN_MARKER);
        let Some(code) =
            code.filter(|code| !code.is_empty() && code.bytes().all(|b| b.is_ascii_digit()))
        else {
            return Ok(Compared::NotACode);
        };
        let check = Check {
            way: Way::Together,
            at,
        };
        self.compare(with, code, check)
    }

    /// Whether all groups of a code are in one chat, in any order and in any number of messages.
    fn is_written_somewhere(&self, code: &str) -> bool {
        self.contacts.values().any(|contact| {
            let texts = contact.messages.iter().map(|message| digits(&message.text));
            let written: String = texts.collect();
            let mut groups = code.as_bytes().chunks(GROUP);
            groups.all(|group| {
                written
                    .as_bytes()
                    .windows(group.len())
                    .any(|part| part == group)
            })
        })
    }
}

/// The rules of a comparison that need nothing but the codes: our own code, too few or too many digits, the same
/// code or another one. Spaces and groups do not count. A practice uses them too, so that it works like a check.
#[must_use]
pub fn judge(entered: &str, own: &str, expected: &str) -> Compared {
    let (entered, own, expected) = (digits(entered), digits(own), digits(expected));
    if entered == own {
        Compared::Own
    } else if entered.len() != expected.len() {
        Compared::Incomplete
    } else if entered == expected {
        Compared::Same
    } else {
        Compared::Different
    }
}

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

impl Check {
    pub(crate) fn write(check: Option<Self>, writer: Writer) -> Writer {
        match check {
            None => writer.byte(0),
            Some(Self { way, at }) => writer.byte(if way == Way::Call { 1 } else { 2 }).number(at),
        }
    }

    pub(crate) fn read(value: &mut Reader<'_>) -> Result<Option<Self>, FormatError> {
        let way = match value.byte()? {
            0 => return Ok(None),
            1 => Way::Call,
            2 => Way::Together,
            _ => return Err(FormatError::Invalid),
        };
        let at = value.number()?;
        Ok(Some(Self { way, at }))
    }
}

#[cfg(test)]
mod tests {
    use super::{Compared, judge};
    use alloc::format;
    use alloc::string::String;

    const OWN: &str = "11111 22222 33333 44444 55555 66666";
    const THEIRS: &str = "98765 43210 98765 43210 98765 43210";

    #[test]
    fn the_same_code_in_any_grouping_is_the_same() {
        assert_eq!(judge(THEIRS, OWN, THEIRS), Compared::Same);
        let squeezed: String = THEIRS.split_whitespace().collect();
        assert_eq!(judge(&squeezed, OWN, THEIRS), Compared::Same);
        assert_eq!(
            judge(" 987-654 321 0987654321098765 4321 0 ", OWN, THEIRS),
            Compared::Same
        );
    }

    #[test]
    fn one_wrong_digit_makes_it_different() {
        let wrong = THEIRS.replacen('9', "8", 1);
        assert_eq!(judge(&wrong, OWN, THEIRS), Compared::Different);
    }

    #[test]
    fn our_own_code_is_recognised_before_anything_else() {
        assert_eq!(judge(OWN, OWN, THEIRS), Compared::Own);
        assert_eq!(
            judge("111112222233333444445555566666", OWN, THEIRS),
            Compared::Own
        );
    }

    #[test]
    fn too_few_or_too_many_digits_are_incomplete() {
        assert_eq!(judge("", OWN, THEIRS), Compared::Incomplete);
        assert_eq!(judge(&THEIRS[..20], OWN, THEIRS), Compared::Incomplete);
        assert_eq!(
            judge(&format!("{THEIRS}1"), OWN, THEIRS),
            Compared::Incomplete
        );
    }
}
