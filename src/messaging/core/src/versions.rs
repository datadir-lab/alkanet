// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Which change of a shared chat setting is newer, when our own devices change it (a version vector, as in
//! Shapiro et al., "A comprehensive study of Convergent and Commutative Replicated Data Types", 2011). Every
//! device chooses the same value from the same changes, whatever the order in which they arrive.

use crate::contact::Contact;
use crate::syncing::MAX_EARLY;
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{EventId, FormatError, MAX_VERSION, Reader, Writer};
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::cmp::Ordering;

/// The settings of a chat that our own devices share, in the order in which they are saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Mode = 0,
    Name = 1,
    Labels = 2,
    Receipts = 3,
}

pub const KINDS: [Kind; 4] = [Kind::Mode, Kind::Name, Kind::Labels, Kind::Receipts];

/// How an incoming change relates to the one we have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// It knows every change that we know, and more.
    Newer,
    /// We know every change that it knows: older or the same.
    Known,
    /// Neither knew the other.
    Concurrent,
}

/// The version of one setting: how many changes each own device made, and the device that made the value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Version {
    pub(crate) counts: BTreeMap<Identity, u64>,
    /// `None` if no device changed it yet.
    pub(crate) by: Option<Identity>,
}

impl Version {
    /// Counts one more change by `device`, which made the value now.
    pub(crate) fn raise(&mut self, device: Identity) {
        *self.counts.entry(device).or_default() += 1;
        self.by = Some(device);
    }

    pub(crate) fn order(&self, incoming: &Self) -> Order {
        let counts =
            |version: &Self, device| version.counts.get(device).copied().unwrap_or_default();
        let devices = self.counts.keys().chain(incoming.counts.keys());
        let (mut ahead, mut behind) = (false, false);
        for device in devices {
            match counts(incoming, device).cmp(&counts(self, device)) {
                Ordering::Greater => ahead = true,
                Ordering::Less => behind = true,
                Ordering::Equal => {}
            }
        }
        match (ahead, behind) {
            (true, false) => Order::Newer,
            (true, true) => Order::Concurrent,
            _ => Order::Known,
        }
    }

    /// Knows both: the larger count of each device. `by` is the device whose value was chosen.
    pub(crate) fn merge(&mut self, incoming: &Self, by: Option<Identity>) {
        for (device, count) in &incoming.counts {
            let ours = self.counts.entry(*device).or_default();
            *ours = (*ours).max(*count);
        }
        self.by = by;
    }

    /// Keeps only devices that are still ours, at most [`MAX_VERSION`] of them.
    pub(crate) fn keep(&mut self, ours: &[Identity]) {
        self.counts.retain(|device, _| ours.contains(device));
        while self.counts.len() > MAX_VERSION {
            self.counts.pop_first();
        }
    }

    /// As in the event, sorted by device.
    pub(crate) fn entries(&self) -> Vec<([u8; 33], u64)> {
        let counts = self.counts.iter();
        counts.map(|(device, count)| (device.0, *count)).collect()
    }

    pub(crate) fn from_entries(entries: &[([u8; 33], u64)], by: Identity) -> Self {
        let counts = entries
            .iter()
            .map(|(device, count)| (Identity(*device), *count));
        Self {
            counts: counts.collect(),
            by: Some(by),
        }
    }

    pub(crate) fn write(&self, writer: Writer) -> Writer {
        let writer = match self.by {
            Some(by) => writer.byte(1).fixed(&by.0),
            None => writer.byte(0),
        };
        let writer = writer.byte(u8::try_from(self.counts.len()).unwrap_or(u8::MAX));
        let counts = self.counts.iter();
        counts.fold(writer, |writer, (device, count)| {
            writer.fixed(&device.0).number(*count)
        })
    }

    pub(crate) fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        let by = match value.byte()? {
            0 => None,
            1 => Some(Identity(value.fixed()?)),
            _ => return Err(FormatError::Invalid),
        };
        let count = usize::from(value.byte()?);
        if count > MAX_VERSION {
            return Err(FormatError::TooLarge);
        }
        let mut counts = BTreeMap::new();
        for _ in 0..count {
            counts.insert(Identity(value.fixed()?), value.number()?);
        }
        Ok(Self { counts, by })
    }
}

/// The most message IDs of one chat in a saved list.
const MAX_SAVED_IDS: u64 = 100_000;

fn write_ids<'a>(writer: Writer, ids: impl ExactSizeIterator<Item = &'a EventId>) -> Writer {
    let writer = writer.number(ids.len() as u64);
    ids.fold(writer, |writer, id| writer.fixed(&id.0))
}

fn read_ids(value: &mut Reader<'_>) -> Result<Vec<EventId>, FormatError> {
    let count = value.number()?;
    if count > MAX_SAVED_IDS {
        return Err(FormatError::TooLarge);
    }
    (0..count).map(|_| value.fixed().map(EventId)).collect()
}

impl Contact {
    /// What our own devices share about this chat. It is the end of its record.
    pub(crate) fn write_shared(&self, writer: Writer) -> Writer {
        let shared = &self.shared;
        let writer = writer.number(self.met);
        let versions = shared.versions.iter();
        let writer = versions.fold(writer, |writer, version| version.write(writer));
        let writer = write_ids(writer.byte(shared.unshared), shared.read_ids.iter());
        let writer = write_ids(writer, shared.early.keys());
        let early = shared.early.values();
        let writer = early.fold(writer, |writer, heard| writer.number(*heard));
        self.write_early(write_ids(writer, shared.reading.iter()))
    }

    /// Reads what [`Contact::write_shared`] wrote. Contacts saved before have nothing: empty versions.
    pub(crate) fn read_shared(&mut self, value: &mut Reader<'_>) -> Result<(), FormatError> {
        if value.is_empty() {
            return Ok(());
        }
        self.met = value.number()?;
        for version in &mut self.shared.versions {
            *version = Version::read(value)?;
        }
        self.shared.unshared = value.byte()?;
        self.shared.read_ids = read_ids(value)?.into_iter().collect();
        let early = read_ids(value)?;
        if early.len() > MAX_EARLY {
            return Err(FormatError::TooLarge);
        }
        for id in early {
            self.shared.early.insert(id, value.number()?);
        }
        self.shared.reading = read_ids(value)?;
        self.read_early(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Identity = Identity([1; 33]);
    const B: Identity = Identity([2; 33]);

    fn version(counts: &[(Identity, u64)]) -> Version {
        Version {
            counts: counts.iter().copied().collect(),
            by: None,
        }
    }

    #[test]
    fn a_version_that_knows_more_is_newer_and_one_that_knows_other_changes_is_concurrent() {
        let start = version(&[(A, 1)]);
        assert_eq!(start.order(&version(&[(A, 2)])), Order::Newer);
        assert_eq!(start.order(&version(&[(A, 1), (B, 1)])), Order::Newer);
        assert_eq!(start.order(&version(&[(A, 1)])), Order::Known);
        assert_eq!(start.order(&version(&[])), Order::Known);
        let a_changed = version(&[(A, 2)]);
        assert_eq!(
            a_changed.order(&version(&[(A, 1), (B, 1)])),
            Order::Concurrent
        );
    }

    #[test]
    fn merging_knows_both_and_is_the_same_in_both_orders() {
        let (a, b) = (version(&[(A, 2)]), version(&[(A, 1), (B, 1)]));
        let (mut first, mut second) = (a.clone(), b.clone());
        first.merge(&b, Some(B));
        second.merge(&a, Some(B));
        assert_eq!(first, second);
        assert_eq!(first.counts, version(&[(A, 2), (B, 1)]).counts);
    }

    #[test]
    fn devices_that_are_not_ours_any_more_are_dropped() {
        let mut many = version(&[(A, 1), (B, 1)]);
        many.keep(&[B]);
        assert_eq!(many.counts, version(&[(B, 1)]).counts);
        let mut six: Version = version(
            &(1..=6)
                .map(|it| (Identity([it; 33]), 1))
                .collect::<Vec<_>>(),
        );
        six.keep(&(1..=6).map(|it| Identity([it; 33])).collect::<Vec<_>>());
        assert_eq!(six.counts.len(), MAX_VERSION);
    }

    #[test]
    fn a_saved_version_reads_back() {
        let mut saved = version(&[(A, 3), (B, 1)]);
        saved.by = Some(B);
        let bytes = saved.write(Writer::new()).finish();
        assert_eq!(Version::read(&mut Reader::new(&bytes)), Ok(saved));
    }
}
