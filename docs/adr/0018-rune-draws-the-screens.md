# 0018. Rune draws the screens

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `rune_stays_in_screens`, `rune_is_built_without_extras`, `phone_builds_are_checked`

## Context

We want one app in Rust for desktop and phones, without a browser engine. The research is in
[docs/research/09](../research/09-rune-and-dependencies.md).

## Decision

- Screens use [Rune](https://github.com/anomalyco/rune), pinned to one commit.
- Only `ui` parts and `src/apps` may depend on it.
- Default features are off, because they include developer tools, a browser view, media players and more. The
  root `Cargo.toml` names the features that every screen needs. A program names the few that only it needs,
  such as the desktop window and sound.
- Builds for phones get none of Rune's developer tools, browser or media players. A release APK has no
  permission, is not debuggable, has no class that opens connections, and no inspection socket. The Kotlin host
  and the build tool come from the pinned commit. `cargo xtask android` checks this in CI.
- Developer tools are behind the feature `tools` of the desktop app, which is off by default.
- A `ui` part gets its data through an interface, such as `Backend` in `src/messaging/ui`. It opens no
  connections and holds no keys.
- Screens are tested without a window: a test finds elements by key, clicks and types.

## Consequences

- Rune is young, has no releases and changes quickly. Updating the pin is work, and only a few folders are
  affected.
- It brings about 50 crates, nearly all its own, and takes minutes to compile once.
- Tests without a window do not show whether a graphics driver works. Somebody has to open the app on each
  system before a release.

## Alternatives

- **A web view.** Rejected, because it brings a browser engine and its attack surface.
- **A native app for each system.** Rejected, because five apps would drift apart.
