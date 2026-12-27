// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Ben knows Ana, and gives Eve an invite. Eve uses it to get into the chat with Ana.

use crate::people::*;
use crate::plain::{self, Counter, Key, Plain};
use alkanet_crypto_core::{AccountKey, Identity, PublicKey, Signer};
use alkanet_envelope_core::{Body, Envelope, Reader};
use alkanet_identity_core::{Device, DeviceList, Introduction, Invite, Issue, Proof};
use alkanet_messaging_core::{Place, Standing};

/// Someone who broke Ana's identity key, but has an account of their own.
fn with_anas_identity() -> Someone {
    let eve = Someone::with_random(ANA, 9_000);
    let (ana, _) = ana_and_ben();
    assert_ne!(eve.stolen().0.public(), ana.stolen().0.public());
    eve
}

fn first_message(eve: &mut Someone, invite: &Invite) -> Envelope {
    eve.accept(invite).expect("Eve does not know Ben");
    eve.exchange(Vec::new()).remove(0)
}

#[test]
fn an_invite_does_not_exchange_the_account_of_a_contact() {
    let (_, mut ben) = ana_and_ben();
    let number = ben.client.safety_number(ANA);
    let relay = plain::relay("Eve's relay");
    let mut eve = with_anas_identity();
    let invite = ben.invite();
    let mut hello = first_message(&mut eve, &invite);
    if let Body::Hello {
        name,
        reply_to,
        account,
        ..
    } = body(&hello)
    {
        let relay = relay.clone();
        let changed = Body::Hello {
            name,
            relay,
            reply_to,
            account,
        };
        hello = forge(&hello, ANA, &hello, changed);
    }
    ben.exchange(vec![hello]);
    assert_eq!(ben.client.safety_number(ANA), number);
    ben.write(ANA, "for Ana").unwrap();
    assert!(!ben.relays().contains(&"Eve's relay".to_owned()));
}

#[test]
fn an_invite_is_no_way_into_another_chat() {
    let (_, mut ben) = ana_and_ben();
    let mut eve = with_anas_identity();
    let invite = ben.invite();
    let hello = first_message(&mut eve, &invite);
    let text = Body::Text("this is Ana, my new number is".to_owned());
    ben.exchange(vec![forge(&hello, ANA, &hello, text)]);
    assert_eq!(ben.texts(ANA), Vec::<&str>::new());
}

/// Ana's account with a second device, which introduces itself for `invite`.
fn second_device(ana: &Someone, invite: &Invite) -> Introduction {
    let (main, proof) = ana.stolen();
    let account = proof.account().expect("there is a term").clone();
    let random = &mut Counter(7_000);
    let own = Key::create(random);
    let mut devices = proof.list.devices.clone();
    devices.push(Device::join(&account, &Plain(EVE), &own, random));
    let issue = Issue {
        number: 2,
        ..proof.list.issue
    };
    let list = DeviceList::sign(&account, issue, devices, &main, random);
    let proof = Proof { list, ..proof };
    Introduction::sign(proof, &invite.account, &invite.keys, &own, random)
}

/// It would look like two people, and what one of them is told could surprise the other.
#[test]
fn a_second_device_does_not_become_a_second_contact() {
    let (ana, mut ben) = ana_and_ben();
    let invite = ben.invite();
    let mut eve = Someone::new(EVE);
    let hello = first_message(&mut eve, &invite);
    let shown = second_device(&ana, &invite).encode();
    ben.exchange(vec![with_account(&hello, EVE, shown.clone())]);
    assert_eq!(ben.standing(EVE), None);

    // The same introduction is good for someone who does not know Ana yet.
    let mut ben = Someone::new(BEN);
    let same = ben.invite();
    assert_eq!(same.account, invite.account);
    let shown = second_device(&ana, &same).encode();
    let hello = Envelope {
        to: same.address,
        ..hello
    };
    ben.exchange(vec![with_account(&hello, EVE, shown)]);
    assert_eq!(ben.standing(EVE), Some(Standing::Requested));
    ben.allow(EVE).unwrap();
    assert_eq!(ben.standing(EVE), Some(Standing::Confirmed));
}

fn with_account(hello: &Envelope, from: Identity, account: Vec<u8>) -> Envelope {
    let Body::Hello {
        name,
        relay,
        reply_to,
        ..
    } = body(hello)
    else {
        panic!("this is not a first message");
    };
    let changed = Body::Hello {
        name,
        relay,
        reply_to,
        account,
    };
    forge(hello, from, hello, changed)
}

#[test]
fn a_contact_can_move_to_another_relay() {
    let (mut ana, mut ben) = ana_and_ben();
    let number = ben.client.safety_number(ANA);
    let moved = Body::Hello {
        name: "Ana".to_owned(),
        relay: plain::relay("new relay"),
        reply_to: alkanet_envelope_core::Address([8; 32]),
        account: Vec::new(),
    };
    let moved = from_ana(&mut ana, moved);
    ben.exchange(vec![moved]);
    ben.write(ANA, "hello").unwrap();
    assert!(ben.relays().contains(&"new relay".to_owned()));
    assert_eq!(ben.client.safety_number(ANA), number);
}

/// Invites from before there were accounts have no saved keys that could be signed.
#[test]
fn an_invite_without_saved_keys_is_useless() {
    let mut ben = Someone::new(BEN);
    let invite = ben.invite();
    ben.restart(|records| {
        for (place, value) in records.iter_mut().filter(|(place, _)| place.key[0] == 5) {
            assert_eq!(place.chat, None);
            value.truncate(1 + 32);
        }
    });
    let mut eve = Someone::new(EVE);
    let mut old = invite;
    old.keys.truncate(33);
    let hello = first_message(&mut eve, &old);
    let (key, proof) = eve.stolen();
    let shown = Introduction::sign(proof, &old.account, &[], &key, &mut Counter(0));
    ben.exchange(vec![with_account(&hello, EVE, shown.encode())]);
    assert_eq!(ben.standing(EVE), None);
}

/// Chats from before there were accounts take the first account that is shown, but not one of someone else.
#[test]
fn an_earlier_chat_does_not_get_the_account_of_another_contact() {
    let (ana, mut ben) = ana_and_ben();
    let mut eve = Someone::new(EVE);
    meet(&mut eve, &mut ben, EVE);
    ben.restart(|records| {
        let chat = |place: &Place| place.chat == Some(EVE) && place.key[0] == 3;
        let (_, contact) = records.iter_mut().find(|(place, _)| chat(place)).unwrap();
        let mut value = Reader::new(contact);
        value.take(2 + 8 + 32).unwrap();
        (0..2).for_each(|_| drop(value.sized().unwrap().to_vec()));
        let length = contact.len() - value.rest().len();
        contact.truncate(length);
    });
    assert_eq!(ben.standing(EVE), Some(Standing::Unconfirmed));
    let nobody = Invite {
        account: PublicKey(Vec::new()),
        keys: Vec::new(),
        ..eve.invite()
    };
    let shown = Body::Account(second_device(&ana, &nobody).encode());
    eve.write(BEN, "anything").unwrap();
    let sent = eve.exchange(Vec::new()).remove(0);
    ben.exchange(vec![forge(&sent, EVE, &sent, shown)]);
    assert_eq!(ben.standing(EVE), Some(Standing::Unconfirmed));
}
