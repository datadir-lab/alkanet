// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! People whose messages are not encrypted, so that tests can change them on the way.

pub use crate::plain::event_bytes;
use crate::plain::{self, Counter, Key, Plain};
use alkanet_crypto_core::{AccountKey, Identity, Moment, PublicKey};
use alkanet_envelope_core::{Body, Chain, Envelope, Event, EventId, Reader};
use alkanet_identity_core::{Invite, Proof};
use alkanet_messaging_core::{
    Changes, Client, CommandError, Names, Place, Profile, Records, Standing, State,
};
use alkanet_relays_core::{Request, Response};
use alkanet_routes_core::Mode::Fast;
use std::sync::atomic::{AtomicU64, Ordering};

pub const ANA: Identity = Identity([1; 33]);
pub const BEN: Identity = Identity([2; 33]);
pub const EVE: Identity = Identity([3; 33]);

pub struct Someone {
    pub client: Client<Plain>,
    pub random: Counter,
    pub now: u64,
    /// The pieces of pictures and recordings that a store would keep (ADR-0054).
    pub pieces: Records,
}

impl Someone {
    pub fn new(identity: Identity) -> Self {
        Self::with_random(identity, u64::from(identity.0[0]) * 1_000)
    }

    pub fn with_random(identity: Identity, start: u64) -> Self {
        let mut random = Counter(start);
        let profile = Profile {
            name: format!("{identity:?}"),
            relay: plain::relay("relay"),
        };
        let moment = Moment {
            now: 1,
            random: &mut random,
        };
        let client = Client::new(Plain::new(identity), profile, Fast, moment);
        Self {
            client,
            random,
            now: 1,
            pieces: Records::new(),
        }
    }

    pub fn act<T>(&mut self, action: impl FnOnce(&mut Client<Plain>, Moment<'_>) -> T) -> T {
        let (now, random) = (self.now, &mut self.random);
        action(&mut self.client, Moment { now, random })
    }

    pub fn invite(&mut self) -> Invite {
        self.invite_for("Guest")
    }

    pub fn invite_for(&mut self, name: &str) -> Invite {
        self.act(|client, moment| client.invite(name, moment))
            .expect("keys are made")
    }

    pub fn accept(&mut self, invite: &Invite) -> Result<Identity, CommandError> {
        self.accept_as(invite, "")
    }

    /// Uses an invite, and tells this name.
    pub fn accept_as(&mut self, invite: &Invite, ours: &str) -> Result<Identity, CommandError> {
        let names = Names {
            theirs: "Friend",
            ours,
        };
        self.act(|client, moment| client.accept(invite, names, moment))
    }

    pub fn allow(&mut self, with: Identity) -> Result<(), CommandError> {
        self.act(|client, moment| client.allow(with, moment))
    }

    pub fn write(&mut self, to: Identity, text: &str) -> Result<EventId, CommandError> {
        self.act(|client, moment| client.write(to, text, moment))
    }

    /// Receives these envelopes, and returns everything that was sent since the last time.
    pub fn exchange(&mut self, mut incoming: Vec<Envelope>) -> Vec<Envelope> {
        let mut sent = Vec::new();
        for _ in 0..incoming.len() + 6 {
            self.now += 60_000;
            sent.extend(self.ask_relays(&mut incoming));
        }
        sent
    }

    /// The same, with `step` milliseconds between looks, until everything arrived or `rounds` are over.
    pub fn exchange_every(
        &mut self,
        mut incoming: Vec<Envelope>,
        step: u64,
        rounds: usize,
    ) -> Vec<Envelope> {
        let mut sent = Vec::new();
        for _ in 0..rounds {
            self.now += step;
            let waiting = !incoming.is_empty();
            sent.extend(self.ask_relays(&mut incoming));
            if !waiting && incoming.is_empty() {
                break;
            }
        }
        sent
    }

    /// The same, but no time passes.
    pub fn exchange_at_once(&mut self, mut incoming: Vec<Envelope>) -> Vec<Envelope> {
        let mut sent = Vec::new();
        for _ in 0..incoming.len() + 2 {
            sent.extend(self.ask_relays(&mut incoming));
        }
        sent
    }

    fn ask_relays(&mut self, incoming: &mut Vec<Envelope>) -> Vec<Envelope> {
        let mut sent = Vec::new();
        for request in self.act(|client, moment| client.due(moment, &[Fast])) {
            let answer = match plain::request(&request.bytes) {
                Request::Drop { envelope } => {
                    sent.push(Envelope::decode(&envelope).expect("envelopes are valid"));
                    Response::Done
                }
                Request::Next { address, .. } => {
                    let ours = incoming.iter().position(|one| one.to == address);
                    ours.map_or(Response::Empty, |index| Response::Envelope {
                        number: self.now,
                        envelope: incoming.remove(index).encode().expect("small enough"),
                    })
                }
                _ => Response::Done,
            };
            let answer = plain::answer(&request.bytes, &answer);
            self.act(|client, moment| client.answer(request.id, Some(&answer), moment));
        }
        sent
    }

    /// The relays that this app would contact now.
    pub fn relays(&mut self) -> Vec<String> {
        self.now += 60_000;
        let requests = self.act(|client, moment| client.due(moment, &[Fast]));
        requests.into_iter().map(|request| request.relay).collect()
    }

    /// Saves the pieces that changed, as a store would.
    pub fn keep_pieces(&mut self) {
        let changes = self.client.changes().expect("it can be saved");
        let records = changes.records.into_iter();
        let pieces = records.filter(|(place, _)| place.is_piece()).collect();
        let forgotten = changes.forgotten;
        Changes {
            forgotten,
            records: pieces,
        }
        .apply(&mut self.pieces);
    }

    /// What a picture or a recording holds, read as an app reads it: from the store, and what is not saved yet
    /// from memory.
    pub fn bytes(&self, with: Identity, of: EventId) -> Option<Vec<u8>> {
        let reading = self.client.reading(with, of)?;
        reading
            .join(&mut self.pieces.clone())
            .expect("memory can be read")
    }

    /// The picture that a contact gave us, read as an app reads it.
    pub fn bytes_of_picture(&self, of: Identity) -> Option<Vec<u8>> {
        let reading = self.client.picture_of(of)?;
        reading
            .join(&mut self.pieces.clone())
            .expect("memory can be read")
    }

    /// Changes what is saved while the app is closed.
    ///
    /// # Panics
    /// If the store would not hold exactly the pieces that the client knows, or the client keeps bytes of them.
    pub fn restart(&mut self, change: impl FnOnce(&mut Records)) {
        self.keep_pieces();
        let held: Vec<&Place> = self.pieces.keys().collect();
        assert_eq!(
            held,
            Vec::from_iter(&self.client.pieces()),
            "a piece was lost"
        );
        let mut saved = self.client.everything().expect("it can be saved");
        saved.extend(self.pieces.clone());
        change(&mut saved);
        self.pieces = saved.clone();
        self.pieces.retain(|place, _| place.is_piece());
        let restored = self.act(|_, moment| Client::restore(&saved, moment));
        self.client = restored.expect("nothing is damaged").expect("not empty");
        assert_eq!(self.client.unsaved_bytes(), 0, "only the store has pieces");
    }

    pub fn standing(&self, with: Identity) -> Option<Standing> {
        let contact = self.client.contacts().get(&with);
        contact.map(|contact| contact.standing(with))
    }

    /// The account that we think this contact has.
    pub fn account_of(&self, with: Identity) -> Option<PublicKey> {
        self.client.contacts()[&with].account().cloned()
    }

    pub fn texts(&self, with: Identity) -> Vec<&str> {
        let messages = self.client.contacts()[&with].messages.iter();
        let received = messages.filter(|message| message.state == State::Received);
        received.map(|message| message.text.as_str()).collect()
    }

    /// The main key and the proof of this account, as whoever copied the device has them.
    pub fn stolen(&self) -> (Key, Proof) {
        let everything = self.client.everything().expect("it can be saved");
        let place = Place {
            chat: None,
            key: vec![8],
        };
        let mut saved = Reader::new(&everything[&place][1..]);
        let mut next = || saved.sized().expect("there are two parts");
        let key = Key::restore(next()).expect("it is a key");
        (key, Proof::decode(next()).expect("it is a proof"))
    }
}

/// Two people who met without anyone in between.
pub fn ana_and_ben() -> (Someone, Someone) {
    let (mut ana, mut ben) = (Someone::new(ANA), Someone::new(BEN));
    meet(&mut ana, &mut ben, ANA);
    (ana, ben)
}

pub fn meet(host: &mut Someone, guest: &mut Someone, host_id: Identity) {
    let invite = host.invite();
    assert_eq!(guest.accept(&invite), Ok(host_id));
    let hello = guest.exchange(Vec::new());
    assert_eq!(host.exchange(hello), [], "nobody agreed yet");
    assert_eq!(host.allow(guest.client.me()), Ok(()));
    let answer = host.exchange(Vec::new());
    guest.exchange(answer);
}

/// How many events were forged, so that each gets a number of its own.
static FORGED: AtomicU64 = AtomicU64::new(1);

/// Changes what is inside an envelope, and who it seems to come from.
pub fn forge(envelope: &Envelope, from: Identity, to: &Envelope, body: Body) -> Envelope {
    let mut event =
        Event::decode(event_bytes(&envelope.sealed)).expect("nothing is encrypted here");
    event.body = body;
    // Far ahead in the chain, as if the events around it were lost, so that only what a test is about is noticed.
    // Each forged event has a number of its own, with gaps between them (ADR-0072).
    event.chain = event.chain.map(|_| Chain {
        number: 1_000_000 + FORGED.fetch_add(1, Ordering::Relaxed) * 1_000,
        previous: [0xAB; 32],
    });
    let event = event.encode().expect("small enough");
    Envelope {
        sealed: [&from.0, event.as_slice()].concat(),
        ..to.clone()
    }
}

pub fn body(envelope: &Envelope) -> Body {
    let event = Event::decode(event_bytes(&envelope.sealed));
    event.expect("nothing is encrypted here").body
}

/// An event from Ana, in the mailbox that Ben made for her.
pub fn from_ana(ana: &mut Someone, body: Body) -> Envelope {
    ana.write(BEN, "anything").expect("Ben is known");
    let sent = ana.exchange(Vec::new());
    forge(&sent[0], ANA, &sent[0], body)
}

/// An envelope to the mailbox that is named in a first message.
pub fn answer_address(hello: &Envelope) -> Envelope {
    let Body::Hello { reply_to, .. } = body(hello) else {
        panic!("this is not a first message");
    };
    Envelope {
        to: reply_to,
        ..hello.clone()
    }
}
