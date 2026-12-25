# 0003. AGPL-3.0-or-later

- **Status:** Accepted
- **Date:** 2026-12-25
- **Enforced by:** `every_crate_uses_the_project_licence`

## Context

People must be able to inspect and change what they run, including software offered as a service.

## Decision

All crates use AGPL-3.0-or-later.

## Consequences

Anyone who offers a modified relay as a service must share its source. Software that links the SDK
generally needs compatible terms. Wording for plugins under other licences is still open, and needs
legal advice.

## Alternatives

MIT or Apache-2.0 would allow closed versions. AGPL-3.0-only would make a later licence version hard to
adopt, because every contributor would have to agree.
