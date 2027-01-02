// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How often account keys signed in this test.

thread_local! {
    static SIGNED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub fn count() {
    SIGNED.with(|signed| signed.set(signed.get() + 1));
}

/// How many statements account keys signed in this test so far.
#[allow(dead_code, reason = "only some test programs count signatures")]
pub fn account_signatures() -> usize {
    SIGNED.with(std::cell::Cell::get)
}
