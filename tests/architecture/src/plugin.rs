// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Rules for the folders in `plugins/`.

use crate::slice::dependencies;

/// What plugins may use from Alkanet.
const OFFERED: [&str; 2] = ["alkanet-plugin-sdk", "alkanet-plugin-test-kit"];

/// Folders with a permissive licence, see ADR-0020.
const PERMISSIVE: [&str; 3] = ["plugins/sdk/", "plugins/test-kit/", "plugins/template/"];

/// The licence line of the permissive folders.
pub const PERMISSIVE_NOTICE: &str = "// SPDX-License-Identifier: MIT OR Apache-2.0\n";

/// Whether a file belongs to what plugin authors build on.
#[must_use]
pub fn is_permissive(path: &str) -> bool {
    PERMISSIVE.iter().any(|folder| path.starts_with(folder))
}

/// What is wrong with the manifest of `plugins/<folder>`.
#[must_use]
pub fn problems(folder: &str, manifest: &str) -> Vec<String> {
    let mut found = Vec::new();
    let is_tool = matches!(folder, "sdk" | "test-kit");
    if !is_tool && !manifest.lines().any(|line| line.trim() == "[workspace]") {
        found.push("needs its own `[workspace]`".to_owned());
    }
    for name in dependencies(manifest) {
        if name.starts_with("alkanet-") && !OFFERED.contains(&name.as_str()) {
            found.push(format!("must not depend on {name}"));
        }
    }
    for line in manifest
        .lines()
        .filter(|line| line.contains("path = \"../"))
    {
        let allowed = ["\"../sdk\"", "\"../test-kit\""];
        if !allowed.iter().any(|path| line.contains(path)) {
            found.push(format!(
                "must not reach outside its folder: `{}`",
                line.trim()
            ));
        }
    }
    found
}

/// Whether a crate of the app depends on a plugin. The SDK is not a plugin.
#[must_use]
pub fn uses_a_plugin(manifest: &str) -> bool {
    let plugin = |name: &String| name.starts_with("alkanet-plugin-") && name != OFFERED[0];
    let by_path = |line: &str| line.contains("path = ") && line.contains("../plugins/");
    dependencies(manifest).iter().any(plugin)
        || manifest
            .lines()
            .any(|line| by_path(line) && !line.contains("/plugins/sdk\""))
}

#[cfg(test)]
mod tests {
    use super::{is_permissive, problems, uses_a_plugin};

    #[test]
    fn a_plugin_uses_only_what_is_offered() {
        let good = "[workspace]\n[dependencies]\nalkanet-plugin-sdk = { path = \"../sdk\" }\nserde = \"1\"";
        assert_eq!(problems("polls", good), Vec::<String>::new());
        let nosy = "[workspace]\n[dependencies]\nalkanet-crypto-core = \"1\"";
        assert_eq!(problems("polls", nosy).len(), 1);
        let renamed = "[workspace]\n[dependencies]\nhelper = { path = \"../../src/crypto/core\" }";
        assert_eq!(problems("polls", renamed).len(), 1);
        let sibling = "[workspace]\n[dev-dependencies]\nother = { path = \"../reminders\" }";
        assert_eq!(problems("polls", sibling).len(), 1);
        assert_eq!(problems("polls", "[dependencies]").len(), 1);
    }

    #[test]
    fn the_sdk_itself_cannot_use_the_app() {
        assert_eq!(problems("sdk", "[dependencies]"), Vec::<String>::new());
        assert_ne!(
            problems("sdk", "[dependencies]\nalkanet-crypto-core = \"1\"").len(),
            0
        );
    }

    #[test]
    fn the_app_does_not_depend_on_plugins() {
        assert!(!uses_a_plugin(
            "[dependencies]\nalkanet-plugin-sdk.workspace = true"
        ));
        assert!(uses_a_plugin(
            "[dependencies]\nalkanet-plugin-polls.workspace = true"
        ));
        assert!(uses_a_plugin(
            "[dependencies]\nx = { path = \"../../../plugins/polls\" }"
        ));
    }

    #[test]
    fn only_three_folders_are_permissive() {
        assert!(is_permissive("plugins/sdk/src/lib.rs"));
        assert!(!is_permissive("plugins/notifications/src/lib.rs"));
        assert!(!is_permissive("src/plugins/core/src/lib.rs"));
    }
}
