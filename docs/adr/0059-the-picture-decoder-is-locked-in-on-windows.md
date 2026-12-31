# 0059. The picture decoder is locked in on Windows

- **Status:** Accepted
- **Date:** 2026-12-31
- **Enforced by:** `the_decoder_is_locked_in_on_windows`, `the_cage_keeps_every_lint`

## Context

[ADR-0041](0041-pictures-are-decoded-in-their-own-program.md) moved decoding into a program of its own, and
[ADR-0055](0055-the-picture-decoder-is-locked-in-on-linux.md) locked that program in on Linux. On Windows a picture
that takes the program over can still read and write the files of the person, use the network, start programs and use
as much memory as the system gives it (#148).

A Windows program cannot take these rights away from itself well enough. The app has to start it inside the lock: in a
job object, which limits memory and processes, and in an AppContainer, which has no access to the files of the person
and no network. That needs system calls that the standard library and the safe crates do not offer:

- `std` can start a process with extra attributes only on nightly Rust (`raw_attribute`, rust-lang/rust#114854).
- `win32job` has no limit for the memory of one process or for the number of processes.
- No mature safe crate starts a program in an AppContainer.

So this needs `unsafe` code, which `docs/guardrails/rust.md` rule 1 and the workspace lints forbid.

## Decision

This narrows ADR-0041, ADR-0055, [ADR-0006](0006-vertical-slices.md) and `docs/guardrails/rust.md` rules 1 and 5, for
one crate only.

- **The cage.** `src/pictures/adapters/cage` (`alkanet-pictures-cage`) is the only crate with `unsafe` code, only for
  the system calls below, only on Windows, through `windows-sys`. On other systems it is empty. Its interface is safe:
  `start(program, arguments, memory)` and `check(memory)`.
- **One way to start the program.** `alkanet-pictures-helper` starts it with `start(program, arguments, kind)` on every
  system, and the app and the escape test use only that. On Windows it calls the cage. On Linux it keeps the plain
  `Command` of ADR-0055.
- **The job**, one for each picture, created by the app, which holds its only handle:
  - committed memory of the process at most what the program needs to start and 64 MiB to show or 512 MiB to clean,
    the same numbers as `RLIMIT_DATA` on Linux;
  - one process; killed when the job closes, so when the app stops waiting or ends; no error dialog;
  - no access to the desktop, display settings, the clipboard, global atoms, other programs' handles, system
    parameters, or logging off.
  - Breaking away is never allowed.
- **The AppContainer** `alkanet.picture-decoder`, with no capabilities. Its profile is created once and then reused,
  because Windows does not start a program in an AppContainer without one (the SID alone failed with "file not found"). A low-integrity token alone would still read the person's files; a
  less privileged AppContainer would need extra rights on system files.
- **Created inside, never moved in.** `CreateProcessW` gets `PROC_THREAD_ATTRIBUTE_JOB_LIST`, `SECURITY_CAPABILITIES`,
  `HANDLE_LIST` (only its input and output pipes are inherited) and `CHILD_PROCESS_POLICY` (no child processes, not
  even through a broker), no window, and arguments quoted by the Windows rules. No code of the
  program runs outside the lock. Its environment holds only where the system and the person's folders are
  (`SystemRoot`, `USERPROFILE`, `APPDATA`, `LOCALAPPDATA`, `TEMP`, `TMP`): Windows needs them to set up the
  AppContainer, and an empty one fails with `ERROR_ENVVAR_NOT_FOUND`. Nothing else, such as `PATH`.
  Windows 10 1607 or newer is needed; older systems fail to create it.
- **A desktop of its own.** Windows stops a program at start-up (`STATUS_DLL_INIT_FAILED`) if it may not use its
  window station and desktop. The app creates one hidden window station and desktop for each of its runs, which only
  this AppContainer and the person who runs the app may use, and starts every decoder there. The person's desktop, screen and windows stay
  closed to it. Creating the desktop switches the app to the new window station for one call and back at once.
- **Its program file.** The AppContainer must be able to read and run the program. If the file does not already allow
  it, the app adds one entry to that one file: read and run, for this AppContainer only. Never the folder, never all
  AppContainers. If the entry cannot be added and the file is not readable, the system refuses to create the program.
- **Fail closed.** If any step in the app fails, nothing is decoded, and the app hears that the program is missing.
  Before it reads the first byte, the program checks that its token is an AppContainer and that its job is at least as
  strict as above. Otherwise it refuses every picture.
- **Guardrails for `unsafe`.** The cage has its own lints: the workspace lints copied, `unsafe_code = "deny"` instead of
  `forbid`, and `clippy::undocumented_unsafe_blocks = "deny"`. Each `unsafe` block has an `allow` with a reason and a
  `// SAFETY:` comment directly above. Each handle, SID, access list and attribute list is owned by a value that frees
  it. Only the helper may depend on the cage; that is the one exception to the rule that adapters do not use each other.
  `windows-sys` is added at a version already in `Cargo.lock`, with only the features it needs.

## Consequences

- On Windows, a picture that takes over the program can use its memory and write an answer, which the app checks as
  before. It cannot read or create the person's files, use the network, loopback included, start programs or commit
  more memory than its job allows.
- A bug in the cage is a memory bug in the app that holds the keys. The cage stays small, and every block says why it
  is sound.
- The entry on the program file and the profile (a registry entry and an empty folder) stay after the app ends. They
  name the app, never a person or a picture.
- A machine with a manual loopback exemption for this AppContainer weakens only the network part.
- Linux behaves as in ADR-0055, and macOS as in ADR-0058. The launch function `start` serves all three.

## Alternatives

- **Assign the program to the job after it starts.** Rejected: its first instructions would run outside the job.
- **A restricted token, as Chromium's lockdown level.** Rejected for now: it needs an impersonation token and a change in
  the program. It is the fallback if locked-down machines cannot grant the entry.
- **A less privileged AppContainer.** Rejected for now: system files would need extra entries.
- **Wait for `raw_attribute` in stable Rust.** Rejected: there is no date, and Windows would stay open until then.
- **Write the `unsafe` code in the helper.** Rejected: the workspace forbids it, which an inner `allow` cannot override,
  and a separate crate keeps it small and visible.
