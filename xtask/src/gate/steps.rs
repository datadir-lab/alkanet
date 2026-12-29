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

pub fn for_gate(name: &str) -> Option<Vec<Step>> {
    match name {
        "commit" => Some(COMMIT.to_vec()),
        "checks" => Some(CHECKS.to_vec()),
        "policy" => Some(POLICY.to_vec()),
        "push" | "all" => Some([CHECKS, POLICY].concat()),
        _ => None,
    }
}
