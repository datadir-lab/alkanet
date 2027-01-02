// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

use super::{Chains, Heard, Numbering, WINDOW};
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Chain, FIRST, Reader, Writer};

fn hash(number: u64) -> [u8; 32] {
    let mut hash = [0; 32];
    hash[..8].copy_from_slice(&number.to_be_bytes());
    hash[31] = 1;
    hash
}

fn chain(number: u64) -> Chain {
    let previous = if number == 1 { FIRST } else { hash(number - 1) };
    Chain { number, previous }
}

#[test]
fn numbers_start_at_1_and_name_the_last_hash() {
    let mut ours = Numbering::default();
    assert_eq!(ours.next(), chain(1));
    ours.last = Some(hash(1));
    assert_eq!(ours.next(), chain(2));
}

#[test]
fn gaps_and_late_events_fit() {
    let mut heard = Heard::default();
    for number in [1, 2, 5, 4, 3, 9] {
        assert!(heard.fits(Some(chain(number)), hash(number)), "{number}");
    }
    assert!(heard.fits(Some(chain(9)), hash(9)), "the same event again");
}

#[test]
fn two_hashes_for_one_number_do_not_fit() {
    let mut heard = Heard::default();
    assert!(heard.fits(Some(chain(1)), hash(1)));
    assert!(!heard.fits(Some(chain(1)), hash(77)));
}

#[test]
fn another_event_before_does_not_fit() {
    let mut heard = Heard::default();
    assert!(heard.fits(Some(chain(3)), hash(3)));
    let forked = Chain {
        number: 4,
        previous: hash(70),
    };
    assert!(!heard.fits(Some(forked), hash(4)));
    let first = Chain {
        number: 1,
        previous: hash(70),
    };
    assert!(!heard.fits(Some(first), hash(1)));
}

/// An event that arrives late is checked against the one after it too.
#[test]
fn a_late_event_is_checked_against_the_next_one() {
    let mut heard = Heard::default();
    assert!(heard.fits(Some(chain(5)), hash(5)));
    assert!(!heard.fits(Some(chain(4)), hash(44)));
    assert!(heard.fits(Some(chain(4)), hash(4)));
}

#[test]
fn an_older_version_after_a_numbered_event_does_not_fit() {
    let mut heard = Heard::default();
    assert!(heard.fits(None, hash(1)));
    assert!(heard.fits(Some(chain(1)), hash(1)));
    assert!(!heard.fits(None, hash(2)));
    assert!(!heard.fits(
        Some(Chain {
            number: 0,
            previous: FIRST
        }),
        hash(0)
    ));
}

#[test]
fn only_the_last_256_numbers_are_kept() {
    let mut heard = Heard::default();
    let last = WINDOW + 10;
    for number in 1..=last {
        assert!(heard.fits(Some(chain(number)), hash(number)));
    }
    assert_eq!(heard.kept.len(), 256);
    assert!(heard.fits(Some(chain(3)), hash(99)), "too old to check");
    assert!(!heard.fits(Some(chain(last - 100)), hash(99)));
}

#[test]
fn chains_survive_saving() {
    let mut chains = Chains::default();
    chains.ours.number = 3;
    chains.ours.last = Some(hash(3));
    let device = Identity([4; 33]);
    assert!(
        chains
            .heard
            .entry(device)
            .or_default()
            .fits(Some(chain(1)), hash(1))
    );
    chains.opened(device, [5; 16]);
    chains.forked.insert(device);
    chains.blocked = true;
    chains.own_forked.insert(Identity([6; 33]));
    let bytes = chains.write(Writer::new()).finish();
    let mut reader = Reader::new(&bytes);
    assert_eq!(Chains::read(&mut reader), Ok(chains));
    assert!(reader.is_empty());
}

#[test]
fn only_the_last_256_envelopes_are_kept() {
    let mut chains = Chains::default();
    let device = Identity([4; 33]);
    let envelope = |number: u64| {
        let mut short = [0; 16];
        short[..8].copy_from_slice(&number.to_be_bytes());
        short
    };
    for number in 0..=WINDOW {
        chains.opened(device, envelope(number));
    }
    assert_eq!(chains.opened[&device].len(), 256);
    assert!(!chains.was_opened(device, &envelope(0)));
    assert!(chains.was_opened(device, &envelope(WINDOW)));
    assert!(!chains.was_opened(Identity([5; 33]), &envelope(WINDOW)));
}
