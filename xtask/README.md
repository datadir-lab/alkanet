# xtask

## Purpose

Repository automation. Git hooks, CI and people all run the same checks through it.

## Public interface

| Command | Does |
|---|---|
| `cargo xtask gate <commit, checks, policy or push>` | Runs a set of checks at the same time |
| `cargo xtask tor` | Gets the pinned Tor program for the tests, and prints its folder |
| `cargo xtask plugins <folder>` | Puts the plugins next to the app in a folder |
| `cargo xtask tor-release` | Checks the pinned Tor against the signature of the Tor Project, and looks for a newer version |
| `cargo xtask commit-msg <file>` | Checks a commit message |
| `cargo xtask check-pr` | Checks a pull request's title, description, linked issues, milestone, sign-off and assignee in CI |
| `cargo xtask sync-issues` | Marks linked issues as in progress, and clears that when the pull request closes |
| `cargo xtask guard-pr` | Tells an agent the pull request rules before it runs `gh pr` |

## Rules

- Uses only the standard library.
- A missing tool is skipped with a warning locally, and fails in CI.
- `gate push` runs exactly what CI runs: `checks` and `policy`.

## Tests

Unit tests sit beside the code: `cargo test --package xtask`.
