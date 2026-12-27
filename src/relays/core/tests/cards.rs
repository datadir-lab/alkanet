// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Cards at a relay, which let strangers write to someone.

use alkanet_envelope_core::Address;
use alkanet_relays_core::{Limits, Mailboxes, Refusal, Request, Response, Secret};

const ANA: Address = Address([1; 32]);
const KEY: Secret = Secret([2; 32]);
const NOBODY: Response = Response::Refused(Refusal::NoAccess);

fn ask(relay: &mut Mailboxes, now: u64, request: &Request) -> Response {
    Response::decode(&relay.answer(&request.encode(), now)).expect("relays answer correctly")
}

fn relay() -> Mailboxes {
    let mut relay = Mailboxes::new(Limits::default());
    let open = Request::Open {
        address: ANA,
        secret: KEY,
    };
    assert_eq!(ask(&mut relay, 0, &open), Response::Done);
    relay
}

fn show(secret: Secret, card: &[u8]) -> Request {
    Request::Show {
        address: ANA,
        secret,
        card: card.to_vec(),
    }
}

const LOOK: Request = Request::Look { address: ANA };

#[test]
fn everyone_sees_the_latest_card() {
    let mut relay = relay();
    for card in [b"one", b"two"] {
        assert_eq!(ask(&mut relay, 0, &show(KEY, card)), Response::Done);
        let card = card.to_vec();
        for _ in 0..2 {
            let seen = ask(&mut relay, 0, &LOOK);
            assert_eq!(seen, Response::Card { card: card.clone() });
        }
    }
}

#[test]
fn an_empty_card_takes_it_down() {
    let mut relay = relay();
    ask(&mut relay, 0, &show(KEY, b"card"));
    assert_eq!(ask(&mut relay, 0, &show(KEY, b"")), Response::Done);
    assert_eq!(ask(&mut relay, 0, &LOOK), NOBODY);
}

#[test]
fn only_the_owner_of_a_mailbox_puts_up_a_card() {
    let mut relay = relay();
    assert_eq!(ask(&mut relay, 0, &show(Secret([3; 32]), b"Eve")), NOBODY);
    assert_eq!(ask(&mut relay, 0, &LOOK), NOBODY);
    let mut empty = Mailboxes::new(Limits::default());
    assert_eq!(ask(&mut empty, 0, &show(KEY, b"no mailbox")), NOBODY);
}

/// Looking must not tell whether an address belongs to someone who has no card.
#[test]
fn a_mailbox_without_a_card_looks_like_none() {
    let mut empty = Mailboxes::new(Limits::default());
    let nothing = ask(&mut empty, 0, &LOOK);
    assert_eq!(ask(&mut relay(), 0, &LOOK), nothing);
}

#[test]
fn a_card_is_gone_when_its_owner_stays_away() {
    let mut relay = relay();
    ask(&mut relay, 5, &show(KEY, b"card"));
    let kept = Limits::default().keep_for;
    assert_ne!(ask(&mut relay, 4 + kept, &LOOK), NOBODY);
    assert_eq!(ask(&mut relay, 5 + kept, &LOOK), NOBODY);
}
