# 0006. Code is organised in vertical slices

- **Status:** Accepted
- **Date:** 2026-12-25
- **Enforced by:** `slices_follow_the_dependency_rules`, `every_slice_has_a_uniform_readme`

## Context

With folders per technical layer, one feature is spread over the whole repository. That makes it hard to
understand, review or give to one contributor.

## Decision

Each folder in `src/` is one capability and holds everything for it:

```text
src/<slice>/
  README.md
  core/              rules and state, no I/O
  adapters/<name>/   storage, network, devices
  ui/                what people see
```

- A slice has only the parts it needs.
- `core` may use other slices through their `core` only. `ui` and `adapters` may use any `core`, but not
  each other or another slice's `ui` or `adapters`.
- One exception: any `ui` may use `src/design/ui`, which holds the shared components.
- `apps/<name>` puts slices together. `sdk` exposes `core` and `adapters` to others. Nothing depends on
  an app.
- Crates are named after their folder: `src/groups/core` is `alkanet-groups-core`.
- Each slice README has the same four sections: Purpose, Public interface, Rules, Tests.

## Consequences

A feature can be read, tested and changed in one place. Some small types will be repeated between slices.
The rules apply from the first crate in `src/`; until then they are tested only on examples.

## Alternatives

Folders per layer were rejected for the reason above. One crate per slice was rejected because the
compiler could not then keep I/O out of `core`.
