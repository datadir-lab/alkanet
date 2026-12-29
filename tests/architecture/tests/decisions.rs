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

fn adr_files() -> Vec<(String, String)> {
    files("docs/adr", ".md")
        .into_iter()
        .filter(|(path, _)| !path.ends_with("/README.md"))
        .collect()
}

#[test]
fn every_adr_has_a_valid_status_on_line_three() {
    for (path, content) in adr_files() {
        let status = content.lines().nth(2).unwrap_or_default();
        let status = status.strip_prefix("- **Status:** ").unwrap_or_default();
        let superseded = status
            .strip_prefix("Superseded by ")
            .is_some_and(|by| cited_adrs(by).len() == 1);
        assert!(
            ["Proposed", "Accepted"].contains(&status) || superseded,
            "ADR-0001: line 3 of {path} must be `- **Status:** Proposed`, `Accepted` or              `Superseded by ADR-NNNN`"
        );
    }
}

#[test]
fn the_index_lists_every_adr() {
    let index = read("docs/adr/README.md");
    for (path, _) in adr_files() {
        let name = path.rsplit('/').next().unwrap_or_default();
        assert!(
            index.contains(&format!("]({name})")),
            "ADR-0001: docs/adr/README.md does not list {name}"
        );
    }
}

#[test]
fn decision_tests_are_neither_empty_nor_ignored() {
    // Written in two parts, so that this file does not find itself.
    let ignore = concat!("#[ig", "nore");
    for (path, source) in &files("tests/architecture", ".rs") {
        let lines: Vec<&str> = source.lines().map(str::trim).collect();
        for window in lines.windows(3).filter(|window| window[0] == "#[test]") {
            assert!(
                !window[1].starts_with(ignore),
                "ADR-0001: {path} ignores a test"
            );
            let empty = window[1].ends_with("{}") || (window[1].ends_with('{') && window[2] == "}");
            assert!(!empty, "ADR-0001: {path} has an empty test: {}", window[1]);
        }
    }
}
