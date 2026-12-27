// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Ana has a public address that everyone knows, also Eve. See ADR-0038.

use crate::board::*;
use crate::people::*;
use alkanet_messaging_core::{Client, CommandError, Standing, Trouble};
use alkanet_relays_core::Request;

const DAY: u64 = 24 * 3_600_000;

#[test]
fn a_stranger_asks_and_cannot_write_before_that() {
    let (mut board, mut ana, public) = opened();
    let mut ben = Someone::new(BEN);
    ask_for(&mut ben, &public, "Ben").unwrap();
    board.pass(&mut [&mut ana, &mut ben]);
    assert_eq!(ana.standing(BEN), Some(Standing::Requested));
    assert_eq!(ana.client.contacts()[&BEN].claimed, "Ben");
    assert_eq!(ana.client.contacts()[&BEN].name, "", "we chose none yet");
    assert_eq!(ben.standing(ANA), Some(Standing::Unconfirmed));
    assert_eq!(ben.write(ANA, "hey"), Err(CommandError::NotAccepted));
}

#[test]
fn whoever_was_accepted_talks_as_after_an_invite() {
    let (mut board, mut ana, public) = opened();
    let mut ben = Someone::new(BEN);
    ask_for(&mut ben, &public, "Ben").unwrap();
    board.pass(&mut [&mut ana, &mut ben]);
    ana.restart(|_| ());
    ben.restart(|_| ());
    assert_eq!(ben.write(ANA, "hey"), Err(CommandError::NotAccepted));
    ana.client.name_contact(BEN, "Ben from the news").unwrap();
    ana.allow(BEN).unwrap();
    board.pass(&mut [&mut ana, &mut ben]);
    assert_eq!(ben.standing(ANA), Some(Standing::Confirmed));
    assert_eq!(ana.standing(BEN), Some(Standing::Confirmed));
    ben.write(ANA, "hello").unwrap();
    ana.write(BEN, "welcome").unwrap();
    board.pass(&mut [&mut ana, &mut ben]);
    assert_eq!(ana.texts(BEN), ["hello"]);
    assert_eq!(ben.texts(ANA), ["welcome"]);
    assert_eq!(ana.client.contacts()[&BEN].name, "Ben from the news");
}

#[test]
fn many_people_use_one_address_and_nobody_shares_a_mailbox() {
    let (mut board, mut ana, public) = opened();
    let (mut ben, mut eve) = (Someone::new(BEN), Someone::new(EVE));
    for one in [&mut ben, &mut eve] {
        ask_for(one, &public, "").unwrap();
        board.pass(&mut [&mut ana, one]);
        ana.allow(one.client.me()).unwrap();
        board.pass(&mut [&mut ana, one]);
    }
    board.dropped.clear();
    ben.write(ANA, "from Ben").unwrap();
    eve.write(ANA, "from Eve").unwrap();
    board.pass(&mut [&mut ana, &mut ben, &mut eve]);
    assert_eq!(ana.texts(BEN), ["from Ben"]);
    assert_eq!(ana.texts(EVE), ["from Eve"]);
    let to_ana: Vec<_> = board.dropped.iter().take(2).collect();
    assert!(to_ana.iter().all(|address| **address != public.address));
    assert_ne!(to_ana[0], to_ana[1]);
}

/// Eve runs the relay, and shows her own card at the address of Ana.
#[test]
fn a_relay_cannot_take_over_a_public_address() {
    let (mut board, _, public) = opened();
    let (mut other, _, of_eve) = opened_by(Someone::new(EVE));
    let card = other.cards.remove(&of_eve.address).unwrap();
    board.cards.insert(public.address, card);
    let mut ben = Someone::new(BEN);
    ask_for(&mut ben, &public, "Ben").unwrap();
    board.pass(&mut [&mut ben]);
    assert!(ben.client.contacts().is_empty());
    assert_eq!(ben.client.searches()[0].trouble, Some(Trouble::False));
    assert_eq!(board.dropped, [], "Eve gets no request, and no name");
}

#[test]
fn a_public_address_cannot_be_flooded() {
    let (mut board, mut ana, public) = opened();
    let mut strangers: Vec<_> = (10..40).map(stranger).collect();
    for one in &mut strangers {
        ask_for(one, &public, "Eve").unwrap();
        board.pass(&mut [one]);
    }
    board.pass(&mut [&mut ana]);
    assert_eq!(ana.client.contacts().len(), 20);
    ana.restart(|_| ());
    board.pass(&mut [&mut ana]);
    assert_eq!(ana.client.contacts().len(), 20);
    // The others were not lost.
    for with in ana.client.contacts().keys().copied().collect::<Vec<_>>() {
        ana.client.forget(with).unwrap();
    }
    board.pass(&mut [&mut ana]);
    assert_eq!(ana.client.contacts().len(), 10);
}

#[test]
fn a_stranger_gets_nothing_from_a_public_address_before_we_agree() {
    let (mut board, mut ana, public) = opened();
    let mut eve = Someone::new(EVE);
    ask_for(&mut eve, &public, "Eve").unwrap();
    board.pass(&mut [&mut eve]);
    board.dropped.clear();
    board.pass(&mut [&mut ana]);
    assert_eq!(board.dropped, []);
    ana.client.forget(EVE).unwrap();
    board.pass(&mut [&mut ana, &mut eve]);
    assert_eq!(board.dropped, [], "declining is not told");
    assert_eq!(eve.standing(ANA), Some(Standing::Unconfirmed));
}

/// Eve pretends to be Ben's device, but does not have his account.
#[test]
fn nobody_gets_into_a_chat_through_the_public_address() {
    let (mut board, mut ana, public) = opened();
    let mut ben = Someone::new(BEN);
    ask_for(&mut ben, &public, "Ben").unwrap();
    board.pass(&mut [&mut ana, &mut ben]);
    ana.allow(BEN).unwrap();
    board.pass(&mut [&mut ana, &mut ben]);
    let account = ana.account_of(BEN);
    let mut eve = Someone::with_random(BEN, 90_000);
    ask_for(&mut eve, &public, "Ben again").unwrap();
    board.pass(&mut [&mut ana, &mut eve]);
    assert_eq!(ana.account_of(BEN), account);
    ana.write(BEN, "for Ben").unwrap();
    board.pass(&mut [&mut ana, &mut ben]);
    assert_eq!(ben.texts(ANA), ["for Ben"]);
}

/// Ben deleted the chat, and has only the public address.
#[test]
fn an_accepted_person_can_come_back() {
    let (mut board, mut ana, public) = opened();
    let mut ben = Someone::new(BEN);
    ask_for(&mut ben, &public, "Ben").unwrap();
    board.pass(&mut [&mut ana, &mut ben]);
    ana.allow(BEN).unwrap();
    board.pass(&mut [&mut ana, &mut ben]);
    ben.client.forget(ANA).unwrap();
    ask_for(&mut ben, &public, "Ben").unwrap();
    board.pass(&mut [&mut ana, &mut ben]);
    ben.write(ANA, "back").unwrap();
    board.pass(&mut [&mut ana, &mut ben]);
    assert_eq!(ana.texts(BEN), ["back"]);
}

#[test]
fn a_replaced_address_leads_nowhere_and_contacts_stay() {
    let (mut board, mut ana, old) = opened();
    let mut ben = Someone::new(BEN);
    ask_for(&mut ben, &old, "Ben").unwrap();
    board.pass(&mut [&mut ana, &mut ben]);
    ana.allow(BEN).unwrap();
    board.pass(&mut [&mut ana, &mut ben]);

    let new = ana.act(Client::open_address);
    let new = new.unwrap();
    assert_ne!(new.address, old.address);
    board.pass(&mut [&mut ana]);
    assert!(!board.cards.contains_key(&old.address));
    ben.write(ANA, "still here").unwrap();
    board.pass(&mut [&mut ana, &mut ben]);
    assert_eq!(ana.texts(BEN), ["still here"]);

    let mut eve = Someone::new(EVE);
    ask_for(&mut eve, &old, "Eve").unwrap();
    board.pass(&mut [&mut ana, &mut eve]);
    assert_eq!(eve.client.searches()[0].trouble, Some(Trouble::Missing));
    assert_eq!(ana.standing(EVE), None);
    eve.client.stop_search(old.address);
    ask_for(&mut eve, &new, "Eve").unwrap();
    board.pass(&mut [&mut ana, &mut eve]);
    assert_eq!(ana.standing(EVE), Some(Standing::Requested));

    ana.client.close_address();
    assert_eq!(ana.client.public_address(), None);
    ana.restart(|_| ());
    board.pass(&mut [&mut ana]);
    assert!(board.cards.is_empty());
}

#[test]
fn keys_at_a_public_address_change_every_week() {
    let (mut board, mut ana, public) = opened();
    let card = board.cards[&public.address].clone();
    ana.now += 6 * DAY;
    board.pass(&mut [&mut ana]);
    assert_eq!(board.cards[&public.address], card);
    let mut ben = Someone::new(BEN);
    ben.now = ana.now;
    ask_for(&mut ben, &public, "Ben").unwrap();
    board.pass(&mut [&mut ben]);

    ana.now += DAY;
    board.pass_without_letters(&mut ana);
    assert_ne!(board.cards[&public.address], card);
    assert_eq!(ana.client.key_sets(), 2, "a request may be on its way");
    ana.restart(|_| ());
    board.pass(&mut [&mut ana]);
    assert_eq!(ana.standing(BEN), Some(Standing::Requested));
    ana.now += 2 * DAY;
    board.pass(&mut [&mut ana]);
    assert_eq!(ana.client.key_sets(), 1);
}

/// Even if the mailbox is never empty, because of a flood.
#[test]
fn old_keys_are_deleted_after_two_weeks_at_the_latest() {
    let (mut board, mut ana, _) = opened();
    for _ in 0..10 {
        ana.now += 7 * DAY;
        board.pass_without_letters(&mut ana);
        assert!(ana.client.key_sets() <= 3);
    }
}

#[test]
fn an_account_with_private_chats_gets_no_public_address() {
    let (mut ana, _) = ana_and_ben();
    let refused = ana.act(Client::open_address);
    assert_eq!(refused, Err(CommandError::NotSeparate));
    let mut invited = Someone::new(EVE);
    invited.invite();
    let refused = invited.act(Client::open_address);
    assert_eq!(refused, Err(CommandError::NotSeparate));
}

/// The relay was started again, and has forgotten everything.
#[test]
fn a_forgetful_relay_gets_the_card_again() {
    let (_, mut ana, public) = opened();
    let mut board = Board::default();
    board.pass(&mut [&mut ana]);
    assert!(board.cards.contains_key(&public.address));
}

#[test]
fn a_relay_without_cards_is_named_as_the_reason() {
    let mut ana = Someone::new(ANA);
    ana.act(Client::open_address).unwrap();
    let mut board = Board::default();
    board.is_old = true;
    board.pass(&mut [&mut ana]);
    let open = ana.client.public_address().unwrap();
    assert!(open.refused && !open.shown);
}

#[test]
fn our_own_address_and_known_people_are_not_searched() {
    let (mut board, mut ana, public) = opened();
    let own = ask_for(&mut ana, &public, "");
    assert_eq!(own, Err(CommandError::AlreadyKnown));
    let mut ben = Someone::new(BEN);
    ask_for(&mut ben, &public, "").unwrap();
    let twice = ask_for(&mut ben, &public, "");
    assert_eq!(twice, Err(CommandError::AlreadyKnown));
    ben.restart(|_| ());
    assert_eq!(ben.client.searches().len(), 1);
    board.pass(&mut [&mut ana, &mut ben]);
    let known = ask_for(&mut ben, &public, "");
    assert_eq!(known, Err(CommandError::AlreadyKnown));
    assert_eq!(ben.client.searches(), []);
}

/// Looking and asking go through one path of Tor, and no other mailbox shares it.
#[test]
fn a_search_has_its_own_path() {
    let (_, _, public) = opened();
    let mut ben = Someone::new(BEN);
    ben.invite();
    ask_for(&mut ben, &public, "").unwrap();
    let routes = [alkanet_routes_core::Mode::Fast];
    let due = ben.act(|client, moment| client.due(moment, &routes));
    assert_eq!(due.len(), 2);
    for request in due {
        let looks = matches!(
            crate::plain::request(&request.bytes),
            Request::Look { address } if address == public.address
        );
        assert_eq!(request.lane == public.address, looks);
    }
}

/// Someone may ask a moment before the address is ready, or keep a wrong one for months.
#[test]
fn a_search_is_repeated_soon_and_then_ever_more_rarely() {
    let (_, _, public) = opened();
    let mut ben = Someone::new(BEN);
    ask_for(&mut ben, &public, "").unwrap();
    let mut empty = Board::default();
    let start = ben.now;
    let mut looks = Vec::new();
    while ben.now < start + DAY {
        ben.now += 1_000;
        if empty.is_asked_by(&mut ben) {
            looks.push(ben.now - start);
        }
    }
    assert!(looks[1] <= 4_000, "{}", looks[1]);
    assert!(looks.len() < 160, "{}", looks.len());
    let last = looks[looks.len() - 1] - looks[looks.len() - 2];
    assert!(last <= 601_000, "{last}");
}
