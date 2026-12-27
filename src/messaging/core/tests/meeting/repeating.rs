// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How often someone looks at a public address where nothing is. See ADR-0038.

use crate::board::*;
use crate::people::*;

const DAY: u64 = 24 * 3_600_000;

/// Someone may ask a moment before the address is ready, or keep a wrong one for months.
#[test]
fn a_search_is_repeated_soon_and_then_ever_more_rarely() {
    let (_, _, public) = opened();
    let mut ben = Someone::new(BEN);
    ask_for(&mut ben, &public, "").unwrap();
    let mut empty = Board::default();
    let start = ben.now;
    let mut looks = Vec::new();
    while ben.now < start + DAY {
        ben.now += 1_000;
        if empty.is_asked_by(&mut ben) {
            looks.push(ben.now - start);
        }
    }
    assert!(looks[1] <= 4_000, "{}", looks[1]);
    assert!(looks.len() < 160, "{}", looks.len());
    let last = looks[looks.len() - 1] - looks[looks.len() - 2];
    assert!(last <= 601_000, "{last}");
}
