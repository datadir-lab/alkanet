// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Runs the fuzz checks on every pull request, without a nightly (ADR-0064): the committed vectors, every
//! truncation and one-byte change of them, and seeded random inputs.

use alkanet_envelope_core::{About, Address, Body, Envelope, Event, EventId, Media};
use test_support::random::Random;
use test_support::seeds::for_each_seed;

/// The time in `src/envelope/core/tests/vectors.rs`.
const AT: u64 = 0x0000_019B_5A2C_8D00;

/// Where the kind of an event is in its padded bytes: length, version, id, time.
const KIND: usize = 4 + 1 + 16 + 8;

const ENVELOPE_CORPUS: [(&str, &[u8]); 1] = [(
    "vector-envelope",
    include_bytes!("../../corpus/envelope/vector-envelope"),
)];

const EVENT_CORPUS: [(&str, &[u8]); 9] = [
    (
        "vector-text",
        include_bytes!("../../corpus/event/vector-text"),
    ),
    (
        "vector-account",
        include_bytes!("../../corpus/event/vector-account"),
    ),
    (
        "vector-hello",
        include_bytes!("../../corpus/event/vector-hello"),
    ),
    (
        "vector-picture",
        include_bytes!("../../corpus/event/vector-picture"),
    ),
    (
        "vector-voice",
        include_bytes!("../../corpus/event/vector-voice"),
    ),
    (
        "vector-reply",
        include_bytes!("../../corpus/event/vector-reply"),
    ),
    (
        "vector-reaction",
        include_bytes!("../../corpus/event/vector-reaction"),
    ),
    (
        "vector-change",
        include_bytes!("../../corpus/event/vector-change"),
    ),
    (
        "vector-taken-back",
        include_bytes!("../../corpus/event/vector-taken-back"),
    ),
];

fn counting() -> EventId {
    EventId(std::array::from_fn(|index| u8::try_from(index).unwrap()))
}

fn event(id: EventId, body: Body) -> Vec<u8> {
    Event { id, at: AT, body }.encode().unwrap()
}

fn piece(media: Media) -> Body {
    Body::Piece {
        media,
        of: EventId([0xAB; 16]),
        part: 2,
        parts: 3,
        bytes: vec![7, 8],
    }
}

fn about(what: About) -> Body {
    Body::About {
        of: EventId([0xAB; 16]),
        what,
    }
}

/// The events of `src/envelope/core/tests/vectors.rs`, in the order of [`EVENT_CORPUS`].
fn vector_events() -> Vec<Vec<u8>> {
    let hello = Body::Hello {
        name: "Ana".to_owned(),
        relay: "r:1".to_owned(),
        reply_to: Address([0xCD; 32]),
        account: vec![7, 8],
    };
    let one = EventId([1; 16]);
    vec![
        event(counting(), Body::Text("hi".to_owned())),
        event(counting(), Body::Account(vec![7, 8])),
        event(counting(), hello),
        event(one, piece(Media::Picture)),
        event(one, piece(Media::Voice)),
        event(one, about(About::Reply("hi".to_owned()))),
        event(one, about(About::Reaction("!".to_owned()))),
        event(one, about(About::Change("hi".to_owned()))),
        event(one, about(About::TakenBack)),
    ]
}

fn vector_envelope() -> Vec<u8> {
    let envelope = Envelope {
        to: Address([0xAB; 32]),
        expires_at: AT,
        sealed: vec![1, 2, 3],
    };
    envelope.encode().unwrap()
}

/// Every prefix, and every byte replaced by every other value.
fn damaged(bytes: &[u8], check: fn(&[u8])) {
    for end in 0..bytes.len() {
        check(&bytes[..end]);
    }
    let mut changed = bytes.to_vec();
    for position in 0..bytes.len() {
        for value in 0..=u8::MAX {
            changed[position] = value;
            check(&changed);
        }
        changed[position] = bytes[position];
    }
}

#[test]
fn the_seed_corpus_holds_the_committed_vectors() {
    for ((name, corpus), vector) in EVENT_CORPUS.iter().zip(vector_events()) {
        assert_eq!(*corpus, vector.as_slice(), "tests/fuzz/corpus/event/{name}");
    }
    let (name, corpus) = ENVELOPE_CORPUS[0];
    assert_eq!(
        corpus,
        vector_envelope(),
        "tests/fuzz/corpus/envelope/{name}"
    );
}

#[test]
fn damaged_vectors_pass_the_fuzz_checks() {
    for (_, bytes) in EVENT_CORPUS {
        fuzz_checks::event(bytes);
        damaged(bytes, fuzz_checks::event);
    }
    for (_, bytes) in ENVELOPE_CORPUS {
        fuzz_checks::envelope(bytes);
        damaged(bytes, fuzz_checks::envelope);
    }
}

/// Random bytes, and random events inside valid padding, so that they reach the decoders of the kinds.
#[test]
fn random_bytes_pass_the_fuzz_checks() {
    for_each_seed(2_000, |seed| {
        let mut random = Random::new(seed);
        let mut bytes = vec![0; usize::try_from(random.below(400)).unwrap()];
        random.fill(&mut bytes);
        fuzz_checks::envelope(&bytes);
        fuzz_checks::event(&bytes);
        let length = random.below(253);
        let mut padded = vec![0; 256];
        padded[..4].copy_from_slice(&u32::try_from(length).unwrap().to_be_bytes());
        let end = 4 + usize::try_from(length).unwrap();
        random.fill(&mut padded[4..end]);
        if end > KIND {
            // A known version, and mostly known kinds.
            padded[4] = 1;
            padded[KIND] = u8::try_from(random.below(20)).unwrap();
        }
        fuzz_checks::event(&padded);
    });
}
