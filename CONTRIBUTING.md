# Contributing

Thank you for helping. For anything larger than a small fix, please open an issue before writing code.

## Setup

1. Install [rustup](https://rustup.rs). The pinned toolchain installs itself.
2. Install [lefthook](https://lefthook.dev), then run `lefthook install` once in your clone.
3. Recommended: install the policy tools. A missing one is skipped locally and runs in CI.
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
| `cargo xtask gate push` | Both of the above, on every push |

CI runs the same commands. Please do not skip hooks.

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
`feat(sync): resend unacknowledged envelopes`. Allowed types: feat, fix, docs, style, refactor, perf,
test, build, ci, chore, revert. Leave out tool and co-author attribution.

Pull requests are squash-merged, so the title becomes the commit and follows the same rule. The
description has exactly two sections with only bullet points, and the author is assigned:

```sh
gh pr create --assignee "@me" --title "feat(sync): resend envelopes" --body "## Changes

- Resend envelopes that no relay confirmed
- Closes #12

## Known risks

- None"
```

## Planned work

The [milestones](https://github.com/datadir-lab/alkanet/milestones) are the roadmap. Issues for planned
work use four sections: **Context**, **Scope**, **Non-goals** and **References**.

- Every pull request links an issue. Create one first if there is none.
- Work that is found but not done becomes a new issue in the right milestone.
- Issue state is automatic: `in progress` while a pull request is open, closed when it is merged.
- `main` accepts only squash-merged pull requests with passing checks. macOS is tested but not required,
  because GitHub sometimes has no Mac available. Look at a failed macOS run before merging.

## Licence

Contributions are licensed under [AGPL-3.0-or-later](LICENSE). Please follow the
[Code of Conduct](CODE_OF_CONDUCT.md).
