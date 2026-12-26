// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Single rules, without real encryption. Whole conversations are in `tests/e2e`.

use alkanet_crypto_core::{CryptoError, Identity, Moment, Random, Sessions};
use alkanet_envelope_core::{Address, Body, Envelope, Event, EventId};
use alkanet_messaging_core::{Client, CommandError, Profile, Request, State};
use alkanet_relays_core::{Refusal, Request as RelayRequest, Response};
use alkanet_routes_core::Mode::{self, Fast, Private};

const NOW: u64 = 1_000_000;
const ANA: Identity = Identity([1; 33]);
const BEN: Identity = Identity([2; 33]);

/// Counts up, so that every address and event ID differs.
struct Counter(u8);

impl Random for Counter {
    fn fill(&mut self, bytes: &mut [u8]) {
        self.0 += 1;
        bytes.fill(self.0);
    }
}

/// Puts the sender in front of the event instead of encrypting it.
struct Plain(Identity);

impl Sessions for Plain {
    fn me(&self) -> Identity {
        self.0
    }

    fn publish_keys(&mut self, _: Moment<'_>) -> Result<Vec<u8>, CryptoError> {
        Ok(self.0.0.to_vec())
    }

    fn owner(&self, keys: &[u8]) -> Result<Identity, CryptoError> {
        keys.try_into()
            .map(Identity)
            .map_err(|_| CryptoError::Invalid)
    }

    fn start(&mut self, keys: &[u8], _: Moment<'_>) -> Result<Identity, CryptoError> {
        self.owner(keys)
    }

    fn seal(&mut self, _: Identity, event: &[u8], _: Moment<'_>) -> Result<Vec<u8>, CryptoError> {
        Ok([&self.0.0, event].concat())
    }

    fn open(
        &mut self,
        from: Option<Identity>,
        sealed: &[u8],
        _: Moment<'_>,
    ) -> Result<(Identity, Vec<u8>), CryptoError> {
        let (sender, event) = sealed.split_at_checked(33).ok_or(CryptoError::Invalid)?;
        let sender = self.owner(sender)?;
        if from.is_some_and(|from| from != sender) {
            return Err(CryptoError::Invalid);
        }
        Ok((sender, event.to_vec()))
    }

    fn safety_number(&self, _: Identity) -> Result<String, CryptoError> {
        Ok(String::new())
    }

    fn save(&self) -> Result<Vec<u8>, CryptoError> {
        Ok(self.0.0.to_vec())
    }

    fn restore(saved: &[u8]) -> Result<Self, CryptoError> {
        Self(ANA).owner(saved).map(Self)
    }

    fn save_session(&self, _: Identity) -> Result<Vec<u8>, CryptoError> {
        Ok(Vec::new())
    }

    fn restore_session(&mut self, _: Identity, _: &[u8]) -> Result<(), CryptoError> {
        Ok(())
    }

    fn forget(&mut self, _: Identity) {}
}

/// Ben's device, on which Ana is a contact.
struct Ben {
    client: Client<Plain>,
    random: Counter,
    /// Where Ana writes to Ben.
    address: Address,
    now: u64,
}

impl Ben {
    fn new() -> Self {
        let mut random = Counter(0);
        let profile = |name: &str| Profile {
            name: name.to_owned(),
            relay: format!("{name}'s relay"),
        };
        let mut moment = Moment {
            now: NOW,
            random: &mut random,
        };
        let mut ana = Client::new(Plain(ANA), profile("Ana"), Fast);
        let invite = ana.invite(moment.again()).expect("keys are made");
        let mut client = Client::new(Plain(BEN), profile("Ben"), Fast);
        let accepted = client.accept(&invite, "Ana", moment.again());
        assert_eq!(accepted, Ok(ANA));
        let again = client.accept(&invite, "Ana", moment.again());
        assert_eq!(again, Err(CommandError::AlreadyKnown));
        let mut ben = Self {
            client,
            random,
            address: Address([0; 32]),
            now: NOW,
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
        self.client.due(self.now, routes)
    }

    fn requests(&mut self, routes: &[Mode]) -> Vec<(u64, RelayRequest)> {
        let decode = |request: Request| {
            let decoded = RelayRequest::decode(&request.bytes).expect("requests are valid");
            (request.id, decoded)
        };
        self.due(routes).into_iter().map(decode).collect()
    }

    fn answer(&mut self, id: u64, response: &Response) {
        let moment = Moment {
            now: self.now,
            random: &mut self.random,
        };
        self.client.answer(id, Some(&response.encode()), moment);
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
    let event = Event { id, at: 5, body }.encode().expect("small enough");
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
fn a_message_is_tried_again_until_the_relay_takes_it() {
    let mut ben = Ben::new();
    ben.write("hello");
    ben.drop_off(&Response::Refused(Refusal::Full));
    assert_eq!(ben.due(&[Fast]).len(), 0, "not at once");
    ben.drop_off(&Response::Refused(Refusal::NoAccess));
    assert_eq!(ben.states(), [State::Waiting]);
    ben.drop_off(&Response::Done);
    assert_eq!(ben.states(), [State::Sent]);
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
fn answers_that_come_late_or_twice_change_nothing() {
    let mut ben = Ben::new();
    ben.write("hello");
    let requests = ben.requests(&[Fast]);
    ben.now += 60_000;
    assert!(!ben.due(&[Fast]).is_empty(), "Ben gave up and tries again");
    for (id, _) in requests {
        ben.answer(id, &Response::Done);
    }
    assert_eq!(ben.states(), [State::Waiting]);
}

#[test]
fn an_envelope_is_confirmed_so_that_the_relay_can_delete_it() {
    let mut ben = Ben::new();
    ben.receive(from(ANA, text()));
    ben.now += 60_000;
    let confirms = |(_, request): &(u64, RelayRequest)| {
        matches!(request, RelayRequest::Next { done: Some(1), .. })
    };
    assert!(ben.requests(&[Fast]).iter().any(confirms));
}

#[test]
fn a_delivered_message_stays_delivered() {
    let mut ben = Ben::new();
    ben.write("hello");
    ben.drop_off(&Response::Refused(Refusal::Full));
    let id = ben.client.contacts()[&ANA].messages[0].id;
    ben.receive(from(ANA, Body::Delivered(id)));
    assert_eq!(ben.states(), [State::Delivered]);
    ben.drop_off(&Response::Done);
    assert_eq!(ben.states(), [State::Delivered]);
}

#[test]
fn an_invite_belongs_to_the_first_person_who_uses_it() {
    let mut ana = Ben::new();
    let moment = Moment {
        now: NOW,
        random: &mut ana.random,
    };
    ana.address = ana.client.invite(moment).unwrap().address;
    for (id, request) in ana.requests(&[Fast]) {
        if matches!(request, RelayRequest::Open { .. }) {
            ana.answer(id, &Response::Done);
        }
    }
    let hello = |name: &str| Body::Hello {
        name: name.to_owned(),
        relay: "relay".to_owned(),
        reply_to: Address([8; 32]),
    };
    let (first, second) = (Identity([5; 33]), Identity([6; 33]));
    ana.receive(from(first, hello("First")));
    ana.receive(from(second, hello("Second")));
    let contacts = ana.client.contacts();
    assert!(contacts.contains_key(&first) && !contacts.contains_key(&second));
}
