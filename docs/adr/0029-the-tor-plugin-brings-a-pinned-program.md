# 0029. The Tor plugin brings a pinned native program

- **Status:** Accepted
- **Date:** 2026-12-27
- **Enforced by:** `only_the_pinned_tor_is_started`

## Context

People had to install and start Tor themselves. Tor cannot run in the sandbox of
[ADR-0019](0019-all-plugins-run-in-one-sandbox.md), because it is a native program that needs the network. Arti, the
Tor Project's version in Rust, would add at least 271 crates to our app. The official program adds none.

## Decision

- `plugins/tor` names the official Tor program for each system, by version and hash. It contains no code. It is an
  exception to ADR-0019, and the only one. Plugins from others can never bring native programs.
- The app itself holds the hashes of the files that it accepts, in `src/routes/adapters/tor/programs.sha256`. A plugin
  cannot change them. Before each start, its folder must hold exactly these files. An additional file is refused as
  well, because a program can load what lies next to it.
- `cargo xtask tor-release` checks our hashes against the list that the Tor Project signed. CI runs it for each
  change, and the daily run fails when a newer version is out.
- Only `src/routes/adapters/tor` starts a program of somebody else. The one other exception is the app itself: to decode
  a picture, it starts its own file again with one fixed argument
  ([ADR-0041](0041-pictures-are-decoded-in-their-own-program.md)).
- Tor starts when it is needed first, again if it crashes, and stops
  with the app. If the app crashes, Tor notices it and stops.
- Tor gets all settings as arguments, and connects only to onion services. The app still decides about modes and
  waiting ([ADR-0013](0013-messages-wait.md), [ADR-0026](0026-tor-only-to-onion-relays.md)).

## Consequences

- People can remove the plugin. The app then looks for a Tor program that already runs, or messages wait.
- We have to follow new versions of Tor quickly, because they fix vulnerabilities.
- Tor writes its own files, which are not sealed ([ADR-0021](0021-saved-data-is-sealed.md)). They show that and when Tor
  was used, and its first relays, but no onion services. They have to stay: new first relays at each start would
  make people easier to find.
- Whoever can write to the folder of the app can replace the app as well. The hash does not protect against that.
- Android has to include the program in the app. iOS cannot start programs, and needs another way.

## Alternatives

- **Arti in the app.** Rejected for now, because of its many crates. Its WebAssembly version, for the sandbox, is not
  tested by its authors.
- **Building Tor ourselves.** Rejected, because then nobody else signs it. The Tor Project's builds are reproducible.
- **Asking people to install Tor.** Stays possible, but few would do it.
