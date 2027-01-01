// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The single entry point for checks, used by both the Git hooks and CI.

mod affected;
mod programs;
mod running;
mod steps;

use affected::Affected;
use std::io::ErrorKind;
use std::process::{Command, Output};
use std::thread;
use std::time::{Duration, Instant};
use steps::Step;

/// How one step ended, with what it printed.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Passed(String),
    Skipped(String),
    Failed(String),
}

/// Longer than this, and people stop waiting for the result. See ADR-0033.
const BUDGET: Duration = Duration::from_mins(5);

/// Runs the steps at the same time. Cargo serialises its own steps with its build lock.
pub fn run(gate: &str) -> Result<(), String> {
    let steps = steps::for_gate(gate)
        .ok_or_else(|| format!("Unknown gate \"{gate}\". Use commit, checks, policy or push."))?;
    let in_ci = std::env::var_os("CI").is_some();
    if !in_ci {
        crate::hooks::check::warn();
    }
    std::fs::create_dir_all("target/sbom").map_err(|error| format!("target/sbom: {error}"))?;
    let start = Instant::now();
    let affected = Affected::find(gate, in_ci);
    let affected = &affected;
    eprintln!("{affected}");
    let outcomes: Vec<(Step, Outcome, Duration)> = thread::scope(|scope| {
        let running: Vec<_> = steps
            .iter()
            .map(|step| (*step, scope.spawn(move || timed(*step, affected, in_ci))))
            .collect();
        running
            .into_iter()
            .map(|(step, thread)| {
                let crashed = Outcome::Failed("the step crashed".to_owned());
                let (outcome, took) = thread.join().unwrap_or((crashed, Duration::ZERO));
                (step, outcome, took)
            })
            .collect()
    });
    let result = report(&outcomes);
    eprintln!("{}", summary(gate, start.elapsed(), in_ci));
    result
}

fn timed(step: Step, affected: &Affected, in_ci: bool) -> (Outcome, Duration) {
    let start = Instant::now();
    let outcome = match step {
        Step::Test => programs::run(affected, in_ci),
        Step::Lint | Step::Build if affected.no_code() => {
            Outcome::Skipped("no code changed".to_owned())
        }
        _ => run_step(step, in_ci),
    };
    let took = start.elapsed();
    progress(in_ci, &format!("{step:?} ended after {} s", took.as_secs()));
    (outcome, took)
}

/// Says at once what happens. Otherwise nobody sees what was slow when GitHub stops the checks.
fn progress(in_ci: bool, news: &str) {
    if in_ci {
        eprintln!("{news}");
    }
}

/// GitHub shows lines that start with `::warning` next to the result.
fn summary(gate: &str, took: Duration, in_ci: bool) -> String {
    let (seconds, budget) = (took.as_secs(), BUDGET.as_secs());
    if took <= BUDGET {
        return format!("The gate `{gate}` took {seconds} s of at most {budget} s.");
    }
    let mark = if in_ci {
        "::warning title=Slow checks::"
    } else {
        "SLOW: "
    };
    format!(
        "{mark}The gate `{gate}` took {seconds} s, but should take at most {budget} s. See ADR-0033."
    )
}

/// The times include waiting for the build lock of Cargo.
fn report(outcomes: &[(Step, Outcome, Duration)]) -> Result<(), String> {
    let mut failed = Vec::new();
    for (step, outcome, took) in outcomes {
        let took = took.as_secs();
        match outcome {
            Outcome::Passed(output) => eprintln!("PASS {step:?} after {took} s\n{output}"),
            Outcome::Skipped(reason) => eprintln!("SKIP {step:?}: {reason}"),
            Outcome::Failed(output) => {
                eprintln!("FAIL {step:?} after {took} s\n{output}");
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
    use super::{BUDGET, Outcome, Step, report, run_command, steps, summary};
    use std::time::Duration;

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
    fn a_slow_gate_is_pointed_out() {
        assert!(summary("push", BUDGET, true).starts_with("The gate"));
        let slow = BUDGET + Duration::from_secs(1);
        assert!(summary("push", slow, true).starts_with("::warning"));
        assert!(summary("push", slow, false).starts_with("SLOW"));
    }

    #[test]
    fn one_failure_fails_the_gate() {
        let passed = || (Step::Format, Outcome::Passed(String::new()), Duration::ZERO);
        assert_eq!(report(&[passed()]), Ok(()));
        let failed = (Step::Test, Outcome::Failed(String::new()), Duration::ZERO);
        assert_eq!(report(&[passed(), failed]), Err("Failed: Test".to_owned()));
    }
}
