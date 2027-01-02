# Contributing

Thank you for helping. For anything larger than a small fix, please open an issue before writing code.

## Setup

1. Install [rustup](https://rustup.rs). The pinned toolchain installs itself.
2. Install [protoc](https://protobuf.dev/installation/). Signal's library needs it to build.
   The tests also need `openssl` and `curl`. Windows has them if Git is installed.
3. Run `cargo xtask hooks` once in your clone. It writes the Git hooks into this clone only. If you
   have global hooks (`core.hooksPath`), they stay unchanged and still run in this clone: each hook
   runs the global hook of the same name first, then the checks of this project.
4. Recommended: install the policy tools. A missing one is skipped locally and runs in CI.
   [cargo-deny](https://github.com/EmbarkStudios/cargo-deny),
   [gitleaks](https://github.com/gitleaks/gitleaks), [syft](https://github.com/anchore/syft),
   [grype](https://github.com/anchore/grype), [actionlint](https://github.com/rhysd/actionlint),
   [zizmor](https://github.com/zizmorcore/zizmor), and
   `gh extension install github/gh-actions-lock`.

## Checks

| Command | Runs |
|---|---|
| `cargo xtask gate commit` | Format and staged secret scan, on every commit |
| `cargo xtask gate checks` | Format, lint, build and tests |
| `cargo xtask gate policy` | Dependencies, SBOM, vulnerabilities, workflows and secrets |
| `cargo xtask gate push` | The fast part of both, on every push: no build, only the rule tests, no vulnerability scan. CI runs all of it ([ADR-0074](docs/adr/0074-the-push-hook-runs-the-fast-checks-ci-runs-all-of-them.md)) |
| `cargo xtask gate all` | The same with all tests, as on `main` |

CI runs `gate checks` and `gate policy`. Please do not skip hooks. Before you push, run
`cargo test --package <crate>` for each crate you changed. Work is done when the checks of the pull
request are green.

## Changes

- **Test first.** Write a failing test, then the code. A bug fix starts with a test that shows the bug.
- **Complete.** One purpose per pull request, working end to end.
- **Vertical slices.** Keep a capability together in `src/<slice>/`, with the standard README. See
  [ADR-0006](docs/adr/0006-vertical-slices.md).
- **Small and simple.** File, function and complexity limits are in
  [ADR-0007](docs/adr/0007-small-simple-code.md).
- **Separate sensitive changes.** Changes to guardrails, cryptography, test vectors or CI go in their
  own pull request and need approval from an owner.
- **Decisions** that are hard to reverse need an [ADR](docs/adr/README.md).

## Commits and pull requests

Commits follow [Conventional Commits](https://www.conventionalcommits.org), for example
`feat(sync): resend unacknowledged envelopes`, and are signed off (see [Licence](#licence)). The header
has at most 100 characters, a lower case scope, and a subject without a full stop at the end. Allowed
types: feat, fix, perf, refactor, docs, test, build, ci, chore, revert, style, deps, release, ops, content, ux, seo.
Leave out tool attribution. All rules are in [the workflow guide](docs/guardrails/workflow.md).

Pull requests are squash-merged, so the title becomes the commit and follows the same rule, with at most
90 characters. Maintainers may end the title with the key of their tracker, such as `(KEY-12)`; you do
not need one. The
description has exactly two sections with only bullet points, the author is assigned, and the milestone is
the one of a linked issue:

```sh
gh pr create --assignee "@me" --milestone "3. Command-line clients" \
  --title "feat(sync): resend envelopes" --body "## Changes

- Resend envelopes that no relay confirmed
- Closes #12

## Known risks

- None"
```

## Planned work

The [milestones](https://github.com/datadir-lab/alkanet/milestones) are the roadmap. Every issue
uses one of the [forms](https://github.com/datadir-lab/alkanet/issues/new/choose), and its title starts with
the kind:

| Title | For |
|---|---|
| `Bug: ` | Something does not work as it should |
| `Feature: ` | Something people can do that they could not do before |
| `Epic: ` | A large goal. Its features and tasks are sub-issues |
| `Task: ` | Other work, such as research, tooling, tests or a decision |

When creating an issue from the command line, use the same headings as the form.

- Every pull request links an issue. Create one first if there is none.
- Work that is found but not done becomes a new issue in the right milestone.
- Issue state is automatic: `in progress` while a pull request is open, closed when it is merged.
- `main` accepts only squash-merged pull requests with passing checks. macOS is tested but not required,
  because GitHub sometimes has no Mac available. Look at a failed macOS run before merging.

## Licence

You keep the copyright to your work. You contribute it under [AGPL-3.0-or-later](LICENSE) with the
[additional permissions](LICENSE-EXCEPTIONS.md) for app stores and plugins. The plugin SDK, test kit
and template are under MIT or Apache-2.0 instead. There is no contributor agreement to sign.

Sign off every commit with `git commit --signoff`. It says that you have read the [DCO](DCO) and have the
right to contribute the code, including code written with a tool. The sign-off is public. You may use a
pseudonym and your GitHub no-reply address.

New source files start with:

```rust
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md
```

Please follow the [Code of Conduct](CODE_OF_CONDUCT.md).
