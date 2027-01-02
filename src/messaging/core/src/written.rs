// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The recovery phrase of our account until the person wrote it down, and the move of an account from before
//! phrases to one. See section 2 of `docs/specs/2026-12-26-several-devices.md`.

use crate::client::Client;
use crate::records::{self, Part};
use crate::restoring::Damaged;
use crate::who::{NOBODY, Who};
use alkanet_crypto_core::{Identity, Moment, PHRASE_SECRET, Random, Secret, Sessions};
use alkanet_envelope_core::{Reader, Writer};
use alkanet_identity_core::{ASKED, NotWritten, Phrase, SavedAccount};
use alloc::vec::Vec;

/// In the recovery record after the empty old key: the 16 bytes of a phrase follow. An old record has the random
/// key instead and nothing after it; a record of a phrase that is written down has neither.
const PHRASE: u8 = 2;

impl<S: Sessions> Client<S> {
    /// Whether the recovery phrase is not written down yet. Until then it stays sealed on this device.
    #[must_use]
    pub fn phrase_pending(&self) -> bool {
        self.own.pending().is_some()
    }

    /// The phrase, while it is not written down. Show its words only after the person typed the passphrase again.
    #[must_use]
    pub fn phrase(&self) -> Option<&Phrase> {
        self.own.pending()
    }

    /// The positions, from 1, of the three words to type, see [`alkanet_identity_core::Own::ask`].
    pub fn ask_phrase(&mut self, random: &mut dyn Random) -> Option<[usize; ASKED]> {
        self.own.ask(random)
    }

    /// Checks three typed words. When they are right, the phrase and the recovery key are deleted, also from
    /// what is saved next.
    ///
    /// # Errors
    /// See [`NotWritten`]. Nothing changes but the positions asked next.
    pub fn answer_phrase(
        &mut self,
        typed: [&str; ASKED],
        random: &mut dyn Random,
    ) -> Result<(), NotWritten> {
        self.own.answer(typed, random)?;
        self.unsaved.mark(Part::Recovery);
        Ok(())
    }

    /// Moves an account from before phrases to a new phrase, in a new term, and shows it to every contact who
    /// knows our account. The account and its part with the phrase are saved together, so a failed save leaves
    /// the old term and the old key on disk.
    pub(crate) fn move_to_phrase(&mut self, moment: &mut Moment<'_>) {
        let phrase = Phrase::create(&mut *moment.random, &self.sessions);
        if !self.own.migrate(phrase, moment.again()) {
            return;
        }
        self.unsaved.mark(Part::Account);
        self.unsaved.mark(Part::Recovery);
        let known = self.contacts.iter().filter(|(_, contact)| {
            matches!(contact.who, Who::Known(_)) && contact.request.is_none()
        });
        let contacts: Vec<Identity> = known.map(|(with, _)| *with).collect();
        for contact in contacts {
            // A contact who misses it is shown it again when they name the old list.
            let _ = self.show_account(contact, &NOBODY, &[], moment);
        }
    }
}

pub(crate) fn write(saved: &SavedAccount<Secret, Vec<u8>>) -> Writer {
    let writer = records::write().sized(saved.recovery.expose());
    if saved.phrase.expose().is_empty() {
        writer
    } else {
        writer.byte(PHRASE).fixed(saved.phrase.expose())
    }
}

/// Reads what [`write`] wrote, or the record of a version before phrases: the old key and nothing else.
pub(crate) fn read(mut value: Reader<'_>) -> Result<(&[u8], &[u8]), Damaged> {
    let recovery = value.sized()?;
    if value.is_empty() {
        return Ok((recovery, &[]));
    }
    if value.byte()? != PHRASE || !recovery.is_empty() {
        return Err(Damaged);
    }
    let phrase = value.take(PHRASE_SECRET)?;
    value.end()?;
    Ok((recovery, phrase))
}
