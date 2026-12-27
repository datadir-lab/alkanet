// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Attacks on a public address. Ada shows a card at `MAILBOX`, and Eve runs the relay.

use crate::people::*;
use alkanet_crypto_core::{IdentitySigner, Signer};
use alkanet_envelope_core::Address;
use alkanet_identity_core::{CARD_COUNTS_FOR, Card, Proof, PublicAddress, Refused, Shown};

const MAILBOX: Address = Address([1; 32]);
const REPLACED: Address = Address([2; 32]);

fn ada() -> Proof {
    Hand::create(PHRASE, PHONE).list(PHONE, 1, NOW, &[PHONE, LAPTOP])
}

fn show(proof: Proof, address: Address, signer: Key) -> Card {
    let keys = b"Ada's keys".to_vec();
    let shown = Shown {
        address,
        at: NOW,
        keys,
    };
    Card::sign(proof, shown, &signer, &mut NotRandom)
}

/// What Ben gets at Ada's address, for keys of a device.
fn seen(card: Card, owner: Key, now: u64) -> Result<Vec<u8>, Refused> {
    let public = PublicAddress {
        relay: String::new(),
        address: MAILBOX,
        account: PHRASE.public(),
    };
    card.check(&public, owner.identity(), now, &Checker)
}

#[test]
fn a_card_of_the_owner_is_good() {
    let card = show(ada(), MAILBOX, PHONE);
    assert_eq!(seen(card, PHONE, NOW), Ok(b"Ada's keys".to_vec()));
}

#[test]
fn a_relay_cannot_exchange_the_card_at_an_address() {
    let eve = Hand::create(EVIL, EVIL).list(EVIL, 1, NOW, &[EVIL]);
    for (card, owner) in [
        // Her own card, or a list of devices that she signed for Ada.
        (show(eve, MAILBOX, EVIL), EVIL),
        (
            show(
                Hand::create(PHRASE, PHONE).list(EVIL, 1, NOW, &[EVIL]),
                MAILBOX,
                EVIL,
            ),
            EVIL,
        ),
        // Ada's proof with keys of Eve, or of another device than the one that signed.
        (show(ada(), MAILBOX, EVIL), PHONE),
        (show(ada(), MAILBOX, PHONE), EVIL),
        (show(ada(), MAILBOX, PHONE), LAPTOP),
        // Ada's card from an address that she replaced.
        (show(ada(), REPLACED, PHONE), PHONE),
    ] {
        assert_eq!(seen(card, owner, NOW), Err(Refused::Invalid));
    }
}

#[test]
fn an_old_card_does_not_count() {
    let card = show(ada(), MAILBOX, PHONE);
    assert!(seen(card.clone(), PHONE, NOW + CARD_COUNTS_FOR - 1).is_ok());
    assert_eq!(seen(card, PHONE, NOW + CARD_COUNTS_FOR), Err(Refused::Old));
}

#[test]
fn a_card_survives_only_unchanged() {
    let good = show(ada(), MAILBOX, PHONE);
    let bytes = good.encode();
    assert_eq!(Card::decode(&bytes), Ok(good));
    for position in (0..bytes.len()).step_by(STEP) {
        let mut changed = bytes.clone();
        changed[position] ^= 1;
        let accepted = Card::decode(&changed).is_ok_and(|card| seen(card, PHONE, NOW).is_ok());
        assert!(!accepted, "byte {position}");
        assert!(Card::decode(&bytes[..position]).is_err());
    }
}
