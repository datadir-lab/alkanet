# 0058. The picture decoder is locked in on macOS

- **Status:** Accepted
- **Date:** 2026-12-31
- **Enforced by:** `the_decoder_is_locked_in_on_macos`

## Context

[ADR-0041](0041-pictures-are-decoded-in-their-own-program.md) moved decoding into a program of its own.
[ADR-0055](0055-the-picture-decoder-is-locked-in-on-linux.md) locked that program in on Linux, and left macOS as before
(#148).

macOS has a sandbox (Seatbelt). A program can enter it with `sandbox_init`, which needs `unsafe` code, or be started
inside it with `/usr/bin/sandbox-exec`, which needs none. Both are marked as deprecated, but browsers and Apple's own
services still use the sandbox.

A memory limit as on Linux does not exist on macOS. Measured on the macOS CI runner (Apple silicon) in 2026: a freshly
started program cannot set `RLIMIT_DATA` or `RLIMIT_AS` below 448 GiB, with or without `MallocNanoZone=0`. Every
smaller value is refused with `EINVAL`.

## Decision

This narrows ADR-0029, ADR-0041 and ADR-0055. On macOS, the consequence "The system does not lock the program in yet" no longer
holds.

- The app starts the program with `sandbox-exec -D PROGRAM=<path> -p <rules> <path> --decode-a-picture <kind>`.
  `alkanet_pictures_helper::command` builds this, and the app and the tests use it, so the tests prove the real way
  in. It is the only other program that the app starts: `sandbox-exec` starts the app itself again, inside the sandbox.
- The rules are `src/pictures/adapters/helper/src/macos.sb`. They begin with `(deny default)`, import nothing, and
  allow only: starting and reading the program itself, and reading the system libraries that a program needs to start.
  There is no network, no `mach-lookup`, no writing, no `process-fork` and no shared memory.
- The path of the program is made real first (`/var` is `/private/var`), and passed as a parameter, never as text
  inside the rules. A path with `"` or `\` is refused.
- It fails closed. If `sandbox-exec` is missing, the program is missing. The program checks that it cannot read
  `/private/etc/hosts`, which the rules never allow; if it can see that file, it decodes nothing.
- The memory: the app reads the memory of the program (`proc_pid_rusage`, through the `libproc` crate, safe) every
  5 ms while it waits for the answer, and stops the program when it uses more than the limit of its job. The picture is
  then too large.

## Consequences

- On macOS, a picture that takes over the program cannot read or write the files of the person, use the network or
  start programs.
- The memory watch is softer than a limit of the system: between two looks, a program can take more for a moment. It
  is stopped at the next look.
- The system libraries stay readable, because the sandbox comes from outside. They are public files.
- If Apple removes `sandbox-exec`, pictures are refused, never decoded without the sandbox.
- Windows behaves as before, until #148 is done for it.

## Alternatives

- **`sandbox_init` inside the program.** Rejected, because it needs `unsafe` code.
- **No memory watch.** Rejected by the owner: only the time limit would stop a program that fills the memory.
- **An undocumented call of the system for a memory limit.** Rejected, because it needs `unsafe` code and can break
  with any update of macOS.
