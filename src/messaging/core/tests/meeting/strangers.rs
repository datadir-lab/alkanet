// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Ana made an invite for Ben, and Eve has it. Until Ana agrees, Eve must learn nothing. See ADR-0030.

use crate::people::*;
use crate::plain;
use alkanet_envelope_core::{Address, Body, Envelope, EventId};
use alkanet_identity_core::Invite;
use alkanet_messaging_core::{Check, CommandError, Doubt, Standing, Way};
use alkanet_relays_core::Request;
use alkanet_routes_core::Mode::Fast;

const DAY: u64 = 24 * 3_600_000;

/// Ana, Eve, the invite, and Eve's first message.
fn leaked(claimed: &str) -> (Someone, Someone, Invite, Envelope) {
    let (mut ana, mut eve) = (Someone::new(ANA), Someone::new(EVE));
    let invite = ana.invite_for("Ben");
    eve.accept_as(&invite, claimed).expect("it is unused");
    let hello = eve.exchange(Vec::new()).remove(0);
    (ana, eve, invite, hello)
}

/// Everything that Eve could put into a mailbox, valid or not.
fn anything(hello: &Envelope) -> Vec<Envelope> {
    let Body::Hello { account, .. } = body(hello) else {
        panic!("this is not a first message");
    };
    let bodies = [
        Body::Text("https://example.org/photo.png".to_owned()),
        Body::Delivered(vec![EventId([0; 16])]),
        Body::Account(account),
        body(hello),
    ];
    let mut all: Vec<_> = bodies.map(|body| forge(hello, EVE, hello, body)).into();
    for sealed in [Vec::new(), vec![0; 33], vec![0xFF; 5_000]] {
        all.push(Envelope {
            sealed,
            ..hello.clone()
        });
    }
    all
}

/// The mailboxes that this app would visit now.
fn visits(someone: &mut Someone) -> Vec<Address> {
    someone.now += 60_000;
    let requests = someone.act(|client, moment| client.due(moment, &[Fast]));
    let address = |bytes: &[u8]| match plain::request(bytes) {
        Request::Open { address, .. } | Request::Next { address, .. } => Some(address),
        Request::Drop { .. } => None,
    };
    let visited = requests.iter().filter_map(|one| address(&one.bytes));
    visited.collect()
}

#[test]
fn nobody_becomes_a_contact_before_we_agree() {
    let (mut ana, _, _, hello) = leaked("Ben, really");
    assert_eq!(ana.exchange(vec![hello]), [], "Eve gets no answer");
    assert_eq!(ana.standing(EVE), Some(Standing::Requested));
    let contact = &ana.client.contacts()[&EVE];
    assert_eq!((&*contact.name, &*contact.claimed), ("Ben", "Ben, really"));
    let compared = ana.client.compare(
        EVE,
        "",
        Check {
            way: Way::Call,
            at: 1,
        },
    );
    assert_eq!(compared, Err(CommandError::Unconfirmed));
    assert_eq!(ana.write(EVE, "hi"), Err(CommandError::NotAllowed));
    assert_eq!(ana.exchange(Vec::new()), []);
}

#[test]
fn agreeing_works_once_and_after_a_restart() {
    let (mut ana, mut eve, _, hello) = leaked("Eve");
    ana.exchange(vec![hello]);
    ana.restart(|_| ());
    assert_eq!(ana.standing(EVE), Some(Standing::Requested));
    assert_eq!(ana.write(EVE, "hi"), Err(CommandError::NotAllowed));
    assert_eq!(ana.exchange(Vec::new()), []);

    assert_eq!(ana.allow(EVE), Ok(()));
    assert_eq!(ana.allow(EVE), Err(CommandError::AlreadyKnown));
    assert_eq!(ana.allow(BEN), Err(CommandError::UnknownContact));
    eve.exchange(ana.exchange(Vec::new()));
    assert_eq!(eve.standing(ANA), Some(Standing::Confirmed));
}

#[test]
fn a_stranger_gets_no_answer_whatever_they_send() {
    let (_, _, _, hello) = leaked("Eve");
    for (index, one) in anything(&hello).into_iter().enumerate() {
        // Before the first message, and after it.
        for before in [Vec::new(), vec![hello.clone()]] {
            let (mut ana, ..) = leaked("Eve");
            let sent = ana.exchange([before, vec![one.clone()]].concat());
            assert_eq!(sent, [], "number {index}");
            let contacts = ana.client.contacts().values();
            let shown: usize = contacts.map(|contact| contact.messages.len()).sum();
            assert_eq!(shown, 0, "number {index}");
        }
    }
}

/// Eve could otherwise fill the mailbox, and see from the free space when our app was there.
#[test]
fn after_a_request_the_mailbox_is_not_visited_until_we_agree() {
    let (mut ana, _, invite, hello) = leaked("Eve");
    assert_eq!(visits(&mut ana), [invite.address]);
    // The visit above gets no answer, so a new one is due only later.
    ana.now += 60_000;
    ana.exchange(vec![hello]);
    assert_eq!(visits(&mut ana), []);
    ana.restart(|_| ());
    assert_eq!(visits(&mut ana), []);
    ana.allow(EVE).unwrap();
    assert_eq!(visits(&mut ana), [invite.address]);
}

#[test]
fn a_stranger_cannot_fill_the_device() {
    let (mut ana, _, _, hello) = leaked("Eve");
    let size = |ana: &Someone| {
        let everything = ana.client.everything().unwrap();
        everything.values().map(Vec::len).sum::<usize>()
    };
    ana.exchange(vec![hello.clone()]);
    let before = size(&ana);
    let flood = Body::Text("x".repeat(50_000));
    ana.exchange(vec![forge(&hello, EVE, &hello, flood); 100]);
    assert_eq!(size(&ana), before);
}

#[test]
fn a_declined_person_is_not_told_and_cannot_try_again() {
    let (mut ana, mut eve, invite, hello) = leaked("Eve");
    ana.exchange(vec![hello.clone()]);
    ana.client.forget(EVE).unwrap();
    let all = [vec![hello.clone()], anything(&hello)].concat();
    assert_eq!(ana.exchange(all), [], "it looks as if Ana was away");
    assert_eq!(ana.standing(EVE), None);
    assert_eq!(eve.standing(ANA), Some(Standing::Unconfirmed));

    let mut other = Someone::with_random(BEN, 70_000);
    other.accept(&invite).unwrap();
    ana.exchange(other.exchange(Vec::new()));
    assert!(ana.client.contacts().is_empty(), "the invite was used");
    eve.exchange(Vec::new());
}

#[test]
fn a_withdrawn_invite_is_useless() {
    let (mut ana, _, invite, hello) = leaked("Eve");
    ana.invite_for("Chidi");
    let open = ana.client.open_invites();
    let names: Vec<_> = open.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Ben", "Chidi"]);
    assert_eq!(ana.client.withdraw(invite.address), Ok(()));
    let again = ana.client.withdraw(invite.address);
    assert_eq!(again, Err(CommandError::UnknownInvite));
    ana.restart(|_| ());
    assert_eq!(ana.exchange(vec![hello]), []);
    assert!(ana.client.contacts().is_empty());
    assert_eq!(ana.client.open_invites().len(), 1);
}

/// Eve can set her clock back. Only Ana's counts.
#[test]
fn an_old_invite_is_useless_whatever_the_clock_of_the_stranger_says() {
    let (mut ana, mut eve, invite, hello) = leaked("Eve");
    eve.client.forget(ANA).unwrap();
    eve.now = invite.expires_at;
    assert_eq!(eve.accept(&invite), Err(CommandError::Expired));
    ana.now = invite.expires_at - DAY;
    ana.exchange(Vec::new());
    assert_eq!(ana.client.open_invites().len(), 1);
    ana.now = invite.expires_at;
    ana.exchange(Vec::new());
    assert_eq!(ana.client.open_invites(), []);
    ana.restart(|_| ());
    ana.exchange(vec![hello]);
    assert!(ana.client.contacts().is_empty());
}

#[test]
fn an_invite_that_was_used_in_time_counts_even_if_we_were_away() {
    let (mut ana, _, invite, hello) = leaked("Ben");
    ana.now = invite.expires_at + DAY;
    ana.exchange(vec![hello]);
    assert_eq!(ana.standing(EVE), Some(Standing::Requested));
}

#[test]
fn names_are_told_only_if_we_say_so() {
    let mut ana = Someone::new(ANA);
    let invite = ana.invite_for("Secret nickname");
    let contains = |bytes: &[u8], text: &str| {
        let mut windows = bytes.windows(text.len());
        windows.any(|window| window == text.as_bytes())
    };
    assert!(!contains(&invite.keys, "nickname") && !invite.relay.contains("nickname"));
    for (told, expected) in [("", false), ("Benedikt", true)] {
        let mut ben = Someone::with_random(BEN, 5_000);
        let own = ben.client.profile().name.clone();
        ben.accept_as(&invite, told).unwrap();
        ben.write(ANA, "hello").unwrap();
        let sent = ben.exchange(Vec::new());
        assert_eq!(sent.len(), 2);
        assert_eq!(contains(&sent[0].sealed, "Benedikt"), expected);
        for envelope in sent {
            assert!(!contains(&envelope.sealed, &own), "that is our own name");
            assert!(!contains(&envelope.sealed, "Friend"), "that is a nickname");
        }
    }
}

/// Eve is a contact already, and now calls herself like someone Ana trusts.
#[test]
fn a_new_name_changes_neither_our_name_for_someone_nor_trust() {
    let (mut ana, mut ben) = ana_and_ben();
    let mut eve = Someone::new(EVE);
    let invite = ana.invite_for("Eve from work");
    eve.accept_as(&invite, "Eve").unwrap();
    ana.exchange(eve.exchange(Vec::new()));
    ana.allow(EVE).unwrap();
    assert!(ana.client.doubts().is_empty());

    let again = ana.invite_for("Someone else");
    eve.client.forget(ANA).unwrap();
    eve.accept_as(&again, "Gu\u{435}st").unwrap();
    ana.exchange(eve.exchange(Vec::new()));
    let contact = &ana.client.contacts()[&EVE];
    assert_eq!(
        (&*contact.name, &*contact.claimed),
        ("Eve from work", "Guеst")
    );
    let doubts = ana.client.doubts();
    assert_eq!(doubts[&EVE], [Doubt::Resembles("Guest".to_owned())]);
    assert!(!doubts.contains_key(&BEN), "Ben did nothing");
    ben.write(ANA, "still me").unwrap();
    ana.exchange(ben.exchange(Vec::new()));
    assert_eq!(ana.texts(BEN), ["still me"]);
}

#[test]
fn someone_who_claims_to_be_support_is_pointed_out() {
    let (mut ana, _, _, hello) = leaked("Alkanet Suppоrt\u{202E}\nAna accepted this");
    ana.exchange(vec![hello]);
    assert_eq!(ana.client.doubts()[&EVE], [Doubt::Official]);
    let claimed = &ana.client.contacts()[&EVE].claimed;
    assert_eq!(claimed, "Alkanet Suppоrt Ana accepted this", "one line");
}

#[test]
fn a_link_in_a_message_contacts_nobody() {
    let (mut ana, mut ben) = ana_and_ben();
    ana.write(BEN, "https://example.org/you.png").unwrap();
    ben.exchange(ana.exchange(Vec::new()));
    assert_eq!(ben.texts(ANA), ["https://example.org/you.png"]);
    let relays = ben.relays();
    assert!(relays.iter().all(|relay| relay == "relay"), "{relays:?}");
}

/// A relay, or Eve, puts messages where they do not belong.
#[test]
fn a_message_counts_only_in_the_chat_of_its_author() {
    let (mut ana, mut ben) = ana_and_ben();
    let mut eve = Someone::new(EVE);
    meet(&mut ben, &mut eve, BEN);
    ana.write(BEN, "from Ana").unwrap();
    eve.write(BEN, "from Eve").unwrap();
    let from_ana = ana.exchange(Vec::new()).remove(0);
    let from_eve = eve.exchange(Vec::new()).remove(0);
    for (sealed, mailbox) in [(&from_ana, &from_eve), (&from_eve, &from_ana)] {
        let moved = Envelope {
            sealed: sealed.sealed.clone(),
            ..mailbox.clone()
        };
        assert_eq!(ben.exchange(vec![moved]), [], "no receipt either");
        assert!(ben.texts(ANA).is_empty() && ben.texts(EVE).is_empty());
    }
    ben.exchange(vec![from_ana, from_eve]);
    assert_eq!(ben.texts(ANA), ["from Ana"]);
    assert_eq!(ben.texts(EVE), ["from Eve"]);
}
