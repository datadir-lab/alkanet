# 0011. `core` does no I/O

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `core_is_built_without_the_standard_library`

## Context

Lost messages, network splits and wrong clocks must be repeatable in tests. That is impossible if the
rules read the clock, pick random numbers or open files themselves.

## Decision

- Every `core` crate is `#![no_std]`: it is compiled without Rust's standard library. The compiler then
  rejects files, network, threads, clocks and system randomness. Memory from `alloc` is allowed.
- Time, random bytes and input are passed in. What should happen, such as "send this", is returned as data
  for an adapter to carry out.
- Tests inside `core` may use the standard library.

## Consequences

- The same seed gives the same result, on every system.
- `core` can run in places without an operating system, such as small radio devices.
- `HashMap` is not available, because it uses system randomness. `BTreeMap` replaces it.
- An outside crate could still do I/O, since `no_std` covers only our own code. Outside crates in `core`
  are tracked in [#7](https://github.com/datadir-lab/alkanet/issues/7).

## Alternatives

- **Searching the code for forbidden calls.** Rejected, because a list is never complete.
- **Review only.** Rejected, because one missed call is enough to make tests unreliable.
