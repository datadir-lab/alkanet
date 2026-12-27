// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What a relay does with requests.

use alkanet_envelope_core::{Address, Envelope};
use alkanet_relays_core::{Limits, Mailboxes, Refusal, Request, Response, Secret};

const ANA: Address = Address([1; 32]);
const KEY: Secret = Secret([2; 32]);
const WRONG: Secret = Secret([3; 32]);

fn ask(relay: &mut Mailboxes, now: u64, request: &Request) -> Response {
    Response::decode(&relay.answer(&request.encode(), now)).expect("relays answer correctly")
}

fn letter(text: &str, expires_at: u64) -> Vec<u8> {
    let sealed = text.as_bytes().to_vec();
    Envelope {
        to: ANA,
        expires_at,
        sealed,
    }
    .encode()
    .expect("small enough")
}

fn drop_off(text: &str, expires_at: u64) -> Request {
    Request::Drop {
        envelope: letter(text, expires_at),
    }
}

const fn next(done: Option<u64>) -> Request {
    Request::Next {
        address: ANA,
        secret: KEY,
        done,
    }
}

fn relay(limits: Limits) -> Mailboxes {
    let mut relay = Mailboxes::new(limits);
    let open = Request::Open {
        address: ANA,
        secret: KEY,
    };
    assert_eq!(ask(&mut relay, 0, &open), Response::Done);
    assert_eq!(
        ask(&mut relay, 0, &open),
        Response::Done,
        "opening twice is fine"
    );
    relay
}

#[test]
fn envelopes_come_out_in_order_and_stay_until_confirmed() {
    let mut relay = relay(Limits::default());
    for text in ["one", "two"] {
        assert_eq!(ask(&mut relay, 0, &drop_off(text, 100)), Response::Done);
    }
    let one = Response::Envelope {
        number: 1,
        envelope: letter("one", 100),
    };
    let two = Response::Envelope {
        number: 2,
        envelope: letter("two", 100),
    };
    assert_eq!(ask(&mut relay, 1, &next(None)), one);
    assert_eq!(ask(&mut relay, 1, &next(None)), one, "not confirmed yet");
    assert_eq!(ask(&mut relay, 1, &next(Some(1))), two);
    assert_eq!(
        ask(&mut relay, 1, &next(Some(1))),
        two,
        "confirming twice is harmless"
    );
    assert_eq!(ask(&mut relay, 1, &next(Some(2))), Response::Empty);
}

#[test]
fn a_repeated_envelope_is_kept_once() {
    let mut relay = relay(Limits::default());
    for _ in 0..2 {
        assert_eq!(ask(&mut relay, 0, &drop_off("one", 100)), Response::Done);
    }
    assert_eq!(ask(&mut relay, 1, &next(Some(1))), Response::Empty);
}

#[test]
fn only_the_owner_can_read_or_take_over_a_mailbox() {
    let mut relay = relay(Limits::default());
    let refused = Response::Refused(Refusal::NoAccess);
    let read = Request::Next {
        address: ANA,
        secret: WRONG,
        done: Some(1),
    };
    let missing = Request::Next {
        address: Address([9; 32]),
        secret: KEY,
        done: None,
    };
    assert_eq!(ask(&mut relay, 0, &drop_off("one", 100)), Response::Done);
    assert_eq!(ask(&mut relay, 1, &read), refused);
    assert_eq!(
        ask(&mut relay, 1, &missing),
        refused,
        "looks the same as a wrong secret"
    );
    assert_eq!(
        ask(
            &mut relay,
            1,
            &Request::Open {
                address: ANA,
                secret: WRONG
            }
        ),
        refused
    );
    assert_ne!(
        ask(&mut relay, 1, &next(None)),
        Response::Empty,
        "nothing was deleted"
    );
}

/// Otherwise a request from before the restart could delete an envelope that its reader never saw.
#[test]
fn numbers_do_not_repeat_after_a_restart() {
    let numbers = |now: u64| {
        let mut relay = relay(Limits::default());
        [1, 2, 3].map(|round| {
            let text = ["one", "two", "three"][round - 1];
            ask(&mut relay, now, &drop_off(text, u64::MAX));
            let Response::Envelope { number, .. } = ask(&mut relay, now, &next(None)) else {
                panic!("there is an envelope");
            };
            ask(&mut relay, now, &next(Some(number)));
            number
        })
    };
    let (before, after) = (numbers(1_000), numbers(1_500));
    assert_eq!(
        (before, after),
        ([1_000, 1_001, 1_002], [1_500, 1_501, 1_502])
    );
}

#[test]
fn envelopes_expire() {
    let mut relay = relay(Limits {
        keep_for: 50,
        ..Limits::default()
    });
    let expired = Response::Refused(Refusal::Expired);
    assert_eq!(ask(&mut relay, 10, &drop_off("late", 10)), expired);
    assert_eq!(ask(&mut relay, 10, &drop_off("soon", 20)), Response::Done);
    assert_eq!(
        ask(&mut relay, 10, &drop_off("never", u64::MAX)),
        Response::Done
    );
    let kept = Response::Envelope {
        number: 11,
        envelope: letter("never", u64::MAX),
    };
    assert_eq!(ask(&mut relay, 20, &next(None)), kept);
    assert_eq!(
        ask(&mut relay, 60, &next(None)),
        Response::Empty,
        "the relay has its own limit"
    );
}

#[test]
fn a_relay_refuses_more_than_it_wants_to_hold() {
    let mut relay = relay(Limits {
        mailboxes: 1,
        envelopes_per_day: 1,
        keep_for: 50,
    });
    let full = Response::Refused(Refusal::Full);
    let another = Request::Open {
        address: Address([5; 32]),
        secret: KEY,
    };
    assert_eq!(ask(&mut relay, 0, &another), full);
    assert_eq!(ask(&mut relay, 0, &drop_off("one", 100)), Response::Done);
    assert_eq!(ask(&mut relay, 0, &drop_off("two", 100)), full);
    let (last, tomorrow) = (24 * 3_600_000 - 1, 24 * 3_600_000);
    assert_eq!(ask(&mut relay, last, &drop_off("two", u64::MAX)), full);
    let taken = ask(&mut relay, tomorrow, &drop_off("two", u64::MAX));
    assert_eq!(taken, Response::Done, "a day passed");
}

/// Eve fills Ana's mailbox, and watches whether there is space again.
#[test]
fn a_full_mailbox_does_not_tell_whether_its_owner_was_there() {
    let seen_by_eve = |ana_is_there: bool, repeated: bool| {
        let mut relay = relay(Limits {
            envelopes_per_day: 3,
            ..Limits::default()
        });
        let mut done = None;
        (0..6)
            .map(|round| {
                let text = if repeated {
                    "same".to_owned()
                } else {
                    format!("{round}")
                };
                let seen = ask(&mut relay, round, &drop_off(&text, u64::MAX));
                if ana_is_there {
                    while let Response::Envelope { number, .. } =
                        ask(&mut relay, round, &next(done))
                    {
                        done = Some(number);
                    }
                }
                seen
            })
            .collect::<Vec<_>>()
    };
    for repeated in [false, true] {
        assert_eq!(seen_by_eve(true, repeated), seen_by_eve(false, repeated));
        assert_eq!(
            seen_by_eve(true, repeated)[5],
            Response::Refused(Refusal::Full)
        );
    }
}

#[test]
fn nonsense_is_refused() {
    let mut relay = relay(Limits::default());
    let malformed = Response::Refused(Refusal::Malformed);
    let empty = Request::Drop {
        envelope: Vec::new(),
    };
    assert_eq!(ask(&mut relay, 0, &empty), malformed);
    assert_eq!(
        Response::decode(&relay.answer(b"GET / HTTP/1.1", 0)),
        Ok(malformed)
    );
}
