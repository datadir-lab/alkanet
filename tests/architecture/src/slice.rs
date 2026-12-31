// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Rules for vertical slices: where crates live and what they may depend on.

/// Slices that put other slices together.
const COMPOSITION: [&str; 2] = ["apps", "sdk"];

/// The place of a crate below `src/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub slice: String,
    pub part: String,
}

/// Finds the slice and part of a crate from its folder, relative to `src/`.
///
/// # Errors
/// If the folder is not `<slice>/core`, `<slice>/ui`, `<slice>/adapters/<name>`, `apps/<name>` or `sdk`.
pub fn place(folder: &str) -> Result<Place, String> {
    let (slice, part) = match folder.split('/').collect::<Vec<_>>()[..] {
        ["sdk"] => ("sdk", "sdk"),
        ["apps", name] => ("apps", name),
        [slice, part @ ("core" | "ui")] | [slice, part @ "adapters", _]
            if !COMPOSITION.contains(&slice) =>
        {
            (slice, part)
        }
        _ => return Err(format!("src/{folder} is not a valid place for a crate")),
    };
    Ok(Place {
        slice: slice.to_owned(),
        part: part.to_owned(),
    })
}

/// The crate name that a folder below `src/` must use.
#[must_use]
pub fn expected_name(folder: &str) -> String {
    format!(
        "alkanet-{}",
        folder.replace("adapters/", "").replace('/', "-")
    )
}

/// Whether a crate may depend on another crate of this repository.
#[must_use]
pub fn may_depend(from: &Place, to: &Place) -> bool {
    let shared_components = from.part == "ui" && to.slice == "design" && to.part == "ui";
    let composes = from.slice == "apps" || (from.slice == "sdk" && to.part == "adapters");
    to.slice != "apps" && (to.part == "core" || shared_components || composes)
}

/// The only dependencies between adapters: the helper starts the decoder through the cage on Windows (ADR-0059).
const EXCEPTIONS: [(&str, &str); 1] = [("pictures/adapters/helper", "alkanet-pictures-cage")];

/// Whether the crate in `folder` may depend on `dependency` although the slice rules forbid it.
#[must_use]
pub fn excepted(folder: &str, dependency: &str) -> bool {
    EXCEPTIONS.contains(&(folder, dependency))
}

/// The `name` of a package.
#[must_use]
pub fn package_name(manifest: &str) -> Option<&str> {
    let line = manifest.lines().find(|line| line.starts_with("name = "))?;
    line.split('"').nth(1)
}

/// Names of this repository's crates that a manifest depends on.
#[must_use]
pub fn internal_dependencies(manifest: &str) -> Vec<String> {
    let ours = |name: &String| name.starts_with("alkanet-");
    dependencies(manifest).into_iter().filter(ours).collect()
}

/// Names of all crates that a manifest depends on.
#[must_use]
pub fn dependencies(manifest: &str) -> Vec<String> {
    let mut in_dependencies = false;
    let mut found = Vec::new();
    for line in manifest.lines().map(str::trim) {
        let name = if let Some(header) = line.strip_prefix('[') {
            in_dependencies = header.ends_with("dependencies]");
            header.split_once("dependencies.").map(|(_, name)| name)
        } else {
            in_dependencies.then_some(line)
        };
        let name = name.and_then(|name| name.split([' ', '.', '=', ']']).next());
        let named = |name: &&str| !name.is_empty() && !name.starts_with('#');
        found.extend(name.filter(named).map(str::to_owned));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{excepted, expected_name, internal_dependencies, may_depend, package_name, place};

    #[test]
    fn knows_where_crates_belong() {
        for folder in [
            "groups/core",
            "groups/ui",
            "relays/adapters/tor",
            "apps/cli",
            "sdk",
        ] {
            assert!(place(folder).is_ok(), "{folder}");
        }
        for folder in [
            "core",
            "groups",
            "groups/utils",
            "relays/adapters",
            "apps",
            "sdk/core",
        ] {
            assert!(place(folder).is_err(), "{folder}");
        }
    }

    #[test]
    fn names_follow_the_folder() {
        assert_eq!(expected_name("groups/core"), "alkanet-groups-core");
        assert_eq!(expected_name("relays/adapters/tor"), "alkanet-relays-tor");
    }

    #[test]
    fn dependencies_point_towards_core() {
        let allowed = |from, to| may_depend(&place(from).unwrap(), &place(to).unwrap());
        for (from, to) in [
            ("groups/core", "identity/core"),
            ("groups/ui", "groups/core"),
            ("groups/ui", "design/ui"),
            ("relays/adapters/tor", "relays/core"),
            ("sdk", "relays/adapters/tor"),
            ("apps/desktop", "groups/ui"),
            ("apps/desktop", "sdk"),
        ] {
            assert!(allowed(from, to), "{from} -> {to}");
        }
        for (from, to) in [
            ("groups/core", "groups/ui"),
            ("groups/core", "design/ui"),
            ("groups/core", "relays/adapters/tor"),
            ("groups/ui", "relays/adapters/tor"),
            ("groups/ui", "spaces/ui"),
            ("sdk", "groups/ui"),
            ("sdk", "apps/cli"),
            ("apps/desktop", "apps/cli"),
        ] {
            assert!(!allowed(from, to), "{from} -> {to}");
        }
    }

    #[test]
    fn only_the_helper_may_use_the_cage() {
        assert!(excepted(
            "pictures/adapters/helper",
            "alkanet-pictures-cage"
        ));
        assert!(!excepted("apps/desktop", "alkanet-pictures-cage"));
        assert!(!excepted("pictures/adapters/helper", "alkanet-routes-tor"));
    }

    #[test]
    fn reads_manifests() {
        let manifest = "[package]\nname = \"alkanet-a\"\n[dependencies]\nalkanet-b.workspace = true\n\
             serde = \"1\"\n[dev-dependencies]\nalkanet-c = { path = \"x\" }\n\
             [dependencies.alkanet-d]\npath = \"y\"\n[features]\nalkanet-e = []\n";
        assert_eq!(package_name(manifest), Some("alkanet-a"));
        assert_eq!(
            internal_dependencies(manifest),
            ["alkanet-b", "alkanet-c", "alkanet-d"]
        );
    }
}
