// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Numbered events, so that a device that runs twice is noticed (ADR-0072). Each device numbers its events to
//! each reader account and names the hash of the one before. Two events with one number, or one that names
//! another event before it, show that two copies of one device write. Gaps are normal: relays drop and delay.

use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Chain, FIRST, FormatError, Reader, Writer};
use alloc::collections::{BTreeMap, BTreeSet, VecDeque};

/// How many numbers of each author device are kept, and how many envelopes of each session.
pub const WINDOW: u64 = 256;
const ENVELOPES: usize = 256;

/// Where our own chain to one reader account stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Numbering {
    /// The number of the last event, or 0 before the first.
    pub(crate) number: u64,
    /// The hash of the last event.
    pub(crate) last: Option<[u8; 32]>,
}

impl Numbering {
    /// The place of the next event. Saved with the sealed event, so that a retry never takes a new number.
    pub(crate) const fn next(&mut self) -> Chain {
        self.number += 1;
        let previous = match self.last {
            Some(last) => last,
            None => FIRST,
        };
        Chain {
            number: self.number,
            previous,
        }
    }
}

/// What one author device sent in its chain to us.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Heard {
    /// The highest number, or 0 while it has sent no numbered event.
    pub(crate) highest: u64,
    /// By number: the hash of the event, and the hash that it named before it.
    pub(crate) kept: BTreeMap<u64, ([u8; 32], [u8; 32])>,
}

impl Heard {
    /// Whether an event fits what this device sent before, and keeps it if so. `None` is an event of version 1
    /// or 2, which a device that numbers its events never writes again.
    pub(crate) fn fits(&mut self, chain: Option<Chain>, hash: [u8; 32]) -> bool {
        let Some(Chain { number, previous }) = chain else {
            return self.highest == 0;
        };
        if number == 0 {
            return false;
        }
        if number.saturating_add(WINDOW) <= self.highest {
            // Too late to check against anything kept.
            return true;
        }
        if let Some((kept, _)) = self.kept.get(&number) {
            return *kept == hash;
        }
        let before = match number {
            1 => Some(FIRST),
            _ => self.kept.get(&(number - 1)).map(|(hash, _)| *hash),
        };
        let after = self.kept.get(&(number + 1)).map(|(_, previous)| *previous);
        if before.is_some_and(|before| before != previous)
            || after.is_some_and(|after| after != hash)
        {
            return false;
        }
        self.kept.insert(number, (hash, previous));
        self.highest = self.highest.max(number);
        let oldest = self.highest.saturating_sub(WINDOW - 1);
        self.kept.retain(|kept, _| *kept >= oldest);
        true
    }
}

/// Everything about chains with one account: a contact's, or our own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Chains {
    /// Our chain to this account.
    pub(crate) ours: Numbering,
    /// The chains of its devices to us.
    pub(crate) heard: BTreeMap<Identity, Heard>,
    /// Short hashes of the last envelopes opened from each device, so that a repeated message key with other
    /// bytes is noticed too.
    pub(crate) opened: BTreeMap<Identity, VecDeque<[u8; 16]>>,
    /// Devices of this account that seem to run twice.
    pub(crate) forked: BTreeSet<Identity>,
    /// For a contact: the chat is blocked until the person asked them in another way.
    pub(crate) blocked: bool,
    /// For a contact: our own devices that seem to run twice, and whose copies wrote to this chat.
    pub(crate) own_forked: BTreeSet<Identity>,
}

impl Chains {
    /// Keeps the short hash of an envelope that was opened.
    pub(crate) fn opened(&mut self, device: Identity, envelope: [u8; 16]) {
        let opened = self.opened.entry(device).or_default();
        if opened.len() >= ENVELOPES {
            opened.pop_front();
        }
        opened.push_back(envelope);
    }

    /// Whether these envelope bytes were opened before. A relay may send the same bytes again.
    pub(crate) fn was_opened(&self, device: Identity, envelope: &[u8; 16]) -> bool {
        self.opened
            .get(&device)
            .is_some_and(|opened| opened.contains(envelope))
    }

    pub(crate) fn write(&self, writer: Writer) -> Writer {
        let writer = writer.number(self.ours.number);
        let writer = match self.ours.last {
            Some(last) => writer.byte(1).fixed(&last),
            None => writer.byte(0),
        };
        let writer = self.heard.iter().fold(
            writer.number(self.heard.len() as u64),
            |writer, (device, heard)| {
                let writer = writer
                    .fixed(&device.0)
                    .number(heard.highest)
                    .number(heard.kept.len() as u64);
                heard
                    .kept
                    .iter()
                    .fold(writer, |writer, (number, (hash, previous))| {
                        writer.number(*number).fixed(hash).fixed(previous)
                    })
            },
        );
        let writer = self.opened.iter().fold(
            writer.number(self.opened.len() as u64),
            |writer, (device, opened)| {
                let writer = writer.fixed(&device.0).number(opened.len() as u64);
                opened
                    .iter()
                    .fold(writer, |writer, hash| writer.fixed(hash))
            },
        );
        let writer = write_devices(writer, &self.forked).byte(self.blocked.into());
        write_devices(writer, &self.own_forked)
    }

    pub(crate) fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        let number = value.number()?;
        let last = match value.byte()? {
            0 => None,
            1 => Some(value.fixed()?),
            _ => return Err(FormatError::Invalid),
        };
        let mut chains = Self {
            ours: Numbering { number, last },
            ..Self::default()
        };
        for _ in 0..count(value, WINDOW * 1_024)? {
            let device = Identity(value.fixed()?);
            let highest = value.number()?;
            let mut kept = BTreeMap::new();
            for _ in 0..count(value, WINDOW)? {
                kept.insert(value.number()?, (value.fixed()?, value.fixed()?));
            }
            chains.heard.insert(device, Heard { highest, kept });
        }
        for _ in 0..count(value, WINDOW * 1_024)? {
            let device = Identity(value.fixed()?);
            let mut opened = VecDeque::new();
            for _ in 0..count(value, WINDOW)? {
                opened.push_back(value.fixed()?);
            }
            chains.opened.insert(device, opened);
        }
        chains.forked = read_devices(value)?;
        chains.blocked = match value.byte()? {
            0 => false,
            1 => true,
            _ => return Err(FormatError::Invalid),
        };
        chains.own_forked = read_devices(value)?;
        Ok(chains)
    }
}

fn write_devices(writer: Writer, devices: &BTreeSet<Identity>) -> Writer {
    let writer = writer.number(devices.len() as u64);
    devices
        .iter()
        .fold(writer, |writer, device| writer.fixed(&device.0))
}

fn read_devices(value: &mut Reader<'_>) -> Result<BTreeSet<Identity>, FormatError> {
    let mut devices = BTreeSet::new();
    for _ in 0..count(value, WINDOW * 1_024)? {
        devices.insert(Identity(value.fixed()?));
    }
    Ok(devices)
}

fn count(value: &mut Reader<'_>, most: u64) -> Result<u64, FormatError> {
    let count = value.number()?;
    if count > most {
        return Err(FormatError::TooLarge);
    }
    Ok(count)
}

#[cfg(test)]
#[path = "chains_tests.rs"]
mod tests;
