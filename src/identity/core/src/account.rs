// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What we know about someone's account, and which news about it we accept.

use crate::device::Device;
use crate::statement::{DeviceList, MAX_DEVICES, MAX_TERMS, Proof, Term};
use alkanet_crypto_core::{Identity, PublicKey, Verifier};
use alkanet_envelope_core::{FormatError, Known, Reader, Writer};
use alloc::vec::Vec;

/// How long a list counts, in milliseconds. After that, someone may be hiding a newer one from us.
pub const LIST_COUNTS_FOR: u64 = 35 * 24 * 3_600_000;

/// Why news about an account was not accepted. What we know stays the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It says nothing that we do not know.
    Old,
    /// A signature is wrong, or the statements do not fit together.
    Invalid,
    /// Two valid statements contradict each other: a key is in two hands. The account is blocked now.
    Conflict,
}

/// What changed, for warnings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    /// The recovery key was used to name another main device.
    pub main_replaced: bool,
    pub phrase_replaced: bool,
    pub added: Vec<Identity>,
    pub removed: Vec<Identity>,
}

/// Someone's account, as far as we know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    /// The first recovery key. It never changes, and is what people compare.
    id: PublicKey,
    known: Proof,
    /// When the list stops counting, by our own clock.
    counts_until: u64,
    blocked: bool,
}

impl Account {
    /// Meets an account for the first time. `id` must come from a trusted place, such as an invite.
    ///
    /// # Errors
    /// If the proof is not valid for this account.
    pub fn meet(
        id: PublicKey,
        proof: Proof,
        now: u64,
        verifier: &impl Verifier,
    ) -> Result<Self, Refused> {
        let first = proof.terms.first().ok_or(Refused::Invalid)?;
        if first.number != 1 || first.recovery != id || !first.is_signed(&id, &id, verifier) {
            return Err(Refused::Invalid);
        }
        check(&id, &proof, 1, verifier)?;
        Ok(Self {
            id,
            counts_until: end(&proof.list, now),
            known: proof,
            blocked: false,
        })
    }

    #[must_use]
    pub const fn id(&self) -> &PublicKey {
        &self.id
    }

    /// What to show to someone who knows less.
    #[must_use]
    pub const fn proof(&self) -> &Proof {
        &self.known
    }

    /// Which list we know, to name it in every event to this account.
    #[must_use]
    pub const fn known(&self) -> Known {
        self.known.known()
    }

    /// Handles a proof from anyone, however old or false. A partial proof, see [`Proof::since`], must start at a
    /// term that we know or at the one right after them.
    ///
    /// # Errors
    /// If it is not accepted, see [`Refused`]. A partial proof with a gap is [`Refused::Invalid`].
    pub fn learn(
        &mut self,
        proof: Proof,
        now: u64,
        verifier: &impl Verifier,
    ) -> Result<News, Refused> {
        let mut proof = self.complete(proof)?;
        let result = self.judge(&proof, verifier);
        if result == Err(Refused::Conflict) {
            self.blocked = true;
        }
        result?;
        let news = self.compare(&proof);
        // The terms that we knew were not checked again. Ours have good signatures, which others need.
        let new = proof.terms.split_off(self.known.terms.len());
        self.known.terms.extend(new);
        self.counts_until = end(&proof.list, now);
        self.known.list = proof.list;
        Ok(news)
    }

    /// Whether the account is blocked until a person has asked in another way.
    #[must_use]
    pub const fn is_blocked(&self) -> bool {
        self.blocked
    }

    /// The person has asked, and what we know is right.
    pub const fn unblock(&mut self) {
        self.blocked = false;
    }

    /// The key with which a device signs, or `None` if the account is blocked or does not list it.
    #[must_use]
    pub fn key_of(&self, device: Identity) -> Option<&PublicKey> {
        let mut devices = self.known.list.devices.iter();
        let found = devices.find(|known| known.identity == device && !self.blocked);
        found.map(|device| &device.key)
    }

    #[must_use]
    pub fn save(&self) -> Vec<u8> {
        let writer = Writer::new().byte(u8::from(self.blocked));
        let writer = writer.number(self.counts_until);
        writer.sized(&self.known.encode()).finish()
    }

    /// Reads what [`Account::save`] wrote. Signatures are not checked again, because a vault kept it.
    ///
    /// # Errors
    /// If it is damaged.
    pub fn restore(saved: &[u8]) -> Result<Self, FormatError> {
        let mut reader = Reader::new(saved);
        let blocked = match reader.byte()? {
            0 => false,
            1 => true,
            _ => return Err(FormatError::Invalid),
        };
        let counts_until = reader.number()?;
        let known = Proof::decode(reader.sized()?)?;
        reader.end()?;
        Ok(Self {
            id: known.account().ok_or(FormatError::Invalid)?.clone(),
            known,
            counts_until,
            blocked,
        })
    }

    /// Whether the list is older than [`LIST_COUNTS_FOR`], so that only the main device is written to.
    #[must_use]
    pub const fn is_stale(&self, now: u64) -> bool {
        now >= self.counts_until
    }

    /// The devices to write to, and to accept messages from.
    #[must_use]
    pub fn devices(&self, now: u64) -> Vec<Identity> {
        if self.blocked {
            return Vec::new();
        }
        let main = self.known.terms.last().map(|term| &term.main);
        let counts = |device: &&Device| now < self.counts_until || Some(&device.key) == main;
        let devices = self.known.list.devices.iter().filter(counts);
        devices.map(|device| device.identity).collect()
    }

    /// Puts the terms that we know in front of a partial proof, so that it is checked as a whole one, from the
    /// account id. The terms that it repeats are still compared with ours.
    fn complete(&self, mut proof: Proof) -> Result<Proof, Refused> {
        let known = self.known.terms.len();
        let start = proof.terms.first().map_or(known + 1, |term| {
            usize::try_from(term.number).unwrap_or(usize::MAX)
        });
        if start == 0 || start > known + 1 {
            return Err(Refused::Invalid);
        }
        let before = self.known.terms.get(..start - 1).ok_or(Refused::Invalid)?;
        let mut terms = before.to_vec();
        terms.append(&mut proof.terms);
        proof.terms = terms;
        Ok(proof)
    }

    /// Decides whether a proof is valid and newer than what we know.
    fn judge(&self, proof: &Proof, verifier: &impl Verifier) -> Result<(), Refused> {
        self.check_known_terms(&proof.terms, verifier)?;
        let (terms, known) = (proof.terms.len(), self.known.terms.len());
        if terms < known {
            return Err(Refused::Old);
        }
        check(&self.id, proof, known, verifier)?;
        let (new, old) = (&proof.list, &self.known.list);
        if terms == known && new.issue.number == old.issue.number && !new.agrees(old) {
            return Err(Refused::Conflict);
        }
        if terms == known && new.issue.number <= old.issue.number {
            return Err(Refused::Old);
        }
        Ok(())
    }

    /// Compares the terms that both sides know.
    fn check_known_terms(&self, terms: &[Term], verifier: &impl Verifier) -> Result<(), Refused> {
        let mut signer = &self.id;
        for (known, new) in self.known.terms.iter().zip(terms) {
            if !known.agrees(new) {
                let valid = new.number == known.number && new.is_signed(&self.id, signer, verifier);
                return Err(if valid {
                    Refused::Conflict
                } else {
                    Refused::Invalid
                });
            }
            signer = &known.recovery;
        }
        Ok(())
    }

    fn compare(&self, new: &Proof) -> News {
        let (now, before) = (new.terms.last(), self.known.terms.last());
        let missing = |from: &DeviceList, other: &DeviceList| {
            let devices = from.devices.iter().map(|device| device.identity);
            devices.filter(|identity| !other.has(*identity)).collect()
        };
        News {
            main_replaced: now.map(|term| &term.main) != before.map(|term| &term.main),
            phrase_replaced: now.map(|term| &term.recovery) != before.map(|term| &term.recovery),
            added: missing(&new.list, &self.known.list),
            removed: missing(&self.known.list, &new.list),
        }
    }
}

/// Our own clock limits the date in a list, so that a false one cannot make it count longer.
fn end(list: &DeviceList, now: u64) -> u64 {
    list.issue.at.min(now).saturating_add(LIST_COUNTS_FOR)
}

/// Checks a proof whose first `trusted` terms are known to be valid. There has to be at least one.
fn check(
    id: &PublicKey,
    proof: &Proof,
    trusted: usize,
    verifier: &impl Verifier,
) -> Result<(), Refused> {
    let continues = |pair: &[Term]| {
        let [before, term] = pair else {
            return false;
        };
        before.number.checked_add(1) == Some(term.number)
            && term.is_signed(id, &before.recovery, verifier)
    };
    let new = proof.terms.get(trusted - 1..).ok_or(Refused::Invalid)?;
    let last = proof.terms.last().ok_or(Refused::Invalid)?;
    let valid = proof.terms.len() <= MAX_TERMS
        && new.windows(2).all(continues)
        && proof.list.issue.term == last.number
        && proof.list.is_signed(id, &last.main, verifier)
        && names_devices(id, &proof.list, &last.main, verifier);
    valid.then_some(()).ok_or(Refused::Invalid)
}

/// Whether the list has the main device, no device twice, and nobody who did not agree.
fn names_devices(
    id: &PublicKey,
    list: &DeviceList,
    main: &PublicKey,
    verifier: &impl Verifier,
) -> bool {
    let devices = &list.devices;
    let once = |device: &Device| {
        let same = |other: &&Device| other.identity == device.identity || other.key == device.key;
        devices.iter().filter(same).count() == 1
    };
    let good = |device: &Device| once(device) && device.agreed(id, verifier);
    devices.len() <= MAX_DEVICES
        && devices.iter().any(|device| device.key == *main)
        && devices.iter().all(good)
}
