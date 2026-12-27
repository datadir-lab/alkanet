// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What is new to us, which nobody else is told.

use crate::people::*;
use alkanet_messaging_core::CommandError;

fn unread(someone: &Someone, with: alkanet_crypto_core::Identity) -> usize {
    someone.client.contacts()[&with].unread()
}

#[test]
fn messages_are_new_until_we_look_at_them() {
    let (mut ana, mut ben) = ana_and_ben();
    for text in ["one", "two"] {
        ben.write(ANA, text).unwrap();
        ana.exchange(ben.exchange(Vec::new()));
    }
    assert_eq!((unread(&ana, BEN), unread(&ben, ANA)), (2, 0));
    ana.restart(|_| ());
    assert_eq!(unread(&ana, BEN), 2);
    ana.client.mark_read(BEN).unwrap();
    ana.restart(|_| ());
    assert_eq!(unread(&ana, BEN), 0);
    ben.write(ANA, "three").unwrap();
    ana.exchange(ben.exchange(Vec::new()));
    assert_eq!(unread(&ana, BEN), 1);
}

/// Receipts say that something arrived. That somebody looked at it is nobody else's business.
#[test]
fn nobody_is_told_that_we_looked() {
    let (mut ana, mut ben) = ana_and_ben();
    ana.client.set_receipts(BEN, false).unwrap();
    ben.write(ANA, "are you there?").unwrap();
    ana.exchange(ben.exchange(Vec::new()));
    ana.client.mark_read(BEN).unwrap();
    for _ in 0..60 {
        ana.now += 60_000;
        assert_eq!(ana.exchange_at_once(Vec::new()), []);
    }
    let unknown = ana.client.mark_read(EVE);
    assert_eq!(unknown, Err(CommandError::UnknownContact));
}
