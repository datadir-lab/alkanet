// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Different messages to different people are noticed; lost ones are not a note (ADR-0056, T160).

use super::key;
use crate::{Diverged, History, Message, MessageId, Seen};
use alloc::vec::Vec;

fn message(author: u8, id: u8, seen: &[(u8, u8)], content: &[u8]) -> Message {
    Message {
        author: key(author),
        id: MessageId([id; 16]),
        seen: seen
            .iter()
            .map(|(member, last)| Seen {
                member: key(*member),
                last: MessageId([*last; 16]),
            })
            .collect::<Vec<_>>(),
        content: content.to_vec(),
    }
}

#[test]
fn different_messages_to_different_people_are_noticed() {
    let mut history = History::new();
    // Ana (1) saw her own 1 and Ben's (2) 5, then tells Ben one thing and Cai another.
    let to_ben = message(1, 10, &[(1, 1), (2, 5)], b"yes");
    let to_cai = message(1, 11, &[(2, 5), (1, 1)], b"no");
    assert_eq!(history.record(to_ben), None);
    let note = history.record(to_cai);
    assert_eq!(
        note,
        Some(Diverged {
            author: key(1),
            first: MessageId([10; 16]),
            second: MessageId([11; 16]),
        })
    );
    // The same id with other content is noticed too.
    let changed = message(1, 10, &[(1, 1), (2, 5)], b"maybe");
    assert!(history.record(changed).is_some());
}

#[test]
fn lost_messages_are_no_note() {
    let mut history = History::new();
    // Ana's 11 never arrived: 12 names it, and nothing conflicts.
    assert_eq!(history.record(message(1, 10, &[(1, 1)], b"a")), None);
    assert_eq!(history.record(message(1, 12, &[(1, 11)], b"c")), None);
    // The same message twice, and the same place from another author, are no note either.
    assert_eq!(history.record(message(1, 12, &[(1, 11)], b"c")), None);
    assert_eq!(history.record(message(2, 20, &[(1, 11)], b"d")), None);
}
