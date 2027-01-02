// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Single rules, without real encryption. Whole conversations are in `tests/e2e`.

#[path = "../plain/mod.rs"]
mod plain;
mod relays;
mod waking;

use alkanet_crypto_core::{Identity, Moment};
use alkanet_envelope_core::{Address, Body, Envelope, Event, EventId};
use alkanet_messaging_core::{Client, CommandError, Names, Profile, Request, State};
use alkanet_relays_core::{Refusal, Request as RelayRequest, Response};
use alkanet_routes_core::Mode::{self, Fast, Private};
use plain::{Counter, Plain};
use std::collections::BTreeMap;

const NOW: u64 = 1_000_000;
const ANA: Identity = Identity([1; 33]);
const BEN: Identity = Identity([2; 33]);

fn relay(name: &str) -> String {
    let onion = &name.to_lowercase().repeat(19)[..56];
    plain::relay(&format!("{name}:1,{onion}.onion:1"))
}

/// Ben's device, on which Ana is a contact.
struct Ben {
    client: Client<Plain>,
    random: Counter,
    /// Where Ana writes to Ben.
    address: Address,
    now: u64,
    /// The requests of this device, as sent.
    sent: BTreeMap<u64, Vec<u8>>,
}

impl Ben {
    fn new() -> Self {
        Self::with_relay(&relay("Ben"))
    }

    fn with_relay(own: &str) -> Self {
        let mut random = Counter(0);
        let profile = |name: &str| Profile {
            name: name.to_owned(),
            relay: if name == "Ben" {
                own.to_owned()
            } else {
                relay(name)
            },
        };
        let mut moment = Moment {
            now: NOW,
            random: &mut random,
        };
        let mut ana = Client::new(Plain::new(ANA), profile("Ana"), Fast, moment.again());
        let invite = ana.invite("Ben", moment.again()).expect("keys are made");
        let names = Names {
            theirs: "Ana",
            ours: "Ben",
        };
        let mut client = Client::new(Plain::new(BEN), profile("Ben"), Fast, moment.again());
        let accepted = client.accept(&invite, names, moment.again());
        assert_eq!(accepted, Ok(ANA));
        let again = client.accept(&invite, names, moment.again());
        assert_eq!(again, Err(CommandError::AlreadyKnown));
        let mut ben = Self {
            client,
            random,
            address: Address([0; 32]),
            now: NOW,
            sent: BTreeMap::new(),
        };
        for (id, request) in ben.requests(&[Fast]) {
            if let RelayRequest::Open { address, .. } = request {
                ben.address = address;
            }
            ben.answer(id, &Response::Done);
        }
        ben
    }

    fn due(&mut self, routes: &[Mode]) -> Vec<Request> {
        let moment = Moment {
            now: self.now,
            random: &mut self.random,
        };
        let requests = self.client.due(moment, routes);
        let sent = requests
            .iter()
            .map(|request| (request.id, request.bytes.clone()));
        self.sent.extend(sent);
        requests
    }

    fn requests(&mut self, routes: &[Mode]) -> Vec<(u64, RelayRequest)> {
        let decode = |request: Request| (request.id, plain::request(&request.bytes));
        self.due(routes).into_iter().map(decode).collect()
    }

    fn answer(&mut self, id: u64, response: &Response) {
        let answer = plain::answer(&self.sent[&id], response);
        let moment = Moment {
            now: self.now,
            random: &mut self.random,
        };
        self.client.answer(id, Some(&answer), moment);
    }

    fn write(&mut self, text: &str) {
        let moment = Moment {
            now: self.now,
            random: &mut self.random,
        };
        self.client.write(ANA, text, moment).expect("Ana is known");
    }

    /// Answers the next look into the mailbox with this sealed message.
    fn receive(&mut self, sealed: Vec<u8>) {
        self.now += 60_000;
        let envelope = Envelope {
            to: self.address,
            expires_at: u64::MAX,
            sealed,
        };
        let envelope = envelope.encode().expect("small enough");
        let requests = self.requests(&[Fast]);
        let ours = |request: &RelayRequest| matches!(request, RelayRequest::Next { address, .. } if *address == self.address);
        let look = requests.iter().find(|(_, request)| ours(request));
        let (id, _) = look.expect("Ben looks into his mailbox");
        self.answer(
            *id,
            &Response::Envelope {
                number: 1,
                envelope,
            },
        );
    }

    /// Answers the next message that Ben drops off.
    fn drop_off(&mut self, response: &Response) {
        self.now += 60_000;
        let requests = self.requests(&[Fast]);
        let dropped = requests
            .iter()
            .find(|(_, request)| matches!(request, RelayRequest::Drop { .. }));
        let (id, _) = dropped.expect("Ben has something to send");
        self.answer(*id, response);
    }

    fn states(&self) -> Vec<State> {
        let messages = self.client.contacts()[&ANA].messages.iter();
        messages.map(|message| message.state).collect()
    }
}

fn from(sender: Identity, body: Body) -> Vec<u8> {
    let id = EventId([9; 16]);
    let event = Event {
        id,
        at: 5,
        lists: None,
        chain: None,
        body,
    }
    .encode()
    .expect("small enough");
    [&sender.0, event.as_slice()].concat()
}

fn text() -> Body {
    Body::Text("hi".to_owned())
}

#[test]
fn an_event_that_arrives_twice_is_shown_once() {
    let mut ben = Ben::new();
    ben.receive(from(ANA, text()));
    ben.receive(from(ANA, text()));
    assert_eq!(ben.states(), [State::Received]);
}

#[test]
fn messages_from_others_and_damaged_ones_are_only_counted() {
    let mut ben = Ben::new();
    ben.receive(from(Identity([3; 33]), text()));
    ben.receive(vec![1; 33]);
    assert_eq!(ben.states(), []);
    assert_eq!(ben.client.contacts()[&ANA].unreadable, 2);
}

#[test]
fn a_message_that_can_never_arrive_does_not_block_the_next() {
    let mut ben = Ben::new();
    ben.write("too late");
    ben.write("in time");
    ben.drop_off(&Response::Refused(Refusal::Expired));
    ben.drop_off(&Response::Done);
    assert_eq!(ben.states(), [State::Failed, State::Sent]);
}

#[test]
fn a_private_chat_does_not_even_look_for_messages_on_a_fast_route() {
    let mut ben = Ben::new();
    ben.client.set_mode(ANA, Private).unwrap();
    assert_eq!(ben.due(&[Fast]), []);
    let requests = ben.due(&[Fast, Private]);
    assert_ne!(requests.len(), 0);
    assert!(requests.iter().all(|request| request.mode == Private));
}

#[test]
fn a_delivered_message_stays_delivered() {
    let mut ben = Ben::new();
    ben.write("hello");
    ben.drop_off(&Response::Refused(Refusal::Full));
    let id = ben.client.contacts()[&ANA].messages[0].id;
    ben.receive(from(ANA, Body::Delivered(vec![id])));
    assert_eq!(ben.states(), [State::Delivered]);
    ben.drop_off(&Response::Done);
    assert_eq!(ben.states(), [State::Delivered]);
}
