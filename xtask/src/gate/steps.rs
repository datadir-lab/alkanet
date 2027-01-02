// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What each gate runs.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Format,
    Lint,
    Build,
    Test,
    Dependencies,
    Vulnerabilities,
    Workflows,
    WorkflowSecurity,
    WorkflowLock,
    StagedSecrets,
    Secrets,
    TorRelease,
    Toolchain,
    AgentConfig,
}

type Commands = &'static [&'static [&'static str]];

/// Writes the SBOM, then scans exactly what it lists.
const LIST_AND_SCAN: Commands = &[
    &[
        "syft",
        "scan",
        "dir:.",
        "--exclude",
        "./target",
        "--source-name",
        "alkanet",
        "--quiet",
        "--output",
        "cyclonedx-json=target/sbom/alkanet.cdx.json",
    ],
    &[
        "grype",
        "sbom:target/sbom/alkanet.cdx.json",
        "--fail-on",
        "low",
        "--quiet",
    ],
];

impl Step {
    /// Commands to run in order.
    pub const fn commands(self) -> Commands {
        match self {
            Self::Format => &[&["cargo", "fmt", "--all", "--check"]],
            Self::Lint => &[&[
                "cargo",
                "clippy",
                "--workspace",
                "--all-targets",
                "--locked",
                "--",
                "-D",
                "warnings",
            ]],
            Self::Build => &[&["cargo", "build", "--workspace", "--all-targets", "--locked"]],
            // See `programs`.
            Self::Test => &[],
            Self::Dependencies => &[&["cargo-deny", "--workspace", "check"]],
            Self::Vulnerabilities => LIST_AND_SCAN,
            Self::Workflows => &[&["actionlint"]],
            Self::WorkflowSecurity => {
                &[&["zizmor", "--offline", "--no-progress", "--quiet", ".github"]]
            }
            Self::WorkflowLock => &[&["gh", "actions-lock", "--verify"]],
            Self::StagedSecrets => &[&[
                "gitleaks",
                "git",
                "--pre-commit",
                "--staged",
                "--redact",
                "--no-banner",
            ]],
            Self::Secrets => &[&["gitleaks", "git", "--redact", "--no-banner"]],
            Self::TorRelease => &[&["cargo", "xtask", "tor-release"]],
            Self::Toolchain => &[&["cargo", "xtask", "toolchain"]],
            // Vendored unchanged from the maintainers' shared standard. See ADR-0051.
            Self::AgentConfig => &[&["python3", "scripts/guardrails/agent-config-check.py"]],
        }
    }

    /// Lint, with the same flags, for these crates only. See ADR-0074.
    pub fn lint_only(packages: &[String]) -> Vec<String> {
        let [lint] = Self::Lint.commands() else {
            return Vec::new();
        };
        let mut command = Vec::new();
        for part in *lint {
            if *part == "--workspace" {
                command.extend(
                    packages
                        .iter()
                        .flat_map(|name| ["--package".to_owned(), name.clone()]),
                );
            } else {
                command.push((*part).to_owned());
            }
        }
        command
    }

    /// A command that succeeds only if the tool is installed, for tools that are extensions.
    pub const fn probe(self) -> Option<&'static [&'static str]> {
        match self {
            Self::WorkflowLock => Some(&["gh", "actions-lock", "--help"]),
            Self::TorRelease => Some(&["gpg", "--version"]),
            _ => None,
        }
    }
}

const COMMIT: &[Step] = &[Step::Format, Step::StagedSecrets];
const CHECKS: &[Step] = &[
    Step::Toolchain,
    Step::Format,
    Step::Lint,
    Step::Build,
    Step::Test,
];
const POLICY: &[Step] = &[
    Step::Dependencies,
    Step::Vulnerabilities,
    Step::Workflows,
    Step::WorkflowSecurity,
    Step::WorkflowLock,
    Step::Secrets,
    Step::TorRelease,
    Step::AgentConfig,
];

/// The checks that take seconds, and the secret scan, which CI would run too late. In `push`, Lint covers the
/// crates that a change can affect, and Test only the tests that always run. CI runs everything. See ADR-0074.
const PUSH: &[Step] = &[
    Step::Toolchain,
    Step::Format,
    Step::Lint,
    Step::Test,
    Step::Dependencies,
    Step::Workflows,
    Step::WorkflowSecurity,
    Step::WorkflowLock,
    Step::Secrets,
    Step::TorRelease,
    Step::AgentConfig,
];

pub fn for_gate(name: &str) -> Option<Vec<Step>> {
    match name {
        "commit" => Some(COMMIT.to_vec()),
        "checks" => Some(CHECKS.to_vec()),
        "policy" => Some(POLICY.to_vec()),
        "push" => Some(PUSH.to_vec()),
        "all" => Some([CHECKS, POLICY].concat()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Step, for_gate};

    /// Replaces the rule that `push` runs exactly what CI runs. See ADR-0074.
    #[test]
    fn push_steps_all_run_in_ci() {
        let ci = [for_gate("checks").unwrap(), for_gate("policy").unwrap()].concat();
        let push = for_gate("push").unwrap();
        let outside: Vec<_> = push.iter().filter(|step| !ci.contains(step)).collect();
        assert!(outside.is_empty(), "ADR-0074: only push runs {outside:?}");
        let workflow = include_str!("../../../.github/workflows/ci.yml");
        for gate in ["checks", "policy"] {
            let command = format!("run: cargo xtask gate {gate}");
            assert!(
                workflow.contains(&command),
                "ADR-0074: CI does not run `{gate}`"
            );
        }
        for moved in [Step::Build, Step::Vulnerabilities] {
            assert!(!push.contains(&moved), "ADR-0074: push runs {moved:?}");
        }
        assert!(
            push.contains(&Step::Secrets),
            "ADR-0074: a leaked key is public at once"
        );
        assert_eq!(for_gate("all").unwrap(), ci, "`all` runs everything");
    }

    #[test]
    fn lint_of_some_crates_keeps_the_flags() {
        let command = Step::lint_only(&["a".to_owned(), "b".to_owned()]);
        let expected = "cargo clippy --package a --package b --all-targets --locked -- -D warnings";
        assert_eq!(command.join(" "), expected);
    }
}
