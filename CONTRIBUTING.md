# Contributing

Thank you for helping. For anything larger than a small fix, please open an issue before writing code.

## Setup

1. Install [rustup](https://rustup.rs). The pinned toolchain installs itself.
2. Install [lefthook](https://lefthook.dev), then run `lefthook install` once in your clone.
3. Recommended: install [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) and
   [gitleaks](https://github.com/gitleaks/gitleaks). Without them, those checks are skipped locally and
   run in CI.

## Checks

| Command | Runs |
|---|---|
| `cargo xtask gate commit` | Format and staged secret scan, on every commit |
| `cargo xtask gate checks` | Format, lint and tests |
| `cargo xtask gate policy` | Dependency policy and full secret scan |
| `cargo xtask gate push` | Both of the above, on every push |

CI runs the same commands. Please do not skip hooks.

## Changes

- **Test first.** Write a failing test, then the code. A bug fix starts with a test that shows the bug.
- **Small and complete.** One purpose per pull request, working end to end.
- **Separate sensitive changes.** Changes to guardrails, cryptography, test vectors or CI go in their
  own pull request and need approval from an owner.
- **Decisions** that are hard to reverse need an [ADR](docs/adr/README.md).

## Commits and pull requests

Commits follow [Conventional Commits](https://www.conventionalcommits.org), for example
`feat(sync): resend unacknowledged envelopes`. Allowed types: feat, fix, docs, style, refactor, perf,
test, build, ci, chore, revert. Leave out tool and co-author attribution.

Pull requests are squash-merged, so the title becomes the commit and follows the same rule.

## Planned work

Issues for planned work use four sections: **Context**, **Scope**, **Non-goals** and **References**.

## Licence

Contributions are licensed under [AGPL-3.0-or-later](LICENSE). Please follow the
[Code of Conduct](CODE_OF_CONDUCT.md).
