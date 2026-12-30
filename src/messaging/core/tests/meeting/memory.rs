// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Only what describes a picture or a recording is in memory. Its pieces are read from the store when they are
//! needed. See ADR-0054.

use crate::people::{ANA, BEN, Someone, ana_and_ben};
use crate::plain::Plain;
use alkanet_envelope_core::{EventId, MAX_PIECE, Media};
use alkanet_messaging_core::{Attachment, Changes, Client, NotSaved, Place, Records, Store};

/// A photo as large as they get.
const PHOTO: usize = 960_000;

/// Counts what is read.
struct Counting {
    records: Records,
    reads: usize,
}

impl Store for Counting {
    fn save(&mut self, changes: &Changes) -> Result<(), NotSaved> {
        self.records.save(changes)
    }

    fn read(&mut self, place: &Place) -> Result<Option<Vec<u8>>, NotSaved> {
        self.reads += 1;
        self.records.read(place)
    }
}

fn photo(number: usize) -> Vec<u8> {
    (0..PHOTO)
        .map(|at| u8::try_from((at + number) % 251).expect("it is small"))
        .collect()
}

/// Ana sends Ben photos, a few at a time. Returns them in order.
fn photos(ana: &mut Someone, ben: &mut Someone, count: usize) -> Vec<EventId> {
    let mut sent = Vec::new();
    for batch in 0..count.div_ceil(10) {
        for number in batch * 10..count.min(batch * 10 + 10) {
            let id = ana
                .act(|client, moment| client.attach(BEN, Media::Picture, &photo(number), moment));
            sent.push(id.expect("it is small enough"));
        }
        // A few rounds, because not everything travels at once.
        let mut events = ana.exchange(Vec::new());
        while !events.is_empty() {
            let answers = ben.exchange(events);
            events = ana.exchange(answers);
        }
        ana.client.saved();
        ben.keep_pieces();
        ben.client.saved();
    }
    sent
}

#[test]
fn a_restored_client_holds_no_bytes_of_its_pictures() {
    let (mut ana, mut ben) = ana_and_ben();
    let sent = photos(&mut ana, &mut ben, 300);
    let mut records = ben.client.everything().expect("it can be saved");
    records.extend(ben.pieces.clone());
    assert_eq!(ben.pieces.len(), 300 * PHOTO.div_ceil(MAX_PIECE));
    let mut store = Counting { records, reads: 0 };
    let restored = ben.act(|_, moment| Client::<Plain>::restore(&store.records, moment));
    let mut client = restored.expect("nothing is damaged").expect("not empty");
    assert_eq!(
        client.unsaved_bytes(),
        0,
        "ADR-0054: no piece is in memory after a start"
    );
    client.saved();
    assert_eq!(client.unsaved_bytes(), 0);
    let messages = &client.contacts()[&ANA].messages;
    assert!(messages.iter().all(|message| {
        message
            .attachment
            .as_ref()
            .is_some_and(Attachment::is_whole)
    }));
    assert_eq!(store.reads, 0, "nothing is read before it is shown");
    let reading = client.reading(ANA, sent[299]).expect("it is whole");
    assert_eq!(reading.join(&mut store), Ok(Some(photo(299))));
    assert_eq!(
        store.reads,
        PHOTO.div_ceil(MAX_PIECE),
        "only its own pieces are read"
    );
}

#[test]
fn new_pieces_stay_in_memory_until_they_are_saved() {
    let (mut ana, mut ben) = ana_and_ben();
    let picture = vec![9; MAX_PIECE + 7];
    let id = ana.act(|client, moment| client.attach(BEN, Media::Picture, &picture, moment));
    let id = id.expect("it is small enough");
    ben.exchange(ana.exchange(Vec::new()));
    let changes = ben.client.changes().expect("it can be saved");
    let pieces: Vec<_> = changes
        .records
        .iter()
        .filter(|(place, _)| place.is_piece())
        .collect();
    assert_eq!(pieces.len(), 2);
    assert!(pieces.iter().all(|(_, value)| value.is_some()));
    assert_eq!(ben.client.unsaved_bytes(), picture.len());
    let mut store = Records::new();
    store.save(&changes).expect("memory keeps it");
    ben.client.saved();
    assert_eq!(
        ben.client.unsaved_bytes(),
        0,
        "ADR-0054: saved pieces leave memory"
    );
    let reading = ben.client.reading(ANA, id).expect("it is whole");
    assert_eq!(reading.join(&mut store), Ok(Some(picture)));
    assert_eq!(
        reading.join(&mut Records::new()),
        Ok(None),
        "a store without it has nothing"
    );
}

#[test]
fn a_forgotten_chat_cannot_be_read() {
    let (mut ana, mut ben) = ana_and_ben();
    let id = ana.act(|client, moment| client.attach(BEN, Media::Picture, &[3; 9], moment));
    ben.exchange(ana.exchange(Vec::new()));
    let mut store = Records::new();
    store
        .save(&ben.client.changes().expect("it can be saved"))
        .expect("memory keeps it");
    ben.client.saved();
    let reading = ben
        .client
        .reading(ANA, id.expect("it was sent"))
        .expect("it is whole");
    ben.client.forget(ANA).expect("Ana is a contact");
    store
        .save(&ben.client.changes().expect("it can be saved"))
        .expect("memory keeps it");
    assert_eq!(reading.join(&mut store), Ok(None));
}
