// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Two accounts in one place: the one for private chats, and the one for a public address. See ADR-0038.
//!
//! They share a passphrase, and nothing on the disk shows whether there is a second one. Each sees only its own
//! records.

use alkanet_crypto_core::Identity;
use alkanet_messaging_core::{Changes, NotSaved, Place, Records, Store};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Marks the chats of the public account. The first byte of a key names its kind, and is always smaller.
const MARK: u8 = 0x80;

/// The drawer for what belongs to the public account itself.
const OWN: Identity = Identity([0xFF; 33]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Which {
    Private,
    Public,
}

/// The part of a store that one account can use.
pub struct Account<S> {
    store: Arc<Mutex<S>>,
    which: Which,
}

/// Shares a store between the private and the public account, in this order.
pub fn share<S: Store>(store: S) -> (Account<S>, Account<S>) {
    let store = Arc::new(Mutex::new(store));
    let account = |which| Account {
        store: Arc::clone(&store),
        which,
    };
    (account(Which::Private), account(Which::Public))
}

/// The records of the private and the public account, in this order.
#[must_use]
pub fn split(records: Records) -> (Records, Records) {
    let (mut private, mut public) = (Records::new(), Records::new());
    for (place, value) in records {
        let records = if is_public(&place) {
            &mut public
        } else {
            &mut private
        };
        records.insert(swapped(place), value);
    }
    (private, public)
}

fn is_public(place: &Place) -> bool {
    place.chat.is_some_and(|chat| chat.0[0] & MARK != 0)
}

/// From how the public account names a place to how the store does, and back. Places of the private account stay.
fn swapped(place: Place) -> Place {
    if !is_public(&place) {
        return place;
    }
    let chat = place.chat.filter(|chat| *chat != OWN).map(marked);
    Place { chat, ..place }
}

const fn marked(mut chat: Identity) -> Identity {
    chat.0[0] ^= MARK;
    chat
}

// Not derived, because that would need a store that can be copied.
impl<S> Clone for Account<S> {
    fn clone(&self) -> Self {
        Self {
            store: Arc::clone(&self.store),
            which: self.which,
        }
    }
}

impl<S> Account<S> {
    /// Uses the whole store alone, for example to change the passphrase. Saves of both accounts wait meanwhile.
    pub fn with<R>(&self, work: impl FnOnce(&mut S) -> R) -> R {
        work(&mut self.store.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl<S: Store> Account<S> {
    fn name(&self, chat: Option<Identity>) -> Option<Identity> {
        match self.which {
            Which::Private => chat,
            Which::Public => Some(chat.map_or(OWN, marked)),
        }
    }

    fn change(&self, changes: &Changes) -> Result<(), NotSaved> {
        self.open().save(changes)
    }

    /// Another thread that failed left the store as it was after its last change.
    fn open(&self) -> MutexGuard<'_, S> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<S: Store> Store for Account<S> {
    fn save(&mut self, changes: &Changes) -> Result<(), NotSaved> {
        let place = |place: &Place| Place {
            chat: self.name(place.chat),
            key: place.key.clone(),
        };
        let records = changes.records.iter();
        self.change(&Changes {
            forgotten: changes
                .forgotten
                .iter()
                .filter_map(|chat| self.name(Some(*chat)))
                .collect(),
            records: records
                .map(|(at, value)| (place(at), value.clone()))
                .collect(),
        })
    }

    /// Only in its own places, named as in [`Store::save`]: one account cannot read the other's.
    fn read(&mut self, place: &Place) -> Result<Option<Vec<u8>>, NotSaved> {
        let place = Place {
            chat: self.name(place.chat),
            key: place.key.clone(),
        };
        self.open().read(&place)
    }
}
