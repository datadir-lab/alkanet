# Layout

## The repository

| Path | Holds |
|---|---|
| `src/<slice>/` | one capability, with a README (ADR-0006) |
| `src/apps/` | the programs: `desktop`, `relay`, `cli`. They put slices together and have no rules of their own |
| `tests/` | `architecture`, `e2e`, `fuzz`, `tor`, `support`, `devices`: see `docs/guardrails/testing.md` |
| `xtask/` | repository automation, standard library only |
| `plugins/` | plugins, such as the pinned Tor program (ADR-0019, ADR-0029) |
| `docs/adr/` | decisions, with an index in `README.md` |
| `docs/guardrails/` | these guides, the list of what is enforced, the shared commit cases, the size baseline |
| `docs/specs/` | designs, such as the architecture design |
| `docs/protocol/` | the message format and the relay protocol |
| `docs/research/` | research behind the decisions |
| `docs/threats/` | known attacks and their tests (ADR-0023) |
| `scripts/guardrails/` | the vendored agent setup checker |
| `.github/` | workflows, their lockfile, issue forms, the pull request template |
| `.claude/` | agent setup: `docs/guardrails/agent-config.md` |

## Slices (ADR-0006)

```
src/<slice>/
  README.md
  core/              rules and state, no I/O
  adapters/<name>/   storage, network, devices
  ui/                what people see
```

1. Keep each capability in one slice. A slice has only the parts it needs.
2. `core` may use other slices through their `core` only. `ui` and `adapters` may use any `core`, but not
   each other or another slice's `ui` or `adapters`.
3. Any `ui` may use `src/design/ui`, which holds the shared components.
4. An app may use any slice. No slice may use an app.
5. Each slice README has four sections: Purpose, Public interface, Rules, Tests.

## Boundaries (ADR-0011 to ADR-0021)

1. `core` is built without the standard library and does no I/O, no clocks and no randomness. Pass them in.
2. Crates that carry messages cannot reach keys, contacts or chats (ADR-0012).
3. Bridges are kept apart from transports (ADR-0014).
4. Cryptographic crates are used only in `src/crypto` (ADR-0016).
5. Rune is used only in `ui` parts and apps (ADR-0018).
6. Plugins use only the plugin SDK, and the app uses no plugin (ADR-0019).
7. Only the disk adapter touches files, and what it writes is sealed (ADR-0021).

The architecture design: `docs/specs/2026-12-25-architecture-design.md`.
