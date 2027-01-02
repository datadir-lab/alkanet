// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Ana's account changed so often after she opened her public address that its card no longer fits on a relay.
//! She is told so, and her device does not sign the card again and again. See ADR-0038.

use crate::board::*;
use crate::parts::grow;
use crate::people::*;
use crate::plain::real_sizes;
use crate::plain::signatures::account_signatures;
use alkanet_identity_core::RENEW_AFTER;
use alkanet_messaging_core::{Place, Records};
use alkanet_routes_core::Mode::Fast;

const HOUR: u64 = 3_600_000;

/// Where the account and its recovery key are saved.
const ACCOUNT: [u8; 2] = [8, 9];

fn place(key: u8) -> Place {
    Place {
        chat: None,
        key: vec![key],
    }
}

/// Ana opened a public address, then her account changed 20 times and got 5 devices. Returns her account as it
/// was before, too.
fn grown() -> (Board, Someone, Records) {
    real_sizes();
    let (mut board, mut ana, _) = opened();
    let saved = ana.client.everything().expect("it can be saved");
    let small = ACCOUNT.map(|key| (place(key), saved[&place(key)].clone()));
    grow(&mut ana, 20, 5);
    board.pass(&mut [&mut ana]);
    (board, ana, small.into())
}

fn is_too_large(someone: &Someone) -> bool {
    let open = someone.client.public_address().expect("it is open");
    assert!(!open.refused);
    open.too_large
}

#[test]
fn an_open_address_whose_card_no_longer_fits_is_told() {
    let (_, ana, _) = grown();
    let open = ana.client.public_address().expect("it is open");
    assert!(open.too_large);
    assert!(!open.shown);
}

#[test]
fn a_card_that_does_not_fit_does_not_wake_the_device_at_once() {
    let (_, ana, _) = grown();
    let next = ana.client.next_due(&[Fast]);
    assert!(next.is_none_or(|at| at > ana.now), "due again at {next:?}");
}

#[test]
fn a_card_that_does_not_fit_is_signed_once_for_each_state_of_the_account() {
    let (mut board, mut ana, _) = grown();
    let before = account_signatures();
    for step in [0, 0, 1, HOUR, 24 * HOUR, 5 * 24 * HOUR] {
        ana.now += step;
        board.is_asked_by(&mut ana);
    }
    assert_eq!(account_signatures(), before, "no card signed again");
    assert!(is_too_large(&ana));
}

#[test]
fn a_changed_account_is_tried_again() {
    let (mut board, mut ana, _) = grown();
    let before = account_signatures();
    ana.now += RENEW_AFTER + HOUR;
    ana.act(|client, mut moment| client.renew(&mut moment));
    board.is_asked_by(&mut ana);
    assert_eq!(
        account_signatures() - before,
        2,
        "the new list, and one card"
    );
    board.pass(&mut [&mut ana]);
    assert_eq!(account_signatures() - before, 2);
    assert!(is_too_large(&ana));
}

#[test]
fn an_account_that_fits_again_is_shown() {
    let (mut board, mut ana, small) = grown();
    ana.restart(|records| records.extend(small));
    board.pass(&mut [&mut ana]);
    let open = ana.client.public_address().expect("it is open");
    assert!(open.shown);
    assert!(!open.too_large);
}

#[test]
fn an_address_whose_card_does_not_fit_can_be_given_up() {
    let (mut board, mut ana, _) = grown();
    let public = ana.client.public_address().expect("it is open").public;
    assert!(
        board.cards.contains_key(&public.address),
        "the card that fitted"
    );
    ana.client.close_address();
    board.pass(&mut [&mut ana]);
    assert_eq!(ana.client.public_address(), None);
    assert_eq!(ana.client.taking_down(), 0);
    assert!(!board.cards.contains_key(&public.address));
}
