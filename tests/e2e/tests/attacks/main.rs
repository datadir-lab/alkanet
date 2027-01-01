// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The attacks of `src/identity/core/tests/attacks`, with real signatures instead of pretended ones.

#[path = "../../../../src/identity/core/tests/attacks/devices.rs"]
mod devices;
mod keys;
#[path = "../../../../src/identity/core/tests/attacks/lists.rs"]
mod lists;
#[path = "../../../../src/identity/core/tests/attacks/meeting.rs"]
mod meeting;
#[path = "../../../../src/identity/core/tests/attacks/people.rs"]
mod people;
mod phrase;
#[path = "../../../../src/identity/core/tests/attacks/random.rs"]
mod random;
#[path = "../../../../src/identity/core/tests/attacks/recovery.rs"]
mod recovery;
