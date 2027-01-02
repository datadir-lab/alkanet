// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0063: secrets cannot be copied or printed.

use architecture_tests::boundary::missing_tests;
use architecture_tests::secret::{PUBLIC_KEYS, copyable_secrets};
use architecture_tests::source::{crates, files, read};

#[test]
fn secrets_cannot_be_copied_or_printed() {
    let crypto = crates()
        .into_iter()
        .filter(|(folder, _)| folder.starts_with("crypto/"));
    let mut checked = 0;
    for (folder, _) in crypto {
        for (path, source) in files(&format!("src/{folder}/src"), ".rs") {
            checked += 1;
            let found = copyable_secrets(&source);
            assert!(
                found.is_empty(),
                "ADR-0063: {path}: {found:?} must not derive `Clone`, `Copy` or `Debug`. Only these may: {PUBLIC_KEYS:?}"
            );
        }
    }
    assert!(checked > 0, "ADR-0063: found no source files in src/crypto");
}

#[test]
fn secret_types_are_tested() {
    let tests = files("src/crypto/core/tests", ".rs");
    let missing = missing_tests(&tests, &["secrets_show_none_of_their_bytes"]);
    assert!(
        missing.is_empty(),
        "ADR-0063: src/crypto/core/tests lacks {missing:?}"
    );
    for file in ["secret.rs", "requests.rs"] {
        let source = read(&format!("src/crypto/core/src/{file}"));
        let proofs = source.matches("```compile_fail").count();
        assert!(
            proofs >= 3,
            "ADR-0063: src/crypto/core/src/{file} must prove with `compile_fail` that its secret cannot be cloned, compared or printed"
        );
    }
}
