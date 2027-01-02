# xtask

## Purpose

Repository automation. Git hooks, CI and people all run the same checks through it.

## Public interface

| Command | Does |
|---|---|
| `cargo xtask gate <commit, checks, policy, push or all>` | Runs a set of checks at the same time |
| `cargo xtask hooks [--force]` | Writes the Git hooks into this clone only, and says which global hooks run first here |
| `cargo xtask tor` | Gets the pinned Tor program for the tests, and prints its folder |
| `cargo xtask plugins <folder>` | Puts the plugins next to the app in a folder |
| `cargo xtask tor-release` | Checks the pinned Tor against the signature of the Tor Project, and looks for a newer version |
| `cargo xtask commit-msg <file>` | Checks a commit message against the shared convention (ADR-0050) |
| `cargo xtask check-pr` | Checks a pull request's title, commits, description, linked issues, milestone, sign-off and assignee in CI |
| `cargo xtask check-main` | Checks the headers that a push to `main` added, in CI |
| `cargo xtask toolchain` | Checks that the Rust in use is the pin in `rust-toolchain.toml` |
| `cargo xtask sync-issues` | Marks linked issues as in progress, and clears that when the pull request closes |
| `cargo xtask guard-pr` | Tells an agent the pull request rules before it runs `gh pr` |

## Rules

- Uses only the standard library.
- A missing tool is skipped with a warning locally, and fails in CI.
- A change runs the tests of the parts that it can affect. `gate all` and `main` run all of them.
- `gate push` runs the fast steps of `checks` and `policy`; every one of them also runs in CI (ADR-0074).
- Outside CI, steps that passed on the same files are skipped (`target/gate/passed/`), and the gate
  uses a fixed number of cores (`src/gate/workers.rs`).

## Tests

Unit tests sit beside the code, and `tests/hooks.rs` runs `cargo xtask hooks` in a scratch clone with
a fake global Git config: `cargo test --package xtask`.
