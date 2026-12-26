# 0020. The plugin SDK has a permissive licence

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `only_plugin_tools_are_permissive`

## Context

[ADR-0010](0010-licence-permissions-and-contributions.md) kept the whole project under the AGPL, including an
SDK for plugins. The permission for plugins covers modules that use only the plugin interface, but the SDK is compiled into
each plugin. Authors would have to work out what that means before writing a first line.

## Decision

- `plugins/sdk`, `plugins/test-kit` and `plugins/template` are under `MIT OR Apache-2.0`, as is usual for Rust
  crates.
- Everything else stays under AGPL-3.0-or-later with the permissions of ADR-0010.
- These crates contain only the interface and conveniences for authors. They depend on no other Alkanet crate.

## Consequences

- Authors choose their licence. When a plugin is distributed together with Alkanet, the plugin permission of
  ADR-0010 still asks for its source.
- There are two licences to explain. Every file names its own.
- Code cannot be moved from the app into the SDK without the agreement of its authors.
- This is an exception to ADR-0010, which rejected a permissive plugin SDK for now. The rest of it stays, and
  `src/sdk`, for people who build their own app, remains under the AGPL.

## Alternatives

- **The AGPL with the plugin permission only.** Rejected, because authors would be unsure about the SDK code
  inside their plugin.
- **The LGPL.** Rejected, because its rules about relinking are hard to apply to WebAssembly.
