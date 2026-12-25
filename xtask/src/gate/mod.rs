// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The single entry point for checks, used by both the Git hooks and CI.

mod steps;

use std::io::ErrorKind;
use std::process::{Command, Output};
use std::thread;
use steps::Step;

/// How one step ended, with what it printed.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Passed(String),
    Skipped(String),
    Failed(String),
}

/// Runs the steps at the same time. Cargo serialises its own steps with its build lock.
pub fn run(gate: &str) -> Result<(), String> {
    let steps = steps::for_gate(gate)
        .ok_or_else(|| format!("Unknown gate \"{gate}\". Use commit, checks, policy or push."))?;
    let in_ci = std::env::var_os("CI").is_some();
    std::fs::create_dir_all("target/sbom").map_err(|error| format!("target/sbom: {error}"))?;
    let outcomes: Vec<(Step, Outcome)> = thread::scope(|scope| {
        let running: Vec<_> = steps
            .iter()
            .map(|step| (*step, scope.spawn(move || run_step(*step, in_ci))))
            .collect();
        running
            .into_iter()
            .map(|(step, thread)| {
                let crashed = |_| Outcome::Failed("the step crashed".to_owned());
                (step, thread.join().unwrap_or_else(crashed))
            })
            .collect()
    });
    report(&outcomes)
}

fn report(outcomes: &[(Step, Outcome)]) -> Result<(), String> {
    let mut failed = Vec::new();
    for (step, outcome) in outcomes {
        match outcome {
            Outcome::Passed(output) => eprintln!("PASS {step:?}\n{output}"),
            Outcome::Skipped(reason) => eprintln!("SKIP {step:?}: {reason}"),
            Outcome::Failed(output) => {
                eprintln!("FAIL {step:?}\n{output}");
                failed.push(format!("{step:?}"));
            }
        }
    }
    if failed.is_empty() {
        return Ok(());
    }
    Err(format!("Failed: {}", failed.join(", ")))
}

fn run_step(step: Step, in_ci: bool) -> Outcome {
    if let Some(probe) = step.probe()
        && !matches!(run_command(probe, in_ci), Outcome::Passed(_))
    {
        return missing(&probe.join(" "), in_ci);
    }
    let mut printed = String::new();
    for command in step.commands() {
        match run_command(command, in_ci) {
            Outcome::Passed(output) => printed.push_str(&output),
            other => return other,
        }
    }
    Outcome::Passed(printed)
}

/// A missing tool is skipped with a warning locally, but fails in CI.
fn missing(tool: &str, in_ci: bool) -> Outcome {
    let reason = format!("`{tool}` is not installed. CI runs this check.");
    if in_ci {
        Outcome::Failed(reason)
    } else {
        Outcome::Skipped(reason)
    }
}

fn run_command(command: &[&str], in_ci: bool) -> Outcome {
    let [program, args @ ..] = command else {
        return Outcome::Failed("empty command".to_owned());
    };
    match Command::new(program).args(args).output() {
        Ok(output) if output.status.success() => Outcome::Passed(text(&output)),
        Ok(output) => Outcome::Failed(format!("> {}\n{}", command.join(" "), text(&output))),
        Err(error) if error.kind() == ErrorKind::NotFound => missing(program, in_ci),
        Err(error) => Outcome::Failed(format!("cannot run {program}: {error}")),
    }
}

fn text(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    text
}

#[cfg(test)]
mod tests {
    use super::{Outcome, Step, report, run_command, steps};

    #[test]
    fn push_covers_exactly_what_ci_runs() {
        let ci = ["checks", "policy"].map(|gate| steps::for_gate(gate).unwrap());
        assert_eq!(steps::for_gate("push").unwrap(), ci.concat());
    }

    #[test]
    fn unknown_gate_is_an_error() {
        assert!(super::run("everything").is_err());
    }

    #[test]
    fn missing_tool_fails_only_in_ci() {
        let command = ["alkanet-no-such-tool"];
        assert!(matches!(run_command(&command, false), Outcome::Skipped(_)));
        assert!(matches!(run_command(&command, true), Outcome::Failed(_)));
    }

    #[test]
    fn failing_command_is_a_failure() {
        let outcome = run_command(&["cargo", "no-such-subcommand"], false);
        assert!(matches!(outcome, Outcome::Failed(_)));
    }

    #[test]
    fn one_failure_fails_the_gate() {
        let passed = || (Step::Format, Outcome::Passed(String::new()));
        assert_eq!(report(&[passed()]), Ok(()));
        let failed = (Step::Test, Outcome::Failed(String::new()));
        assert_eq!(report(&[passed(), failed]), Err("Failed: Test".to_owned()));
    }
}
