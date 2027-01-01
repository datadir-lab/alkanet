// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Gives untrusted bytes to `Envelope::decode`. Run with `cargo xtask fuzz envelope`.

#![no_main]

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| fuzz_checks::envelope(bytes));
