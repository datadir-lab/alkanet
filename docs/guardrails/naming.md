# Naming

| Thing | Rule | Example |
|---|---|---|
| Crate | after its folder, with `alkanet-` | `src/groups/core` is `alkanet-groups-core` |
| Slice folder | one lower case word for the capability | `src/messaging/` |
| Rust file | lower case, `_` between words | `own_keys.rs` |
| Test | a sentence in snake case that says what holds | `forwarding_names_nobody` |
| ADR | `docs/adr/NNNN-kebab-title.md`, the title a short sentence | `0013-messages-wait.md` |
| Issue | starts with its kind | `Task: pin the toolchain` |
| Branch | the issue number and a slug, lower case | `12-resend-envelopes` |
| Commit and title | the convention in `docs/guardrails/workflow.md` | `feat(sync): resend envelopes` |
| Text for people | a key in `src/messaging/ui/locales`, used with `tr!` | `tr!("error.expired")` |

## Rules

1. Name things after what they do for a person, in plain words.
2. Texts that people see come from the language files, never from code (ADR-0034). Every input uses
   `field`, which explains what is wrong (ADR-0035).
3. A failure message of an architecture test starts with the ADR behind it: `ADR-0007: ...`.
4. A scope in a commit is the slice or area: `messaging`, `crypto`, `xtask`, `ci`, `agents`.
5. Every source file starts with the licence notice of ADR-0010:

```rust
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md
```
