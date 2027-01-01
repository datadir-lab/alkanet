// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Comparing codes, and everything that could make an impostor look checked. See ADR-0031.

use crate::people::*;
use alkanet_messaging_core::{Check, CommandError, Compared, SCAN_MARKER, Way, scan_text};

const TOGETHER: Check = Check {
    way: Way::Together,
    at: 7,
};
const CALL: Check = Check {
    way: Way::Call,
    at: 9,
};

/// Ana and Ben both met Eve, who told each of them that she is the other.
fn eve_in_between() -> (Someone, Someone, Someone) {
    let (mut ana, mut ben, mut eve) = (Someone::new(ANA), Someone::new(BEN), Someone::new(EVE));
    meet(&mut ana, &mut eve, ANA);
    meet(&mut eve, &mut ben, EVE);
    (ana, ben, eve)
}

fn code(someone: &Someone) -> String {
    someone.client.code().expect("it can be made")
}

#[test]
fn comparing_codes_tells_who_it_is_and_is_remembered() {
    let (mut ana, ben) = ana_and_ben();
    assert_eq!(ana.client.contacts()[&BEN].check, None, "nobody compared");
    let spaced: String = code(&ben).chars().flat_map(|digit| [digit, ' ']).collect();
    let compared = ana.client.compare(BEN, &spaced, TOGETHER);
    assert_eq!(compared, Ok(Compared::Same));
    ana.restart(|_| ());
    assert_eq!(ana.client.contacts()[&BEN].check, Some(TOGETHER));
}

#[test]
fn someone_in_between_is_found_by_comparing() {
    let (mut ana, mut ben, _) = eve_in_between();
    let (of_ana, of_ben) = (code(&ana), code(&ben));
    let compared = ana.client.compare(EVE, &of_ben, TOGETHER);
    assert_eq!(compared, Ok(Compared::Different));
    let compared = ben.client.compare(EVE, &of_ana, TOGETHER);
    assert_eq!(compared, Ok(Compared::Different));
    assert_eq!(ana.client.contacts()[&EVE].check, None);
}

/// This is how four of 18 people in a study were deceived.
#[test]
fn a_code_from_a_chat_proves_nothing() {
    let (mut ana, _, mut eve) = eve_in_between();
    let own = code(&eve);
    let (start, end) = own.split_at(own.len() / 10 * 5);
    for text in [&format!("My code (1): {start}"), &format!("2) {end} ok?")] {
        eve.write(ANA, text).unwrap();
    }
    ana.exchange(eve.exchange(Vec::new()));
    assert_eq!(ana.texts(EVE).len(), 2);
    let compared = ana.client.compare(EVE, &own, TOGETHER);
    assert_eq!(compared, Ok(Compared::FromChat));

    // Another chat is no better.
    let mut other = Someone::new(BEN);
    meet(&mut ana, &mut other, ANA);
    other.write(ANA, &code(&other)).unwrap();
    ana.exchange(other.exchange(Vec::new()));
    let compared = ana.client.compare(BEN, &code(&other), CALL);
    assert_eq!(compared, Ok(Compared::FromChat));
    assert!(
        ana.client
            .contacts()
            .values()
            .all(|one| one.check.is_none())
    );
}

#[test]
fn a_mistake_is_explained_and_never_counts() {
    let (mut ana, ben) = ana_and_ben();
    let (own, theirs) = (code(&ana), code(&ben));
    let cases = [
        ("", Compared::Incomplete),
        (&theirs[1..], Compared::Incomplete),
        (&format!("{theirs}0"), Compared::Incomplete),
        (&own, Compared::Own),
    ];
    for (entered, expected) in cases {
        assert_eq!(ana.client.compare(BEN, entered, CALL), Ok(expected));
    }
    let wrong = theirs.replacen(
        &theirs[..1],
        if theirs.starts_with('9') { "8" } else { "9" },
        1,
    );
    let compared = ana.client.compare(BEN, &wrong, CALL);
    assert_eq!(compared, Ok(Compared::Different));
    assert_eq!(ana.client.contacts()[&BEN].check, None);
}

#[test]
fn a_call_counts_less_and_does_not_replace_a_meeting() {
    let (mut ana, ben) = ana_and_ben();
    let theirs = code(&ben);
    for (check, kept) in [(CALL, CALL), (TOGETHER, TOGETHER), (CALL, TOGETHER)] {
        let compared = ana.client.compare(BEN, &theirs, check);
        assert_eq!(compared, Ok(Compared::Same));
        assert_eq!(ana.client.contacts()[&BEN].check, Some(kept));
    }
}

#[test]
fn a_stranger_cannot_be_checked() {
    let (mut ana, mut eve) = (Someone::new(ANA), Someone::new(EVE));
    eve.accept(&ana.invite()).unwrap();
    ana.exchange(eve.exchange(Vec::new()));
    let compared = ana.client.compare(EVE, &code(&eve), TOGETHER);
    assert_eq!(compared, Err(CommandError::Unconfirmed));
    let compared = ana.client.compare(BEN, "", TOGETHER);
    assert_eq!(compared, Err(CommandError::UnknownContact));
}

#[test]
fn a_scanned_code_counts_as_together() {
    let (mut ana, ben) = ana_and_ben();
    let ana_own = scan_text(&code(&ana));
    assert_eq!(
        ana.client.compare_scanned(BEN, &ana_own, 3),
        Ok(Compared::Own)
    );
    let theirs = scan_text(&code(&ben));
    assert_eq!(theirs, format!("{SCAN_MARKER}{}", code(&ben)));
    let compared = ana.client.compare_scanned(BEN, &theirs, 3);
    assert_eq!(compared, Ok(Compared::Same));
    let kept = Check {
        way: Way::Together,
        at: 3,
    };
    assert_eq!(ana.client.contacts()[&BEN].check, Some(kept));
    ana.restart(|_| ());
    assert_eq!(ana.client.contacts()[&BEN].check, Some(kept));
}

/// A web link, a Wi-Fi code or a newer version is no code, and never looks like someone in between.
#[test]
fn a_scan_that_is_no_code_of_ours_is_refused() {
    let (mut ana, ben) = ana_and_ben();
    let theirs = code(&ben);
    let wrong = theirs.replacen(
        &theirs[..1],
        if theirs.starts_with('9') { "8" } else { "9" },
        1,
    );
    let cases = [
        (theirs.clone(), Compared::NotACode),
        ("https://example.org/".to_owned(), Compared::NotACode),
        (
            "WIFI:S:home;T:WPA;P:secret;;".to_owned(),
            Compared::NotACode,
        ),
        (format!("ALKANET-CHECK-2:{theirs}"), Compared::NotACode),
        (format!("alkanet-check-1:{theirs}"), Compared::NotACode),
        (format!("{SCAN_MARKER}{theirs} Ben"), Compared::NotACode),
        (SCAN_MARKER.to_owned(), Compared::NotACode),
        (
            format!("{SCAN_MARKER}{}", &theirs[1..]),
            Compared::Incomplete,
        ),
        (scan_text(&wrong), Compared::Different),
    ];
    for (scanned, expected) in cases {
        assert_eq!(
            ana.client.compare_scanned(BEN, &scanned, 3),
            Ok(expected),
            "{scanned}"
        );
    }
    assert_eq!(ana.client.contacts()[&BEN].check, None);
}

#[test]
fn a_scanned_code_from_a_chat_proves_nothing() {
    let (mut ana, mut ben) = ana_and_ben();
    ben.write(ANA, &code(&ben)).unwrap();
    ana.exchange(ben.exchange(Vec::new()));
    let compared = ana.client.compare_scanned(BEN, &scan_text(&code(&ben)), 3);
    assert_eq!(compared, Ok(Compared::FromChat));
    assert_eq!(ana.client.contacts()[&BEN].check, None);
    let compared = ana.client.compare_scanned(EVE, &scan_text(&code(&ben)), 3);
    assert_eq!(compared, Err(CommandError::UnknownContact));
}
