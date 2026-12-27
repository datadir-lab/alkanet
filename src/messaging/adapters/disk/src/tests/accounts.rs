// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

use crate::accounts::{share, split};
use alkanet_crypto_core::Identity;
use alkanet_messaging_core::{Changes, NotSaved, Place, Records, Store};
use std::sync::{Arc, Mutex};

const BEN: Identity = Identity([5; 33]);

#[derive(Clone, Default)]
struct Memory(Arc<Mutex<Records>>);

impl Store for Memory {
    fn save(&mut self, changes: &Changes) -> Result<(), NotSaved> {
        changes.apply(&mut self.0.lock().expect("no test failed"));
        Ok(())
    }
}

fn place(chat: Option<Identity>) -> Place {
    let key = vec![1];
    Place { chat, key }
}

fn save(store: &mut impl Store, value: &[u8]) {
    let mut changes = Changes::default();
    for chat in [None, Some(BEN)] {
        changes.records.insert(place(chat), Some(value.to_vec()));
    }
    store.save(&changes).expect("memory works");
}

/// Both know Ben, who may use one identity for both.
#[test]
fn two_accounts_with_the_same_places_do_not_mix() {
    let memory = Memory::default();
    let (mut private, mut public) = share(memory.clone());
    save(&mut private, b"private");
    save(&mut public, b"public");
    let saved = memory.0.lock().expect("no test failed").clone();
    assert_eq!(saved.len(), 4);
    let (of_private, of_public) = split(saved);
    for (records, value) in [(of_private, b"private".as_slice()), (of_public, b"public")] {
        assert_eq!(records.len(), 2);
        assert_eq!(records[&place(None)], value);
        assert_eq!(records[&place(Some(BEN))], value);
    }
}

#[test]
fn a_contact_deleted_in_one_account_stays_in_the_other() {
    let memory = Memory::default();
    let (mut private, mut public) = share(memory.clone());
    save(&mut private, b"private");
    save(&mut public, b"public");
    let forgotten = Changes {
        forgotten: vec![BEN],
        ..Changes::default()
    };
    public.save(&forgotten).expect("memory works");
    let saved = memory.0.lock().expect("no test failed").clone();
    let (of_private, of_public) = split(saved);
    assert_eq!((of_private.len(), of_public.len()), (2, 1));
}
