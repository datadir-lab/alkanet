# 0033. Checks stay fast, and say where the time goes

- **Status:** Accepted
- **Date:** 2026-12-27
- **Enforced by:** `slow_checks_are_stopped_and_pointed_out`

## Context

The checks on Windows took more than six minutes, and the push hook as well. Test programs ran one after the other,
and nothing showed which part was slow. Slow checks make people wait, collect large changes, or skip checks.

## Decision

- Every gate prints how long it and its steps took, and names the slowest test programs.
- A gate should take at most five minutes on every system. If it takes longer, it says so, and GitHub shows a
  warning. The job is stopped after 15 minutes.
- The push hook and pull requests test only the parts that changed and all parts that use them. The architecture
  tests and those of the gate itself always run. Everything is still built and linted, unless only documents changed.
- A change to the workspace, the toolchain, the gate, the plugins, CI or any place that the gate does not know tests
  everything. So does every push to `main`, the daily run, and `cargo xtask gate all`.
- Test programs run at the same time, up to four of them.
- Whoever makes a gate slower than five minutes makes it faster again in the same pull request. No test is removed
  or weakened for that.
- Debug information only has line numbers, which makes builds and the cache smaller.

## Consequences

- A missed connection between two parts is found on `main`, after the merge and not before it.
- A warning does not block, because the machines of GitHub are not equally fast every time.
- Tests must not depend on being alone on the computer, for example with fixed ports or folders.
- A debugger shows no variables, unless someone changes the profile on their computer.

## Alternatives

- **`cargo-nextest`.** Rejected for now, because running programs side by side needs few lines, and each tool is one
  more that we have to trust.
- **Failing above the budget.** Rejected, because the same change would sometimes pass and sometimes fail.
- **Running only the tests of changed parts everywhere, also on `main`.** Rejected, because a missed connection between
  two parts would then never show.
- **Slow tests only at night.** Rejected, because failures would then arrive after the merge.
