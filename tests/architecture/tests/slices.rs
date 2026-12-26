// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0006.

use architecture_tests::slice::{
    Place, expected_name, internal_dependencies, may_depend, package_name, place,
};
use architecture_tests::source::{read, root};
use architecture_tests::{readme, source};
use std::collections::BTreeMap;

/// Folders below `src/` that contain a crate, with their manifests.
fn crates() -> Vec<(String, String)> {
    let src = root().join("src");
    if !src.exists() {
        return Vec::new();
    }
    source::files("src", "Cargo.toml")
        .into_iter()
        .map(|(path, manifest)| {
            let folder = path
                .trim_start_matches("src/")
                .trim_end_matches("/Cargo.toml");
            (folder.to_owned(), manifest)
        })
        .collect()
}

#[test]
fn slices_follow_the_dependency_rules() {
    let mut places: BTreeMap<String, Place> = BTreeMap::new();
    let crates = crates();
    for (folder, manifest) in &crates {
        let place = place(folder).unwrap_or_else(|error| panic!("ADR-0006: {error}"));
        let name = expected_name(folder);
        assert_eq!(
            package_name(manifest),
            Some(name.as_str()),
            "ADR-0006: name of src/{folder}"
        );
        places.insert(name, place);
    }
    for (folder, manifest) in &crates {
        for dependency in internal_dependencies(manifest) {
            let from = &places[&expected_name(folder)];
            assert!(
                places
                    .get(&dependency)
                    .is_some_and(|to| may_depend(from, to)),
                "ADR-0006: src/{folder} must not depend on {dependency}"
            );
        }
    }
}

#[test]
fn every_slice_has_a_uniform_readme() {
    let mut slices = ["xtask", "tests/architecture", "tests/support"]
        .map(str::to_owned)
        .to_vec();
    for (folder, _) in crates() {
        let slice = folder.split('/').next().unwrap_or_default();
        slices.push(format!("src/{slice}"));
    }
    slices.dedup();
    for slice in slices {
        if let Err(problem) = readme::check(&read(&format!("{slice}/README.md"))) {
            panic!("ADR-0006: {slice}/README.md {problem}");
        }
    }
}
