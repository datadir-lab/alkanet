// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What our own devices tell each other about a chat: its settings, what we read, and that we deleted it (spec
//! about several devices, section 5). Contacts learn nothing of it.

use crate::client::Client;
use crate::contact::Contact;
use crate::labels::Labels;
use crate::receipts::Receipts;
use crate::records::Part;
use crate::versions::{KINDS, Kind, Order, Version};
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{Between, EventId, MAX_READ, Setting};
use alkanet_routes_core::Mode;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

const DAY: u64 = 24 * 3_600_000;
/// At most one read event per chat in this time, so that not every glance sends envelopes.
pub const READ_PAUSE: u64 = 30_000;
/// How many messages that were read on another device, and did not arrive here yet, a chat keeps.
pub const MAX_EARLY: usize = 1_000;
/// How long they are kept.
pub const EARLY_FOR: u64 = 30 * DAY;
/// How long we remember that we deleted a chat.
pub const MARKER_FOR: u64 = 90 * DAY;

/// What a chat shares with our own other devices.
#[derive(Debug, Default)]
pub struct Shared {
    /// The version of each setting, in the order of [`KINDS`].
    pub(crate) versions: [Version; 4],
    /// Settings changed here that our other devices were not told yet, one bit per kind.
    pub(crate) unshared: u8,
    /// Messages after the read position that we read, here or on another device.
    pub(crate) read_ids: BTreeSet<EventId>,
    /// Read on another device before they arrived here, and when we heard it.
    pub(crate) early: BTreeMap<EventId, u64>,
    /// Read here, for our other devices.
    pub(crate) reading: Vec<EventId>,
    /// When we last told them what we read. Not saved: after a start, we tell them at once.
    pub(crate) told_at: Option<u64>,
}

/// A chat that we deleted, and when. `None` until our other devices are told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marker {
    pub chat: Identity,
    pub at: Option<u64>,
}

fn setting_of(contact: &Contact, kind: Kind) -> Setting {
    match kind {
        Kind::Mode => Setting::Private(contact.mode == Mode::Private),
        Kind::Name => Setting::Name(contact.name.clone()),
        Kind::Labels => Setting::Labels(contact.labels.number()),
        Kind::Receipts => Setting::Receipts(contact.receipts.allowed),
    }
}

const fn kind_of(setting: &Setting) -> Kind {
    match setting {
        Setting::Private(_) => Kind::Mode,
        Setting::Name(_) => Kind::Name,
        Setting::Labels(_) => Kind::Labels,
        Setting::Receipts(_) => Kind::Receipts,
    }
}

/// Of two values that neither device knew of, whether the incoming one is chosen. Every device chooses the same.
fn incoming_wins(setting: &Setting, ours: &Version, from: Identity) -> bool {
    match setting {
        Setting::Private(private) => *private,
        Setting::Receipts(allowed) => !*allowed,
        Setting::Name(_) | Setting::Labels(_) => ours.by.is_none_or(|by| from > by),
    }
}

impl<S: Sessions> Client<S> {
    /// A setting of a chat changed here. Our other devices are told with the next work.
    pub(crate) fn changed(&mut self, chat: Identity, kind: Kind) {
        let (me, has_own) = (self.me(), !self.own_listed().is_empty());
        let Some(contact) = self.contacts.get_mut(&chat) else {
            return;
        };
        contact.shared.versions[kind as usize].raise(me);
        if has_own {
            contact.shared.unshared |= 1 << kind as u8;
        }
        self.unsaved.mark(Part::Contact(chat));
    }

    /// A setting that one of our own devices changed.
    pub(crate) fn settings_from(
        &mut self,
        from: Identity,
        chat: Identity,
        setting: Setting,
        entries: &[([u8; 33], u64)],
    ) {
        let mut ours = self.own_listed();
        ours.push(self.me());
        let Some(contact) = self.contacts.get_mut(&chat) else {
            return;
        };
        let kind = kind_of(&setting);
        let version = &mut contact.shared.versions[kind as usize];
        let incoming = Version::from_entries(entries, from);
        let take = match version.order(&incoming) {
            Order::Known => return,
            Order::Newer => true,
            Order::Concurrent => incoming_wins(&setting, version, from),
        };
        let by = if take { Some(from) } else { version.by };
        version.merge(&incoming, by);
        version.keep(&ours);
        self.unsaved.mark(Part::Contact(chat));
        if take {
            self.apply(chat, setting);
        }
    }

    fn apply(&mut self, chat: Identity, setting: Setting) {
        if let Setting::Private(private) = setting {
            let mode = if private { Mode::Private } else { Mode::Fast };
            return self.apply_mode(chat, mode);
        }
        let Some(contact) = self.contacts.get_mut(&chat) else {
            return;
        };
        match setting {
            Setting::Name(name) => contact.name = name,
            Setting::Labels(labels) => contact.labels = Labels::from_number(labels),
            Setting::Receipts(allowed) => {
                contact.receipts = Receipts::allowing(allowed);
            }
            Setting::Private(_) => {}
        }
    }

    /// Whether we deleted this chat at or after `at`, so that older news about it must not bring it back.
    pub(crate) fn deleted_since(&self, chat: Identity, at: u64) -> bool {
        let mut markers = self.deleted.iter().filter(|marker| marker.chat == chat);
        markers.any(|marker| marker.at.is_none_or(|deleted| deleted >= at))
    }

    /// One of our own devices deleted this chat at `at`.
    pub(crate) fn forgotten_from(&mut self, chat: Identity, at: u64) {
        match self.deleted.iter_mut().find(|marker| marker.chat == chat) {
            Some(marker) => marker.at = marker.at.map(|known| known.max(at)),
            None => self.deleted.push(Marker { chat, at: Some(at) }),
        }
        self.unsaved.mark(Part::Profile);
        // A chat met again after that stays.
        if self
            .contacts
            .get(&chat)
            .is_some_and(|contact| contact.met <= at)
        {
            self.drop_chat(chat);
        }
    }

    /// Tells our other devices what changed here. Runs with every round of work.
    pub(crate) fn share_chats(&mut self, moment: &mut Moment<'_>) {
        let now = moment.now;
        let before = self.deleted.len();
        let kept = |marker: &Marker| {
            marker
                .at
                .is_none_or(|at| at.saturating_add(MARKER_FOR) > now)
        };
        self.deleted.retain(kept);
        let mut telling = Vec::new();
        for marker in self.deleted.iter_mut().filter(|marker| marker.at.is_none()) {
            marker.at = Some(now);
            telling.push(Between::Forgotten {
                chat: marker.chat.0,
                at: now,
            });
        }
        if before != self.deleted.len() || !telling.is_empty() {
            self.unsaved.mark(Part::Profile);
        }
        for (chat, contact) in &mut self.contacts {
            let (events, changed) = due_events(*chat, contact, now);
            telling.extend(events);
            if changed {
                self.unsaved.mark(Part::Contact(*chat));
            }
        }
        let own = self.own_listed().into_iter();
        let own: Vec<Identity> = own
            .filter(|it| self.destination_of(*it).is_some())
            .collect();
        for between in telling {
            for device in &own {
                // If this fails, that device keeps the old state until the next change.
                let _ = self.send_between(*device, between.clone(), moment);
            }
        }
    }

    /// When [`Client::share_chats`] has something to do.
    pub(crate) fn first_sharing(&self) -> Option<u64> {
        let markers = self.deleted.iter();
        let markers = markers.map(|marker| marker.at.map_or(0, |at| at.saturating_add(MARKER_FOR)));
        let contacts = self.contacts.values().filter_map(|contact| {
            let shared = &contact.shared;
            if shared.unshared != 0 {
                return Some(0);
            }
            let read = !shared.reading.is_empty();
            read.then(|| shared.told_at.map_or(0, |at| at + READ_PAUSE))
        });
        markers.chain(contacts).min()
    }
}

/// What a chat has to tell now, and whether it changed.
fn due_events(chat: Identity, contact: &mut Contact, now: u64) -> (Vec<Between>, bool) {
    let mut events = Vec::new();
    let unshared = core::mem::take(&mut contact.shared.unshared);
    for kind in KINDS
        .iter()
        .filter(|kind| unshared & (1 << **kind as u8) != 0)
    {
        events.push(Between::Settings {
            chat: chat.0,
            setting: setting_of(contact, *kind),
            version: contact.shared.versions[*kind as usize].entries(),
        });
    }
    let shared = &mut contact.shared;
    let may_read = shared.told_at.is_none_or(|at| now >= at + READ_PAUSE);
    if may_read && !shared.reading.is_empty() {
        let reading = core::mem::take(&mut shared.reading);
        for ids in reading.chunks(MAX_READ) {
            events.push(Between::Read {
                chat: chat.0,
                ids: ids.to_vec(),
            });
        }
        shared.told_at = Some(now);
        return (events, true);
    }
    (events, unshared != 0)
}
