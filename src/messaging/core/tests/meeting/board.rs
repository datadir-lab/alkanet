// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A relay with cards, for tests with public addresses.

use crate::people::*;
use crate::plain;
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Address, Envelope};
use alkanet_identity_core::PublicAddress;
use alkanet_messaging_core::{Client, CommandError, Names, Request as Sent};
use alkanet_relays_core::{Refusal, Request, Response};
use alkanet_routes_core::Mode::Fast;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Board {
    pub cards: BTreeMap<Address, Vec<u8>>,
    /// Where letters were dropped off, in this order.
    pub dropped: Vec<Address>,
    /// A relay from before there were cards.
    pub is_old: bool,
    /// Where cards were put up, in this order.
    pub shown: Vec<Address>,
    answered: usize,
    open: BTreeSet<Address>,
    letters: Vec<Envelope>,
}

impl Board {
    fn answer(&mut self, request: Request, number: u64) -> Response {
        self.answered += 1;
        match request {
            Request::Open { address, .. } => {
                self.open.insert(address);
                Response::Done
            }
            Request::Drop { envelope } => {
                let envelope = Envelope::decode(&envelope).expect("envelopes are valid");
                self.dropped.push(envelope.to);
                self.letters.push(envelope);
                Response::Done
            }
            Request::Next { address, .. } if self.open.contains(&address) => {
                let mut letters = self.letters.iter();
                let index = letters.position(|letter| letter.to == address);
                index.map_or(Response::Empty, |index| Response::Envelope {
                    number,
                    envelope: self.letters.remove(index).encode().expect("small enough"),
                })
            }
            Request::Show { .. } | Request::Look { .. } if self.is_old => {
                Response::Refused(Refusal::Malformed)
            }
            Request::Show { address, card, .. } if self.open.contains(&address) => {
                if card.is_empty() {
                    self.cards.remove(&address);
                } else {
                    self.shown.push(address);
                    self.cards.insert(address, card);
                }
                Response::Done
            }
            Request::Look { address } if self.cards.contains_key(&address) => Response::Card {
                card: self.cards[&address].clone(),
            },
            _ => Response::Refused(Refusal::NoAccess),
        }
    }

    /// Everyone talks to the relay for a while.
    pub fn pass(&mut self, people: &mut [&mut Someone]) {
        for _ in 0..40 {
            for someone in &mut *people {
                self.turn(someone);
            }
        }
    }

    /// Answers what is due now, and returns whether there was anything.
    pub fn is_asked_by(&mut self, someone: &mut Someone) -> bool {
        let before = self.answered;
        self.answer_due(someone);
        self.answered > before
    }

    fn turn(&mut self, someone: &mut Someone) {
        someone.now += 60_000;
        self.answer_due(someone);
    }

    fn answer_due(&mut self, someone: &mut Someone) {
        for request in someone.act(|client, moment| client.due(moment, &[Fast])) {
            self.reply(someone, &request);
        }
    }

    /// Does what was asked, and tells the app.
    pub fn reply(&mut self, someone: &mut Someone, request: &Sent) {
        let answer = self.answer(plain::request(&request.bytes), someone.now);
        let answer = plain::answer(&request.bytes, &answer);
        someone.act(|client, moment| client.answer(request.id, Some(&answer), moment));
    }

    /// Does what was asked, but the answer is lost on the way.
    pub fn lose_answer(&mut self, request: &Sent) {
        self.answer(plain::request(&request.bytes), 0);
    }

    /// Answers everything until a card is to be put up, and returns that request without doing it.
    pub fn hold_card(&mut self, someone: &mut Someone) -> Sent {
        for _ in 0..40 {
            someone.now += 60_000;
            let mut held = None;
            for request in someone.act(|client, moment| client.due(moment, &[Fast])) {
                let shows = matches!(
                    plain::request(&request.bytes),
                    Request::Show { card, .. } if !card.is_empty()
                );
                if shows && held.is_none() {
                    held = Some(request);
                } else {
                    self.reply(someone, &request);
                }
            }
            if let Some(held) = held {
                return held;
            }
        }
        panic!("the card is never sent");
    }

    /// The relay takes the card, but does not answer when it is asked for letters.
    pub fn pass_without_letters(&mut self, someone: &mut Someone) {
        for _ in 0..3 {
            someone.now += 60_000;
            for request in someone.act(|client, moment| client.due(moment, &[Fast])) {
                let asked = plain::request(&request.bytes);
                let is_next = matches!(asked, Request::Next { .. });
                let answer = self.answer_unless(is_next, asked, someone.now);
                let answer = answer.map(|answer| plain::answer(&request.bytes, &answer));
                someone.act(|client, moment| client.answer(request.id, answer.as_deref(), moment));
            }
        }
    }

    fn answer_unless(&mut self, silent: bool, request: Request, number: u64) -> Option<Response> {
        (!silent).then(|| self.answer(request, number))
    }
}

pub fn ask_for(
    someone: &mut Someone,
    public: &PublicAddress,
    ours: &str,
) -> Result<(), CommandError> {
    let names = Names {
        theirs: "Ana",
        ours,
    };
    someone.act(|client, _| client.search(public, names))
}

/// Ana, her public address, and the relay with her card.
pub fn opened() -> (Board, Someone, PublicAddress) {
    opened_by(Someone::new(ANA))
}

pub fn opened_by(mut someone: Someone) -> (Board, Someone, PublicAddress) {
    let mut board = Board::default();
    let public = someone.act(Client::open_address);
    board.pass(&mut [&mut someone]);
    let open = someone.client.public_address().expect("it is open");
    assert!(open.shown && !open.refused);
    (board, someone, public.expect("keys are made"))
}

pub fn stranger(number: u8) -> Someone {
    Someone::new(Identity([number; 33]))
}
