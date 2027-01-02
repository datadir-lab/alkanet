// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pinned, muted, archived and starred. See ADR-0044.

use crate::people::{ANA, BEN, Someone, ana_and_ben};
use alkanet_messaging_core::{CommandError, Label, Standing};

const ALL: [Label; 4] = [Label::Pinned, Label::Muted, Label::Archived, Label::Unread];

fn has(someone: &Someone, label: Label) -> bool {
    someone.client.contacts()[&BEN].labels.has(label)
}

#[test]
fn nobody_is_told_how_we_keep_our_chats() {
    let (mut ana, _) = ana_and_ben();
    let id = ana.write(BEN, "hello").unwrap();
    ana.exchange(Vec::new());
    for label in ALL {
        ana.client.label(BEN, label, true).unwrap();
    }
    ana.client.star(BEN, id, true).unwrap();
    assert_eq!(ana.exchange(Vec::new()), []);
}

#[test]
fn labels_and_stars_are_saved_at_once() {
    let (mut ana, _) = ana_and_ben();
    let id = ana.write(BEN, "hello").unwrap();
    let mut disk = ana.client.everything().unwrap();
    ana.client.saved();
    for label in ALL {
        ana.client.label(BEN, label, true).unwrap();
    }
    ana.client.label(BEN, Label::Muted, false).unwrap();
    ana.client.star(BEN, id, true).unwrap();
    ana.client.changes().unwrap().apply(&mut disk);
    let expected = ana.client.everything().unwrap();
    assert_eq!(disk, expected);
    ana.restart(|_| ());
    assert_eq!(ALL.map(|label| has(&ana, label)), [true, false, true, true]);
    assert!(ana.client.contacts()[&BEN].messages[0].notes.is_starred);
}

/// Nobody loses a chat by updating.
#[test]
fn chats_from_before_there_were_labels_have_none() {
    let (mut ana, _) = ana_and_ben();
    ana.restart(|saved| {
        for (place, value) in saved {
            let is_contact = place.key[0] == 3;
            // The labels, the wishes, the pictures, nothing about device lists, no calls, nothing that own
            // devices share, and not which list of ours the contact named.
            let added = 1 + (1 + 1 + 8) + (1 + 8 + 8 + 1) + 32 + 1 + 41 + 16;
            value.truncate(value.len() - if is_contact { added } else { 0 });
        }
    });
    assert_eq!(ALL.map(|label| has(&ana, label)), [false; 4]);
}

#[test]
fn looking_at_a_chat_removes_only_the_mark_for_later() {
    let (mut ana, _) = ana_and_ben();
    for label in ALL {
        ana.client.label(BEN, label, true).unwrap();
    }
    ana.client.mark_read(BEN).unwrap();
    assert_eq!(ALL.map(|label| has(&ana, label)), [true, true, true, false]);
}

/// Otherwise someone could wait for an answer that never comes.
#[test]
fn a_request_cannot_be_put_away() {
    let (mut ana, mut ben) = (Someone::new(ANA), Someone::new(BEN));
    let invite = ana.invite();
    ben.accept(&invite).unwrap();
    let request = ben.exchange(Vec::new());
    ana.exchange(request);
    assert_eq!(ana.standing(BEN), Some(Standing::Requested));
    let archived = ana.client.label(BEN, Label::Archived, true);
    assert_eq!(archived, Err(CommandError::NotPossible));
}

/// Otherwise a star would keep what the author took back.
#[test]
fn a_star_does_not_keep_a_message() {
    let (mut ana, mut ben) = ana_and_ben();
    let id = ben.write(ANA, "a secret").unwrap();
    let sent = ben.exchange(Vec::new());
    ana.exchange(sent);
    ana.client.star(BEN, id, true).unwrap();
    ben.act(|client, moment| client.take_back(ANA, id, moment))
        .unwrap();
    let sent = ben.exchange(Vec::new());
    ana.exchange(sent);
    let message = &ana.client.contacts()[&BEN].messages[0];
    assert!(message.notes.is_gone && !message.notes.is_starred);
    assert_eq!(message.text, "");
    let starred = ana.client.star(BEN, id, true);
    assert_eq!(starred, Err(CommandError::NotPossible));
}
