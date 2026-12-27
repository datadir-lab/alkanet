# Tor plugin

## Purpose

Brings the official Tor program, so that private mode works without installing anything else.

## Public interface

- `tor.sha256`: the archive of the Tor Project for each system, with its hash.
- `key.asc`: the key that the Tor Project signs its releases with.
- `plugin.toml`: what the plugin is.

`cargo xtask plugins <folder>` puts the program into `<folder>/plugins/tor`, where the app in `<folder>` looks for it.
Without that folder, the app uses a Tor program that already runs.

## Rules

- It contains no code, and is the only plugin with a native program
  ([ADR-0029](../../docs/adr/0029-the-tor-plugin-brings-a-pinned-program.md)).
- The app decides which files it accepts, in `src/routes/adapters/tor/programs.sha256`.
- To raise the version:
  1. Copy the new lines for the same systems from `sha256sums-signed-build.txt` in
     `https://dist.torproject.org/torbrowser/<version>/` to `tor.sha256`.
  2. Run `cargo xtask tor-release`. It fails if the Tor Project did not sign them.
  3. Unpack each archive, and put the hashes of the same files into `programs.sha256`.
  4. Change the version in `plugin.toml`, and run the tests.

## Tests

- `cargo xtask tor-release` checks the signature.
- `cargo test --package alkanet-routes-tor` tests that nothing else is started.
- `cargo test --package tor-tests` uses it on a private network.
