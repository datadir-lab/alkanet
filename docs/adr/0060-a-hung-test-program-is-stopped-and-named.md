# 0060. A hung test program is stopped and named

- **Status:** Accepted
- **Date:** 2026-12-30
- **Enforced by:** `hung_test_programs_are_stopped_and_named`

## Context

A test program on macOS never ended. CI stopped the whole job after 15 minutes, and the log named no test:
the gate printed the output of a program only after it ended, so even the line of libtest about a test
that runs for over 60 seconds was lost. This narrows ADR-0033, which does not say what happens to a single
program that never ends.

## Decision

- The gate stops a test program after six minutes. That is above the five minutes of a whole gate, so a
  slow but healthy computer passes, and below the 15 minutes after which CI stops the job.
- On Linux and macOS the program runs in its own process group, and the gate stops the whole group, so the
  helper that decodes pictures cannot keep running. On Windows the gate stops the program, and the helper
  ends when its input ends.
- The gate reads the output while the program runs. A stopped program fails with
  `<name> stopped after <limit> s: it hung`, with what it printed until then, and with the slowest programs.
  A program that passes still prints nothing.
- The relay of the desktop tests waits five seconds at most for a client, and refuses a request it cannot
  answer instead of stopping. A wait that runs out says how many requests it refused.

## Consequences

- A hung test costs six minutes instead of the whole job, and its name reaches the log.
- A test program that needs more than six minutes fails. It has to become faster or be split.
- Pressing Ctrl-C on the gate does not reach test programs in their own group. They end when they are done.

## Alternatives

- **A time limit in each test.** Rejected, because a test that forgets it hangs again, and a lock that is
  never released does not reach the limit of the test.
- **`cargo-nextest`, which has time limits.** Rejected for the reasons in ADR-0033.
- **A shorter limit, such as two minutes.** Rejected, because slow runners would fail healthy runs.
