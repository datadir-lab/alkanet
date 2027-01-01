// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Ana gives up or replaces her public address while the relay is still putting up its card. See ADR-0038.

use crate::board::*;
use crate::people::*;
use alkanet_messaging_core::{Client, Trouble};

#[test]
fn an_address_given_up_while_its_card_goes_up_is_taken_down() {
    let mut board = Board::default();
    let mut ana = Someone::new(ANA);
    let public = ana.act(Client::open_address).unwrap();
    let card = board.hold_card(&mut ana);
    ana.client.close_address();
    board.reply(&mut ana, &card);
    assert!(board.cards.contains_key(&public.address), "it went up late");
    board.pass(&mut [&mut ana]);
    assert!(!board.cards.contains_key(&public.address));
    assert_eq!(board.shown, [public.address], "never put up again");

    let mut ben = Someone::new(BEN);
    ask_for(&mut ben, &public, "Ben").unwrap();
    board.pass(&mut [&mut ana, &mut ben]);
    assert_eq!(ben.client.searches()[0].trouble, Some(Trouble::Missing));
    ana.restart(|_| ());
    board.pass(&mut [&mut ana]);
    assert!(board.cards.is_empty());
}

#[test]
fn an_address_replaced_while_its_card_goes_up_is_taken_down() {
    let mut board = Board::default();
    let mut ana = Someone::new(ANA);
    let old = ana.act(Client::open_address).unwrap();
    let card = board.hold_card(&mut ana);
    let new = ana.act(Client::open_address).unwrap();
    board.reply(&mut ana, &card);
    board.pass(&mut [&mut ana]);
    assert!(!board.cards.contains_key(&old.address));
    assert!(board.cards.contains_key(&new.address));
    assert_eq!(board.shown, [old.address, new.address]);
    let open = ana.client.public_address().unwrap();
    assert!(open.shown && open.public == new);
}

/// The relay puts up the card, but its answer is lost, so the app gives up waiting for it.
#[test]
fn an_address_given_up_while_its_card_got_no_answer_is_taken_down() {
    let mut board = Board::default();
    let mut ana = Someone::new(ANA);
    let public = ana.act(Client::open_address).unwrap();
    let card = board.hold_card(&mut ana);
    board.lose_answer(&card);
    ana.client.close_address();
    board.pass(&mut [&mut ana]);
    assert!(!board.cards.contains_key(&public.address));
    assert_eq!(board.shown, [public.address]);
}
