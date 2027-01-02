// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The recovery key: made from a phrase, kept sealed until the person wrote the words down and proved it with
//! three of them, then deleted from the device. See section 2 of `docs/specs/2026-12-26-several-devices.md`.

use crate::own::{Own, Role};
use crate::phrase::{PHRASE_WORDS, Phrase};
use crate::statement::{DeviceList, Issue, Named, Term};
use alkanet_crypto_core::{Moment, PhraseKey, Random};
use zeroize::Zeroizing;

/// How many words the check asks for.
pub const ASKED: usize = 3;

/// The recovery key of the main device, if it still holds one.
pub(crate) enum Recovery<K> {
    /// A random key from before there were phrases. No words can show it, so [`Own::migrate`] replaces it.
    Random(K),
    /// Made from a phrase that is not written down yet. `asked`: the positions of the current check, from 1.
    Phrase {
        phrase: Phrase,
        key: K,
        asked: Option<[usize; ASKED]>,
    },
    /// Written down. No device holds the key any more: only the words on paper make it again.
    Written,
}

impl<K> Recovery<K> {
    /// The key that signs the next term, if this device still has it.
    pub(crate) const fn key(&self) -> Option<&K> {
        match self {
            Self::Random(key) | Self::Phrase { key, .. } => Some(key),
            Self::Written => None,
        }
    }
}

/// Why the words were not taken as written down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotWritten {
    /// There is nothing to check: the words are written down already, or this is not the main device.
    Nothing,
    /// At least one word is wrong. Nothing changed; the next try asks for the words at these positions.
    Wrong([usize; ASKED]),
}

impl<K: PhraseKey> Own<K> {
    /// The phrase, while it is not written down. It stays sealed on the device until then.
    pub const fn pending(&self) -> Option<&Phrase> {
        match &self.role {
            Role::Main {
                recovery: Recovery::Phrase { phrase, .. },
                ..
            } => Some(phrase),
            _ => None,
        }
    }

    /// Positions, from 1, of the three different words that the person types to prove they wrote them down.
    /// `None` if there is nothing to check.
    pub fn ask(&mut self, random: &mut dyn Random) -> Option<[usize; ASKED]> {
        let Role::Main {
            recovery: Recovery::Phrase { asked, .. },
            ..
        } = &mut self.role
        else {
            return None;
        };
        Some(*asked.get_or_insert_with(|| positions(random)))
    }

    /// Checks the words typed for the positions of [`Own::ask`]; case and spaces do not matter. When all are right,
    /// the phrase and the recovery key are deleted from memory, and [`Own::save`] no longer has them.
    ///
    /// # Errors
    /// See [`NotWritten`]. A wrong answer changes nothing but the positions, and may be tried again.
    pub fn answer(
        &mut self,
        typed: [&str; ASKED],
        random: &mut dyn Random,
    ) -> Result<(), NotWritten> {
        let Role::Main {
            recovery: Recovery::Phrase { phrase, asked, .. },
            ..
        } = &mut self.role
        else {
            return Err(NotWritten::Nothing);
        };
        let wanted = asked.ok_or(NotWritten::Nothing)?;
        if !matches(phrase, wanted, typed) {
            let next = positions(random);
            *asked = Some(next);
            return Err(NotWritten::Wrong(next));
        }
        if let Role::Main { recovery, .. } = &mut self.role {
            *recovery = Recovery::Written;
        }
        Ok(())
    }

    /// Moves an account from before there were phrases to `phrase`: signs the next term with the old random
    /// key, with the same main key, and the list again for that term. The account and its safety code stay the
    /// same. Returns whether it did; only a main device with a random recovery key does.
    pub fn migrate(&mut self, phrase: Phrase, moment: Moment<'_>) -> bool {
        let Some((term, number)) = self.next_term() else {
            return false;
        };
        let id = self.id().clone();
        let Role::Main {
            recovery: Recovery::Random(old),
            main,
        } = &self.role
        else {
            return false;
        };
        let Moment { now, random } = moment;
        let key: K = phrase.key();
        let named = Named {
            recovery: key.public(),
            main: main.public(),
        };
        let signed = Term::sign(&id, term, named, old, random);
        let issue = Issue {
            term,
            number,
            at: now,
        };
        let devices = self.proof.list.devices.clone();
        self.proof.list = DeviceList::sign(&id, issue, devices, main, random);
        self.proof.terms.push(signed);
        if let Role::Main { recovery, .. } = &mut self.role {
            *recovery = Recovery::Phrase {
                phrase,
                key,
                asked: None,
            };
        }
        true
    }

    /// The numbers of the next term and of its first list.
    fn next_term(&self) -> Option<(u64, u64)> {
        let term = self.proof.terms.last()?.number.checked_add(1)?;
        Some((term, self.proof.list.issue.number.checked_add(1)?))
    }
}

fn matches(phrase: &Phrase, wanted: [usize; ASKED], typed: [&str; ASKED]) -> bool {
    let words = phrase.words();
    let all: alloc::vec::Vec<&str> = words.split(' ').collect();
    let mut right = true;
    for (position, word) in wanted.into_iter().zip(typed) {
        let word = Zeroizing::new(word.trim().to_ascii_lowercase());
        let expected = all.get(position.wrapping_sub(1)).copied();
        right &= expected == Some(word.as_str());
    }
    right
}

/// Three different positions from 1 to 12, each equally likely.
fn positions(random: &mut dyn Random) -> [usize; ASKED] {
    let mut chosen = [0; ASKED];
    let mut found = 0;
    // A broken generator that repeats itself must not hang the app: then the next free positions are taken.
    for _ in 0..256 {
        if found == ASKED {
            return chosen;
        }
        let mut byte = [0];
        random.fill(&mut byte);
        // 252 is the largest multiple of 12 below 256, so every position is as likely.
        let position = usize::from(byte[0] % 12) + 1;
        if byte[0] < 252 && !chosen[..found].contains(&position) {
            chosen[found] = position;
            found += 1;
        }
    }
    for position in 1..=PHRASE_WORDS {
        if found < ASKED && !chosen[..found].contains(&position) {
            chosen[found] = position;
            found += 1;
        }
    }
    debug_assert!(chosen.iter().all(|position| *position <= PHRASE_WORDS));
    chosen
}
