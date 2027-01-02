// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0011, ADR-0012, ADR-0013, ADR-0014, ADR-0016, ADR-0018, ADR-0021,
//! ADR-0024, ADR-0025, ADR-0026, ADR-0027, ADR-0028,
//! ADR-0030, ADR-0031 and ADR-0032.

use architecture_tests::boundary::{
    is_carrier, is_cryptographic, is_no_std, keeps_messages_sealed, missing_tests, restores_std,
    touches_files,
};
use architecture_tests::slice::{dependencies, expected_name, internal_dependencies, place};
use architecture_tests::source::{crates, files, read};

#[test]
fn core_is_built_without_the_standard_library() {
    for (folder, _) in crates() {
        if !folder.ends_with("/core") {
            continue;
        }
        let root_file = read(&format!("src/{folder}/src/lib.rs"));
        assert!(
            is_no_std(&root_file),
            "ADR-0011: src/{folder}/src/lib.rs needs `#![no_std]`"
        );
        for (path, source) in files(&format!("src/{folder}/src"), ".rs") {
            assert!(!restores_std(&source), "ADR-0011: {path} brings back `std`");
        }
    }
}

#[test]
fn carriers_cannot_reach_readable_messages() {
    let crates = crates();
    let folder_of = |name: &str| {
        let found = crates
            .iter()
            .find(|(folder, _)| expected_name(folder) == name);
        found.map(|(folder, _)| folder)
    };
    for (folder, manifest) in &crates {
        let from = place(folder).expect("ADR-0006 checks places");
        for dependency in internal_dependencies(manifest) {
            let to = folder_of(&dependency).and_then(|folder| place(folder).ok());
            assert!(
                to.is_some_and(|to| keeps_messages_sealed(&from, &to)),
                "ADR-0012: src/{folder} must not depend on {dependency}"
            );
        }
    }
}

#[test]
fn waiting_is_tested_once_routes_exist() {
    if !crates().iter().any(|(folder, _)| folder == "routes/core") {
        return;
    }
    let required = [
        "a_message_waits_when_no_allowed_route_works",
        "a_waiting_message_keeps_its_protection",
    ];
    let missing = missing_tests(&files("src/routes/core", ".rs"), &required);
    assert!(
        missing.is_empty(),
        "ADR-0013: src/routes/core lacks {missing:?}"
    );
}

#[test]
fn attacks_on_account_signatures_are_tested() {
    let required = [
        "both_signatures_must_be_valid",
        "a_thief_cannot_bring_their_own_keys",
        "weak_keys_and_second_forms_are_refused",
        "other_implementations_agree",
    ];
    let missing = missing_tests(&files("src/crypto/adapters/signal", ".rs"), &required);
    assert!(
        missing.is_empty(),
        "ADR-0024: src/crypto/adapters/signal lacks {missing:?}"
    );
}

#[test]
fn attacks_on_meeting_someone_are_tested() {
    let required = [
        "someone_in_between_is_noticed_even_if_curve25519_is_broken",
        "another_account_than_the_invited_one_is_refused",
        "an_invite_does_not_exchange_the_account_of_a_contact",
        "a_contradiction_blocks_the_chat_until_it_is_deleted",
    ];
    let missing = missing_tests(&files("src/messaging/core", ".rs"), &required);
    assert!(
        missing.is_empty(),
        "ADR-0025: src/messaging/core lacks {missing:?}"
    );
}

#[test]
fn attacks_by_strangers_are_tested() {
    let required = [
        "nobody_becomes_a_contact_before_we_agree",
        "a_stranger_gets_no_answer_whatever_they_send",
        "after_a_request_the_mailbox_is_not_visited_until_we_agree",
        "a_declined_person_is_not_told_and_cannot_try_again",
        "names_are_told_only_if_we_say_so",
        "a_new_name_changes_neither_our_name_for_someone_nor_trust",
    ];
    let missing = missing_tests(&files("src/messaging/core", ".rs"), &required);
    assert!(
        missing.is_empty(),
        "ADR-0030: src/messaging/core lacks {missing:?}"
    );
}

#[test]
fn attacks_on_checking_someone_are_tested() {
    let required = [
        "someone_in_between_is_found_by_comparing",
        "a_code_from_a_chat_proves_nothing",
        "a_call_counts_less_and_does_not_replace_a_meeting",
        "a_stranger_cannot_be_checked",
        "a_scanned_code_counts_as_together",
        "a_scan_that_is_no_code_of_ours_is_refused",
        "a_scanned_code_from_a_chat_proves_nothing",
    ];
    let missing = missing_tests(&files("src/messaging/core", ".rs"), &required);
    assert!(
        missing.is_empty(),
        "ADR-0031: src/messaging/core lacks {missing:?}"
    );
}

#[test]
fn attacks_with_receipts_are_tested() {
    let required = [
        "receipts_wait_and_come_together",
        "receipts_come_at_irregular_times",
        "without_receipts_nothing_is_told_not_even_later",
        "an_invite_is_looked_into_only_until_the_first_message",
    ];
    let missing = missing_tests(&files("src/messaging/core", ".rs"), &required);
    assert!(
        missing.is_empty(),
        "ADR-0032: src/messaging/core lacks {missing:?}"
    );
}

#[test]
fn attacks_on_the_tor_route_are_tested() {
    let sources = [files("src/routes", ".rs"), files("tests/e2e/tests", ".rs")].concat();
    let required = [
        "nothing_connects_directly_and_messages_wait_for_tor",
        "an_onion_address_is_never_used_directly",
        "only_onion_services_are_reached",
        "whatever_is_not_tor_is_refused_before_it_learns_the_relay",
    ];
    let missing = missing_tests(&sources, &required);
    assert!(missing.is_empty(), "ADR-0026: {missing:?} are missing");
}

#[test]
fn attacks_on_the_way_to_a_relay_are_tested() {
    let folders = ["src/crypto/adapters/signal", "src/routes/core", "tests/e2e"];
    let sources = folders.map(|folder| files(folder, ".rs")).concat();
    let required = [
        "nobody_on_the_way_can_read_or_change_a_request",
        "an_answer_cannot_be_forged_or_used_for_another_request",
        "someone_on_the_way_to_a_relay_sees_no_mailbox",
        "repeated_requests_do_not_delete_new_messages",
        "a_relay_without_a_whole_key_is_not_used",
    ];
    let missing = missing_tests(&sources, &required);
    assert!(missing.is_empty(), "ADR-0027: {missing:?} are missing");
}

/// These are listed in a table instead of being marked as tests.
#[test]
fn private_mode_is_tested_with_the_real_tor() {
    let list = read("tests/tor/tests/network/main.rs");
    for test in [
        "two_people_talk_and_each_mailbox_has_its_own_circuit",
        "messages_wait_while_tor_is_off",
        "tor_keeps_lanes_apart",
        "tor_refuses_everything_but_onion_services",
        "tor_stops_when_its_owner_is_killed",
        "nothing_left_this_computer",
    ] {
        assert!(
            list.contains(&format!("::{test})")),
            "ADR-0028: {test} is missing"
        );
    }
    let settings = read("tests/tor/src/config.rs");
    assert!(
        settings.contains("OutboundBindAddress 127.0.0.1"),
        "ADR-0028: connections could leave"
    );
}

#[test]
fn bridges_are_not_transports() {
    for (folder, _) in crates() {
        let place = place(&folder).expect("ADR-0006 checks places");
        assert!(
            !(is_carrier(&place) && folder.contains("bridge")),
            "ADR-0014: src/{folder} mixes a bridge with what only carries messages"
        );
    }
}

#[test]
fn only_the_crypto_slice_uses_cryptographic_crates() {
    for (folder, manifest) in crates() {
        let place = place(&folder).expect("ADR-0006 checks places");
        for dependency in dependencies(&manifest) {
            assert!(
                place.slice == "crypto" || !is_cryptographic(&dependency),
                "ADR-0016: src/{folder} must use `src/crypto` instead of {dependency}"
            );
        }
    }
}

#[test]
fn only_the_disk_adapter_touches_files() {
    for (folder, _) in crates() {
        if folder == "messaging/adapters/disk" {
            continue;
        }
        for (path, source) in files(&format!("src/{folder}/src"), ".rs") {
            assert!(
                !touches_files(&source),
                "ADR-0021: {path} must save through `src/messaging/adapters/disk`, which seals everything"
            );
        }
    }
}

#[test]
fn rune_stays_in_screens() {
    for (folder, manifest) in crates() {
        let place = place(&folder).expect("ADR-0006 checks places");
        let may_draw = place.slice == "apps" || place.part == "ui";
        for dependency in dependencies(&manifest) {
            assert!(
                may_draw || !(dependency == "rune" || dependency.starts_with("rune-")),
                "ADR-0018: src/{folder} must not depend on {dependency}. Move what draws to a `ui` part"
            );
        }
    }
}

#[test]
fn rune_is_built_without_extras() {
    let manifest = read("Cargo.toml");
    let (_, rune) = manifest
        .split_once("[workspace.dependencies.rune]")
        .expect("ADR-0018: the root Cargo.toml has a section for Rune");
    let rune = rune.split("\n[").next().unwrap_or_default();
    for part in ["rev = \"", "default-features = false"] {
        assert!(rune.contains(part), "ADR-0018: Rune is missing `{part}`");
    }
    for extra in ["devtools", "tooling", "hot", "web-browser", "default"] {
        let listed = format!("\"{extra}\"");
        assert!(!rune.contains(&listed), "ADR-0018: remove {listed}");
    }
    let phones = read("tests/devices/android/Cargo.toml");
    let programs = crates()
        .into_iter()
        .map(|(folder, manifest)| (format!("src/{folder}"), manifest));
    for (folder, manifest) in programs.chain([("tests/devices/android".to_owned(), phones)]) {
        for extra in ["devtools", "tooling", "hot", "web-browser", "default"] {
            let named = manifest.contains(&format!("features = [\"{extra}\""))
                || manifest.contains(&format!("\n    \"{extra}\","));
            assert!(
                !named,
                "ADR-0018: {folder} must not turn on the Rune feature {extra}"
            );
        }
    }
    for (folder, manifest) in crates() {
        let on_by_default = manifest.lines().any(|line| line.starts_with("default = ["));
        assert!(
            !(dependencies(&manifest).contains(&"rune".to_owned()) && on_by_default),
            "ADR-0018: src/{folder} must keep developer tools optional, so it has no default features"
        );
    }
}
