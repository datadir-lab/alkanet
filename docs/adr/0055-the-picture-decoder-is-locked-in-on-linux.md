# 0055. The picture decoder is locked in on Linux

- **Status:** Accepted
- **Date:** 2026-12-30
- **Enforced by:** `the_decoder_is_locked_in_on_linux`

## Context

[ADR-0041](0041-pictures-are-decoded-in-their-own-program.md) moved decoding into a program of its own, without keys,
chats or settings. It said that the system does not lock that program in yet: a picture that takes it over can still
read the files of the person, use the network, start programs and use as much memory as the system gives it.

Linux can take these rights away from a program by itself, without `unsafe` code: a memory limit, `no_new_privs`,
Landlock for files and the network, and seccomp for system calls. macOS and Windows need other ways (#148).

## Decision

This narrows ADR-0041. On Linux, the consequence "The system does not lock the program in yet" no longer holds.

- The app tells the program what it is started for: `--decode-a-picture show` or `--decode-a-picture clean`. The
  program does no other job.
- Before it reads the first byte, still with one thread, the program locks itself in, in this order:
  1. A memory limit, `RLIMIT_DATA`: what it uses at the start, and 64 MiB to show or 512 MiB to clean.
     `RLIMIT_AS` would also count the whole app and the stacks.
  2. `no_new_privs`, so that it cannot gain rights again.
  3. Landlock: no file at all, and no TCP bind or connect where the system has Landlock ABI 4 or newer.
  4. seccomp, for all threads: only reading the picture (descriptor 0), writing the answer and errors (1 and 2),
     closing, memory, waiting, time, randomness, signal masks and the end. Any other system call stops the program.
- It fails closed. If the memory limit or seccomp cannot be applied, it decodes nothing, and the app hears that the
  program is missing. Without Landlock, seccomp still refuses files and the network, and that counts as locked.
- The crates are `landlock` (by the Landlock authors), `seccompiler` (from Firecracker) and `rustix`, on Linux only.

## Consequences

- On Linux, a picture that takes over the program can only use its memory and write an answer, which the app checks as
  before.
- A system call that decoding needs and the list lacks stops the program. The picture is then refused, and nothing hangs.
- Photos with more than 64 million pixels were refused before. A photo near that size needs most of the 512 MiB.
- macOS and Windows behave as before, until #148 is done for them. The tests are Linux-only until then.

## Alternatives

- **`RLIMIT_AS` as the memory limit.** Rejected, because the address space holds the whole app and thread stacks, so
  the number would say little about what a picture can take.
- **Only seccomp.** Rejected, because Landlock also keeps out files if the list ever grows.
- **A container or a separate user.** Rejected, because it needs rights or settings that a normal app does not have.
