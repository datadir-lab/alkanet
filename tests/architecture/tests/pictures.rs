// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0041, ADR-0055, ADR-0061 and ADR-0058.

use architecture_tests::boundary::missing_tests;
use architecture_tests::slice::internal_dependencies;
use architecture_tests::source::{crates, files, read};
use architecture_tests::unchecked::{KEYWORD, unexplained, uses};

/// The only crate with code that the compiler does not check.
const CAGE: &str = "src/pictures/adapters/cage";

/// The only file that may decode a picture.
const DECODING: &str = "src/apps/desktop/src/decoding.rs";

#[test]
fn dangerous_pictures_stay_outside() {
    for (path, source) in files("src", ".rs") {
        let decodes = ["rune_jpeg", "rune_codecs", "ImageCache", "rune_webp"]
            .iter()
            .any(|decoder| source.contains(decoder));
        let is_test = path.contains("/tests/");
        assert!(
            !decodes || is_test || path == DECODING,
            "ADR-0041: {path} must ask `alkanet-pictures-helper` instead of decoding"
        );
        assert!(
            !source.contains("decoding::run") || is_test || path == "src/apps/desktop/src/main.rs",
            "ADR-0041: {path} would decode next to the keys"
        );
    }
    let manifest = read("Cargo.toml");
    let (_, rune) = manifest
        .split_once("[workspace.dependencies.rune]")
        .expect("ADR-0018 requires a section for Rune");
    let rune = rune.split("\n[").next().unwrap_or_default();
    for kind in [
        "jpeg", "png", "webp", "gif", "svg", "bmp", "ico", "avif", "heif", "jxl",
    ] {
        assert!(
            !rune.contains(&format!("\"{kind}\"")),
            "ADR-0041: with `{kind}`, Rune decodes pictures inside the app"
        );
    }
}

#[test]
fn attacks_with_pictures_are_tested() {
    let sources = [
        files("src/pictures", ".rs"),
        files("src/apps/desktop/tests/pictures", ".rs"),
    ];
    let required = [
        "nothing_hidden_in_a_photo_is_sent",
        "only_pictures_like_ours_are_decoded",
        "a_picture_that_claims_to_be_huge_is_refused",
        "damaged_pictures_do_not_stop_the_program",
        "a_program_that_never_answers_is_stopped",
        "a_program_cannot_fill_our_memory",
        "a_program_that_crashes_gives_no_picture",
        "the_program_learns_nothing_from_the_surroundings",
        "a_dishonest_answer_is_refused",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0041: {missing:?} are missing");
}

#[test]
fn the_decoder_is_locked_in_on_linux() {
    let sources = [
        files("src/pictures/adapters/helper", ".rs"),
        files("src/apps/desktop/tests/pictures", ".rs"),
    ];
    let required = [
        "a_program_that_was_taken_over_cannot_get_out",
        "a_program_that_cannot_lock_itself_in_decodes_nothing",
        "a_locked_in_program_still_runs",
        "the_largest_phone_photo_is_cleaned_inside_the_lock",
        "a_program_started_to_show_cleans_nothing",
        "the_program_starts_with_little_memory",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0055: {missing:?} are missing");
    let main = read("src/apps/desktop/src/main.rs");
    let locks = main.find("locked_or_refused(kind, ");
    let decodes = main.find("decoding::run_only(kind, ");
    assert!(
        locks
            .zip(decodes)
            .is_some_and(|(locks, decodes)| locks < decodes),
        "ADR-0055: the program must lock itself in before it reads a picture"
    );
    let linux = read("src/pictures/adapters/helper/src/linux.rs");
    let steps = [
        "limit_memory(most)?;",
        "set_no_new_privs(true)?;",
        "forbid_files_and_network();",
        "allow_only_decoding()",
    ];
    let places: Vec<_> = steps.iter().map(|step| linux.find(step)).collect();
    assert!(
        places.iter().all(Option::is_some) && places.is_sorted(),
        "ADR-0055: the lock goes memory, no new rights, Landlock, seccomp"
    );
    assert!(
        linux.contains("SeccompAction::KillProcess") && linux.contains("apply_filter_all_threads"),
        "ADR-0055: any other system call stops every thread"
    );
}

#[test]
fn the_decoder_is_locked_in_on_windows() {
    for (path, source) in files(".", ".rs") {
        let caged = path.starts_with(&format!("{CAGE}/"));
        assert!(
            caged || !uses(&source),
            "ADR-0061: {path} uses `{KEYWORD}`, which only {CAGE} may"
        );
        let lines = unexplained(&source);
        assert!(
            lines.is_empty(),
            "ADR-0061: {path} lines {lines:?} need a `// SAFETY:` comment directly above, and an `allow` with a \
             reason above that"
        );
    }
    let spawn = read(&format!("{CAGE}/src/windows/spawn.rs"));
    for attribute in [
        "JOB_LIST",
        "SECURITY_CAPABILITIES",
        "HANDLE_LIST",
        "CHILD_PROCESS_POLICY",
    ] {
        assert!(
            spawn.contains(&format!(
                "attributes.set(PROC_THREAD_ATTRIBUTE_{attribute}, "
            )),
            "ADR-0061: the program must be created with `{attribute}`"
        );
    }
    let job = read(&format!("{CAGE}/src/windows/job.rs"));
    for limit in [
        "PROCESS_MEMORY",
        "ACTIVE_PROCESS",
        "KILL_ON_JOB_CLOSE",
        "DIE_ON_UNHANDLED_EXCEPTION",
    ] {
        assert!(
            job.contains(&format!("| JOB_OBJECT_LIMIT_{limit}"))
                || job.contains(&format!("= JOB_OBJECT_LIMIT_{limit}")),
            "ADR-0061: the job must set `{limit}`"
        );
    }
    assert!(
        job.contains("LimitFlags = LIMITS;") && !job.contains("BREAKAWAY"),
        "ADR-0061: the job sets its limits, and never lets the program break away"
    );
    let lock = read("src/pictures/adapters/helper/src/locked.rs");
    assert!(
        lock.contains("return alkanet_pictures_cage::check(kind.limit());"),
        "ADR-0061: on Windows the program must check its lock before it reads a picture"
    );
}

#[test]
fn the_cage_keeps_every_lint() {
    let manifest = read(&format!("{CAGE}/Cargo.toml"));
    let workspace = read("Cargo.toml");
    let (_, lints) = workspace
        .split_once("[workspace.lints.clippy]")
        .expect("ADR-0007: the workspace has lints");
    let lints = lints.split("\n\n").next().unwrap_or_default();
    for lint in lints.lines().filter(|line| !line.is_empty()) {
        assert!(
            manifest.contains(lint),
            "ADR-0061: the cage lacks the lint `{lint}`"
        );
    }
    for lint in [
        "unsafe_code = \"deny\"",
        "undocumented_unsafe_blocks = \"deny\"",
        "license.workspace = true",
    ] {
        assert!(manifest.contains(lint), "ADR-0061: the cage lacks `{lint}`");
    }
    for (folder, manifest) in crates() {
        let uses_cage = internal_dependencies(&manifest).contains(&"alkanet-pictures-cage".into());
        assert!(
            !uses_cage || folder == "pictures/adapters/helper",
            "ADR-0061: only the helper may start the cage, not src/{folder}"
        );
    }
}

#[test]
fn the_decoder_is_locked_in_on_macos() {
    let sources = [
        files("src/pictures/adapters/helper", ".rs"),
        files("src/apps/desktop/tests/pictures", ".rs"),
    ];
    let required = [
        "a_program_that_was_taken_over_cannot_get_out",
        "a_program_that_cannot_lock_itself_in_decodes_nothing",
        "a_locked_in_program_still_runs",
        "a_program_that_takes_too_much_memory_is_stopped",
        "the_largest_phone_photo_is_cleaned_inside_the_lock",
        "a_program_started_to_show_cleans_nothing",
    ];
    let missing = missing_tests(&sources.concat(), &required);
    assert!(missing.is_empty(), "ADR-0058: {missing:?} are missing");
    let escapes = read("src/pictures/adapters/helper/tests/locked_in.rs");
    assert!(
        escapes.contains(r#"#![cfg(any(target_os = "linux", target_os = "macos", windows))]"#),
        "ADR-0058: the escape test must run on macOS"
    );
    let helper = read("src/pictures/adapters/helper/src/lib.rs");
    assert!(
        helper.contains("start(&self.program, &self.arguments, kind)")
            && read("src/pictures/adapters/helper/src/running.rs")
                .contains("crate::macos::sandboxed(program)?"),
        "ADR-0058: the app must start the program as the tests do"
    );
    let rules = read("src/pictures/adapters/helper/src/macos.sb");
    assert!(
        rules.starts_with("(version 1)\n(deny default)\n"),
        "ADR-0058: the sandbox must deny everything it does not allow"
    );
    for forbidden in [
        "(import",
        "network",
        "mach-lookup",
        "process-fork",
        "file-write",
        "ipc-posix-shm",
    ] {
        assert!(
            !rules.contains(forbidden),
            "ADR-0058: the sandbox must not contain `{forbidden}`"
        );
    }
}
