// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0001.

use architecture_tests::adr::{Adr, cited_adrs, defines_test, parse_adr};
use architecture_tests::source::{files, read};
use std::path::Path;

fn adrs() -> Vec<Adr> {
    files("docs/adr", ".md")
        .iter()
        .filter_map(|(path, content)| {
            let name = Path::new(path).file_name()?.to_str()?;
            (name != "README.md").then(|| {
                parse_adr(name, content).unwrap_or_else(|error| panic!("ADR-0001: {error}"))
            })
        })
        .collect()
}

#[test]
fn accepted_adrs_name_their_tests() {
    let sources = files("tests", ".rs");
    for adr in adrs().iter().filter(|adr| adr.accepted && !adr.review_only) {
        assert!(!adr.tests.is_empty(), "ADR-0001: {} names no test", adr.id);
        for test in &adr.tests {
            assert!(
                sources
                    .iter()
                    .any(|(_, source)| defines_test(source, test) && source.contains(&adr.id)),
                "ADR-0001: {} names `{test}`, but no test file citing {} defines it",
                adr.id,
                adr.id
            );
        }
    }
}

#[test]
fn cited_adrs_exist() {
    let known: Vec<String> = adrs().into_iter().map(|adr| adr.id).collect();
    for (path, source) in files("tests/architecture/tests", ".rs") {
        for id in cited_adrs(&source) {
            assert!(known.contains(&id), "ADR-0001: {path} cites missing {id}");
        }
    }
}

#[test]
fn guardrails_list_every_accepted_adr() {
    let guardrails = read("docs/guardrails/README.md");
    let listed = cited_adrs(&guardrails);
    for adr in adrs().iter().filter(|adr| adr.accepted) {
        assert!(
            listed.contains(&adr.id),
            "ADR-0001: docs/guardrails/README.md does not list {}",
            adr.id
        );
    }
}
