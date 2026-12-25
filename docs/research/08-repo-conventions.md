# Repository conventions

Date: 2026-12-25. Rationale for the repository setup in
[the architecture spec](../specs/2026-12-25-architecture-design.md).

## Principles

1. **Checks instead of discipline.** A decision worth an ADR is worth a test. When the test fails, its
   message names the ADR, so the reader finds the reasoning and not only an error.
2. **Slow hooks get bypassed.** Local hooks stay fast. Slow suites run in CI.
3. **One gate.** Hooks and CI call the same `cargo xtask` commands and cannot drift apart.
4. **Vertical slices.** Code is grouped by capability, and each change works end to end, instead of
   building one layer at a time.

## Documentation

| Folder | Answers |
|---|---|
| `docs/adr/` | Why was this decided? |
| `docs/rules/` | How do we work here? |
| `docs/guardrails/` | What is enforced, and by which check? |
| `docs/protocol/` | What exactly goes over the wire? |
| `docs/research/` | What did we learn before deciding? |
| `docs/specs/` | What are we building? |

- `AGENTS.md` is a short router: "read this rule file when doing that". `CLAUDE.md` contains only
  `@AGENTS.md`.
- ADRs are numbered `NNNN-kebab-title.md` with Status, Date, Enforced by, Context, Decision,
  Consequences and Alternatives. Accepted ADRs are superseded, not rewritten.
- An accepted ADR needs an enforcing test. If a machine cannot check it, it says `review only` and is
  listed visibly.
- A test checks both directions: each ADR names a real test, and each cited ADR exists.

## Architecture tests

- Always run in full, whatever changed.
- Each scanner has a negative fixture proving that it can fail.
- Each file search asserts that it found something.
- Empty or placeholder tests are not allowed.
- Prefer types and crate boundaries. Source scans are a second line, because they match names and can
  be bypassed.

## Affected-crate selection

- Changed files map to crates, and crates that depend on them are included using `cargo metadata`.
- Changes to the workspace, toolchain, hooks, CI or `xtask` run everything.
- The main branch always runs everything.
- The selection logic has its own tests.

## Candidate guardrails

| Invariant | Check |
|---|---|
| Core does no I/O and reads no clock or randomness | Dependency rules and disallowed methods |
| Cryptographic code is used in one place | Dependency and sealed-capability tests |
| Transports accept only sealed envelopes | Types and compile-fail tests |
| A bridge cannot register as a transport | Types and compile-fail tests |
| No silent fallback to a weaker route | Model-based tests |
| Secret types cannot be printed, cloned or serialised | Compile-fail tests |
| `unsafe` only in named crates | Workspace lint and allow-list |
| Parsers of untrusted bytes never panic | A fuzz target is required for each |
| Compact envelope stays within its size | Golden vectors |
| Wire format does not change by accident | Committed test vectors |
| UI cannot open network connections | Dependency rules and a socket test |
| Outside crates in core only decrease | Ratchet file |
| CI runs at least what the hooks run | Comparison test |

## Commits, pull requests and issues

- Conventional Commits, checked by the `commit-msg` hook.
- Squash merges use the pull request title, so CI applies the same rule to titles.
- Issue forms for bugs and features. Security reports go through a private channel.
- Planned work is written as Context, Scope, Non-goals and References.
