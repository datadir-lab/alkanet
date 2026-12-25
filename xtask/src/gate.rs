//! The single entry point for checks, used by both the Git hooks and CI.

use std::io::ErrorKind;
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Format,
    Lint,
    Test,
    Dependencies,
    StagedSecrets,
    Secrets,
}

impl Step {
    fn command(self) -> &'static [&'static str] {
        match self {
            Self::Format => &["cargo", "fmt", "--all", "--check"],
            Self::Lint => &[
                "cargo",
                "clippy",
                "--workspace",
                "--all-targets",
                "--locked",
                "--",
                "-D",
                "warnings",
            ],
            Self::Test => &["cargo", "test", "--workspace", "--locked", "--quiet"],
            Self::Dependencies => &["cargo-deny", "--workspace", "check"],
            Self::StagedSecrets => &[
                "gitleaks",
                "git",
                "--pre-commit",
                "--staged",
                "--redact",
                "--no-banner",
            ],
            Self::Secrets => &["gitleaks", "git", "--redact", "--no-banner"],
        }
    }
}

fn steps(tier: &str) -> Option<&'static [Step]> {
    match tier {
        "commit" => Some(&[Step::Format, Step::StagedSecrets]),
        "checks" => Some(&[Step::Format, Step::Lint, Step::Test]),
        "policy" => Some(&[Step::Dependencies, Step::Secrets]),
        "push" => Some(&[
            Step::Format,
            Step::Lint,
            Step::Test,
            Step::Dependencies,
            Step::Secrets,
        ]),
        _ => None,
    }
}

pub fn run(tier: &str) -> Result<(), String> {
    let steps = steps(tier)
        .ok_or_else(|| format!("Unknown gate \"{tier}\". Use commit, checks, policy or push."))?;
    let in_ci = std::env::var_os("CI").is_some();
    for step in steps {
        run_command(step.command(), in_ci)?;
    }
    Ok(())
}

/// A missing tool is skipped with a warning locally, but fails in CI.
fn run_command(command: &[&str], in_ci: bool) -> Result<(), String> {
    let [program, args @ ..] = command else {
        return Err("empty command".to_owned());
    };
    let line = command.join(" ");
    eprintln!("> {line}");
    match Command::new(program).args(args).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("Failed ({status}): {line}")),
        Err(error) if error.kind() == ErrorKind::NotFound && !in_ci => {
            eprintln!("  SKIPPED: {program} is not installed. CI will still run this check.");
            Ok(())
        }
        Err(error) => Err(format!("Cannot run {program}: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::{run_command, steps};

    #[test]
    fn push_covers_exactly_what_ci_runs() {
        let ci: Vec<_> = ["checks", "policy"]
            .iter()
            .flat_map(|tier| steps(tier).unwrap())
            .collect();
        assert_eq!(steps("push").unwrap().iter().collect::<Vec<_>>(), ci);
    }

    #[test]
    fn unknown_gate_is_an_error() {
        assert!(super::run("everything").is_err());
    }

    #[test]
    fn missing_tool_fails_only_in_ci() {
        let command = ["alkanet-no-such-tool"];
        assert!(run_command(&command, false).is_ok());
        assert!(run_command(&command, true).is_err());
    }

    #[test]
    fn failing_command_is_an_error() {
        assert!(run_command(&["cargo", "no-such-subcommand"], false).is_err());
    }
}
