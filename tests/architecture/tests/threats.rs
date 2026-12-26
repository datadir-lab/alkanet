// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0023.

use architecture_tests::adr::defines_test;
use architecture_tests::source::{files, read};
use architecture_tests::threat::{State, Threat, parse};
use std::collections::BTreeSet;

fn threats() -> Vec<Threat> {
    let threats = parse(&read("docs/threats/README.md"));
    threats.unwrap_or_else(|error| panic!("ADR-0023: docs/threats/README.md: {error}"))
}

#[test]
fn every_threat_is_tested_planned_or_admitted() {
    let sources = [files("src", ".rs"), files("tests", ".rs")].concat();
    let threats = threats();
    assert!(!threats.is_empty(), "ADR-0023: the threat tables are empty");
    for Threat { id, state } in threats {
        let State::Tested(tests) = state else {
            continue;
        };
        for test in tests {
            assert!(
                sources
                    .iter()
                    .any(|(_, source)| defines_test(source, &test)),
                "ADR-0023: {id} names `{test}`, which does not exist. Write it, or call the threat planned"
            );
        }
    }
}

#[test]
fn threats_have_their_own_ids() {
    let mut seen = BTreeSet::new();
    for Threat { id, .. } in threats() {
        assert!(seen.insert(id.clone()), "ADR-0023: {id} is used twice");
    }
}
