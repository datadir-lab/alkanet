// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! An update ends after a day on every device, whatever its author's clock says. See ADR-0056.

use super::{DAY, deliver, four, posted, shown, written_at};
use crate::people::{ANA, BEN};

/// A false time of writing in the future does not keep it longer.
#[test]
fn it_ends_a_day_after_it_arrived_even_if_the_author_says_later() {
    let [mut ana, mut ben, ..] = four();
    posted(&mut ana);
    let sent = ana.exchange(Vec::new());
    let later = written_at(&sent[0], ana.now + 30 * DAY);
    ben.exchange(vec![later]);
    assert_eq!(shown(&ben).len(), 1);
    ben.now += DAY;
    assert_eq!(shown(&ben), []);
}

#[test]
fn it_ends_a_day_after_it_was_written_even_if_it_arrived_later() {
    let [mut ana, mut ben, ..] = four();
    posted(&mut ana);
    let sent = ana.exchange(Vec::new());
    let written = ben.now;
    ben.exchange(vec![written_at(&sent[0], written)]);
    let ends_at = shown(&ben)[0].ends_at;
    assert_eq!(ends_at, written + DAY);
}

/// One that arrives after its day is never shown. Its place stays, so the same one cannot come again.
#[test]
fn one_that_arrives_too_late_is_never_shown_and_cannot_come_again() {
    let [mut ana, mut ben, ..] = four();
    posted(&mut ana);
    let sent = ana.exchange(Vec::new());
    ben.now += 2 * DAY;
    let old = written_at(&sent[0], 1);
    ben.exchange(vec![old.clone()]);
    assert_eq!(shown(&ben), []);
    let chat = &ben.client.contacts()[&ANA];
    assert!(
        chat.messages
            .iter()
            .all(|one| one.text.is_empty() && one.at == 0)
    );
    ben.exchange(vec![written_at(&sent[0], ben.now)]);
    assert_eq!(shown(&ben), [], "the same ID again");
}

/// Text, pieces, the time of writing and the copies in memory go. Only an empty place stays.
#[test]
fn erasing_leaves_nothing_on_the_disk_or_in_memory() {
    let [mut ana, mut ben, mut eve, mut dan] = four();
    posted(&mut ana);
    let picture = ana.act(|client, moment| client.post_picture(&[77; 9], moment));
    picture.unwrap();
    deliver(&mut ana, &mut [&mut ben, &mut eve, &mut dan]);
    assert_eq!((shown(&ana).len(), shown(&ben).len()), (2, 2));
    for (who, with) in [(&mut ana, BEN), (&mut ben, ANA)] {
        let mut disk = who.client.everything().unwrap();
        who.client.saved();
        who.now += DAY;
        assert_eq!(shown(who), [], "not even before it is erased");
        who.exchange(Vec::new());
        who.client.changes().unwrap().apply(&mut disk);
        let holds = |what: &[u8]| {
            disk.values()
                .any(|one| one.windows(what.len()).any(|part| part == what))
        };
        assert!(!holds(b"tomatoes") && !holds(&[77; 9]));
        let chat = &who.client.contacts()[&with];
        assert!(
            chat.messages
                .iter()
                .all(|one| one.at == 0 && one.text.is_empty())
        );
        assert!(chat.messages.iter().all(|one| one.attachment.is_none()));
    }
}

/// A device that was off erases at the next start, before anything is shown.
#[test]
fn a_device_that_was_off_erases_when_it_starts() {
    let [mut ana, mut ben, mut eve, mut dan] = four();
    posted(&mut ana);
    deliver(&mut ana, &mut [&mut ben, &mut eve, &mut dan]);
    ben.now += DAY;
    ben.restart(|_| ());
    assert_eq!(shown(&ben), []);
    let chat = &ben.client.contacts()[&ANA];
    assert!(
        chat.messages
            .iter()
            .all(|one| one.text.is_empty() && one.at == 0)
    );
    assert!(
        !ben.client.changes().unwrap().is_empty(),
        "the erasing is saved"
    );
}

/// What was not sent within the day is not sent any more.
#[test]
fn the_authors_copies_end_after_a_day_and_are_not_sent_later() {
    let [mut ana, ..] = four();
    posted(&mut ana);
    assert_eq!(shown(&ana).len(), 1);
    ana.now += DAY;
    assert_eq!(ana.exchange(Vec::new()), []);
    assert_eq!(shown(&ana), []);
}
