# Architecture tests

## Purpose

Checks that cross crates, and that keep accepted decisions true.

## Public interface

None. `src/` holds the scanners and `tests/` applies them to this repository.

## Rules

- A failure message names the ADR behind the rule.
- Every scanner has a test proving that it can fail.
- A search that finds no files is an error.
- Scanners read text. They catch mistakes, not someone trying to get around them.

## Tests

`cargo test --package architecture-tests`
