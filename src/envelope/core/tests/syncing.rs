// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Committed bytes of what own devices tell each other about chats (kinds 24 to 26), and the sizes they refuse.

use alkanet_envelope_core::{
    Between, Body, Event, EventId, FormatError, MAX_READ, MAX_VERSION, Setting,
};
use std::fmt::Write;

const AT: u64 = 0x0000_019B_5A2C_8D00;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("text grows");
        text
    })
}

fn event(between: Between) -> Event {
    Event {
        id: EventId([1; 16]),
        at: AT,
        lists: None,
        chain: None,
        body: Body::Between(Box::new(between)),
    }
}

/// Two messages read in the chat `[9; 33]`; private mode and the name "Ben" with their versions; the chat deleted
/// at 7.
const CHAT_STATE: [&str; 4] = [
    "0000006b01010101010101010101010101010101010000019b5a2c8d00180000000000000049\
     090909090909090909090909090909090909090909090909090909090909090909\
     00000000000000020202020202020202020202020202020203030303030303030303030303030303",
    "0000009801010101010101010101010101010101010000019b5a2c8d00190000000000000076\
     090909090909090909090909090909090909090909090909090909090909090909\
     01010204040404040404040404040404040404040404040404040404040404040404040400000000000000020505050505050505050505050505050505050505050505050505050505050505050000000000000001",
    "0000007501010101010101010101010101010101010000019b5a2c8d00190000000000000053\
     090909090909090909090909090909090909090909090909090909090909090909\
     020000000342656e010404040404040404040404040404040404040404040404040404040404040404040000000000000003",
    "0000004b01010101010101010101010101010101010000019b5a2c8d001a0000000000000029\
     090909090909090909090909090909090909090909090909090909090909090909\
     0000000000000007",
];

#[test]
fn chat_state_between_own_devices_keeps_its_bytes() {
    let events = [
        Between::Read {
            chat: [9; 33],
            ids: vec![EventId([2; 16]), EventId([3; 16])],
        },
        Between::Settings {
            chat: [9; 33],
            setting: Setting::Private(true),
            version: vec![([4; 33], 2), ([5; 33], 1)],
        },
        Between::Settings {
            chat: [9; 33],
            setting: Setting::Name("Ben".to_owned()),
            version: vec![([4; 33], 3)],
        },
        Between::Forgotten {
            chat: [9; 33],
            at: 7,
        },
    ];
    let mut found = Vec::new();
    for between in events {
        let event = event(between);
        let encoded = event.encode().unwrap();
        assert_eq!(Event::decode(&encoded), Ok(event));
        found.push(hex(&encoded).trim_end_matches('0').to_owned());
    }
    assert_eq!(found, CHAT_STATE);
}

#[test]
fn own_devices_refuse_hostile_sizes_of_chat_state() {
    let too_many_ids = Between::Read {
        chat: [9; 33],
        ids: vec![EventId([2; 16]); MAX_READ + 1],
    };
    let long_name = Between::Settings {
        chat: [9; 33],
        setting: Setting::Name("a".repeat(401)),
        version: Vec::new(),
    };
    let long_version = Between::Settings {
        chat: [9; 33],
        setting: Setting::Receipts(false),
        version: (0..=MAX_VERSION)
            .map(|device| ([u8::try_from(device).unwrap(); 33], 1))
            .collect(),
    };
    for between in [too_many_ids, long_name, long_version] {
        assert_eq!(event(between).encode(), Err(FormatError::TooLarge));
    }
    // From bytes too, where only the count says too much: 257 instead of 256.
    let most = Between::Read {
        chat: [9; 33],
        ids: vec![EventId([2; 16]); MAX_READ],
    };
    let mut encoded = event(most).encode().unwrap();
    let count = encoded
        .windows(8)
        .position(|it| it == 256u64.to_be_bytes())
        .unwrap();
    encoded[count + 7] = 1;
    assert!(Event::decode(&encoded).is_err());
}

#[test]
fn settings_have_one_form() {
    let unsorted = Between::Settings {
        chat: [9; 33],
        setting: Setting::Labels(1),
        version: vec![([5; 33], 1), ([4; 33], 1)],
    };
    assert_eq!(event(unsorted).encode(), Err(FormatError::Invalid));
}

#[test]
fn a_call_and_a_read_event_never_read_as_each_other() {
    let kind_of = |encoded: &[u8]| {
        let at = encoded.windows(8).position(|it| it == AT.to_be_bytes());
        encoded[at.expect("the time is there") + 8]
    };
    let read = event(Between::Read {
        chat: [9; 33],
        ids: vec![EventId([2; 16])],
    });
    let call = Event {
        body: Body::Call(vec![1, 2, 3]),
        ..read.clone()
    };
    let (read_bytes, call_bytes) = (read.encode().unwrap(), call.encode().unwrap());
    assert_eq!([kind_of(&call_bytes), kind_of(&read_bytes)], [23, 24]);
    assert_eq!(Event::decode(&read_bytes), Ok(read));
    assert_eq!(Event::decode(&call_bytes), Ok(call));
}
