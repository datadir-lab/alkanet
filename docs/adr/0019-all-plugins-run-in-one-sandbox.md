# 0019. All plugins run in one sandbox

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `plugins_are_isolated`

## Context

Many features will be plugins, also from people we do not know. If our own plugins had privileges, the public
interface would stay incomplete, and nobody would notice. The design is in the
[plugin spec](../specs/2026-12-26-plugin-system.md).

## Decision

- Plugins that we include use the same WebAssembly sandbox, interface and permissions as all others.
- The interpreter runs in a separate process without permissions, where the system allows it.
- A plugin never gets keys, the contact list, security screens or other plugins. It cannot send.
- Reading messages and using the network are never combined.
- Each of our plugins has a folder in `plugins/`, with its own workspace and lockfile. From Alkanet it uses
  only `plugins/sdk` and `plugins/test-kit`, and nothing in `src/` depends on it.
- `plugins/template` is a real plugin. All others follow its structure and rules, and can only add rules.

## Consequences

- Plugins are slower than built-in code. What must be fast, such as drawing, stays in the app.
- An interface must exist before a feature can become a plugin, so the first plugins take longer.
- On iOS there is no separate process, so protection is weaker there.
- The test covers folders and dependencies. Tests for the sandbox and for permissions come with their code.

## Alternatives

- **Built-in features as normal crates.** Rejected, because the public interface would fall behind.
- **Native code plugins.** Rejected, because they could read everything the app can.
- **WebAssembly compiled to machine code.** Rejected for now, because iOS forbids it and a compiler has more
  ways to fail than an interpreter.
