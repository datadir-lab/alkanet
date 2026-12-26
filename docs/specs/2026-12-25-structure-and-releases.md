# Structure, supported systems and releases

- **Status:** Approved by the owner, except the open decisions in section 8
- **Date:** 2026-12-25
- **Extends:** [Architecture design](2026-12-25-architecture-design.md)

**Decided** by the owner: Windows, macOS, Linux, Android and iOS, with older Android phones kept useful.
Numbers for size and speed are starting points, not measurements.

## 1. Whole repository

```text
src/                      one folder per capability, see section 2
plugins/                  one folder per plugin, and the SDK for them
tests/
  architecture/           rules that cross crates
  e2e/                    real clients and relays talking to each other
  support/                simulated network, clock and relays
  devices/                checks run on real phones and computers
  fuzz/                   one target per parser of untrusted bytes
packaging/
  windows/ macos/ linux/ android/ ios/ relay/
xtask/                    all automation
docs/
  adr/ guardrails/ protocol/ research/ specs/ guides/
.github/                  workflows, forms and update settings
```

## 2. Slices

```text
src/
  envelope/               message format, codec, size classes
  crypto/                 the only cryptographic code
  identity/               devices, keys, verification, contacts
  messaging/              send, receive, store and show messages
  groups/                 one encrypted chat with several people
  spaces/                 communities with several chats, roles and rules
  routes/                 modes and fallback; Tor, direct, file, Bluetooth, LoRa
  relays/                 mailboxes, for client and server
  plugins/                manifest, permissions, sandbox
  packs/                  pack container, themes, stickers
  design/                 shared colours, type and components
  sdk/                    stable interface for other developers
  apps/                   desktop/ android/ ios/ relay/ cli/
```

A folder is created with its first code, never empty in advance.

### Inside a slice

```text
src/messaging/
  README.md               Purpose, Public interface, Rules, Tests
  core/                   crate alkanet-messaging-core, no I/O
    src/
      lib.rs              the public interface and nothing else
      send.rs             one file or folder per action, tests beside it
      receive.rs
      expire.rs
  adapters/
    sqlite/               crate alkanet-messaging-sqlite
  ui/                     crate alkanet-messaging-ui
    src/
      conversation.rs
      composer.rs
```

Code inside a crate is grouped by what it does, such as `send`, not by kind, such as `models` or `utils`.

### Inside a phone app

```text
src/apps/android/         crate alkanet-apps-android, puts the slices together
  shell/                  small Kotlin project: notifications, background work, permissions
src/apps/ios/             crate alkanet-apps-ios
  shell/                  small Swift project: the same for iOS
```

Shells contain no rules about messages, routes or protection. Those stay in `core`, so every system behaves
the same.

## 3. Supported systems

| System | Oldest version | Processors | Reason |
|---|---|---|---|
| Android | 8.0 (API 26) | ARM 64-bit and 32-bit | Rune's default; about 99% of devices |
| iOS | 15 | ARM 64-bit | The version Rune builds for; includes the iPhone 6s |
| Windows | 10 | x86 64-bit, ARM 64-bit | Rust's minimum |
| macOS | 13 | Apple and Intel | Rune's default |
| Linux desktop | glibc 2.35, such as Ubuntu 22.04 | x86 64-bit, ARM 64-bit | Rune needs Vulkan graphics |
| Relay and command line | Any 64-bit Linux | x86 64-bit, ARM 64-bit | Static build, no graphics |

- Android 7 is an experiment without a promise. It depends on Rune.
- 32-bit Windows, 32-bit Linux and iOS before 15 are not supported.
- Support for a version ends only in a new major version, and is announced at least six months before.

## 4. Old phones

Two ways to keep one useful:

1. **As a phone.** The same app, light enough to run well.
2. **As a node.** A spare phone on a charger becomes a relay, or joins a LoRa device to the network.

| Limit on the reference phone (Android 8, 2 GB memory, 32-bit) | Proposed |
|---|---|
| Download size | 40 MB |
| Memory while showing a chat | 150 MB |
| Start to usable chat list | 3 seconds |
| Battery in the background | 2% a day in Private mode |

- Limits are checked on a real phone, and a release does not go out when one is exceeded.
- Effects and animations switch off on weak graphics chips. Everything still works without them.
- Tor and 32-bit speed of encryption are the biggest unknowns, so they are measured first.
- A phone without security updates can be broken into in ways the app cannot prevent. The app says so once,
  plainly, and suggests using it as a node or for less sensitive chats.

## 5. What we release

| Product | Form | Where |
|---|---|---|
| Windows app | Installer and portable zip | Website, GitHub, winget |
| macOS app | Notarised DMG | Website, GitHub, Homebrew |
| Linux app | Flatpak, AppImage, deb | Flathub, GitHub |
| Android app | APK per processor, app bundle | Website, F-Droid, Google Play |
| iOS app | App Store build | TestFlight, App Store |
| Relay | Static program, container image, deb | GitHub, container registry |
| Command line | Static program | GitHub |
| SDK | Crates | crates.io |
| Protocol | Description and test vectors | With each release |

- **Channels:** `beta` for volunteers and `stable` for everyone. No separate nightly downloads.
- **Versions:** all apps share one version. The SDK has its own, because developers depend on it. The
  message format has its own number, and apps say which ones they speak.
- **Every release has** signatures, checksums, an SBOM, a changelog and build instructions that give the
  same result where the system allows.
- **Updates** are signed and cannot go back to an older version. Store builds update through the store.
- **The lean app is the standard download.** Workplace features are plugins, not a second app.

### Order

1. Command line and relay
2. Desktop and Android beta, from the website and GitHub
3. F-Droid, Flathub and Google Play
4. iOS beta, then the App Store
5. SDK on crates.io, once its interface is stable

## 6. What each system limits

| System | Limit | Consequence |
|---|---|---|
| iOS | Apps cannot stay connected in the background | Messages arrive late, or through Apple's push service, which learns when a device is notified. People choose. |
| iOS | Store terms conflict with the AGPL | Covered by an [additional permission](../../LICENSE-EXCEPTIONS.md) |
| Android | Phone makers stop background apps | A visible permanent notification keeps the connection open. Push stays optional. |
| Android | Google is introducing developer verification outside its store too | An owner decides who registers, or people face extra steps |
| Windows | Unsigned installers show warnings | Needs a signing certificate and a legal identity |
| macOS | Apps must be notarised | Needs an Apple developer account |

## 7. Testing on systems

| When | Where |
|---|---|
| Every change | Linux and Windows; macOS when GitHub has one available; Android and iOS builds |
| Every day | Oldest supported versions in emulators and virtual machines |
| Before a release | Real devices: Android 8 32-bit, a recent Android, iPhone 6s or 7, a recent iPhone, an old laptop without a graphics card, Raspberry Pi |

## 8. Decisions for the owner

- Who registers with Apple, Google and Microsoft, since the name becomes public
- Whether Google Play and Apple's push service are acceptable as options

## Sources

- [Rust platform support](https://doc.rust-lang.org/stable/rustc/platform-support.html)
- [Android versions in use](https://apilevels.com/)
- [Devices supported by each iOS version](https://en.wikipedia.org/wiki/IOS_version_history)
- [Android developer verification](https://www.androidauthority.com/google-android-advanced-flow-sideloading-rollout-begins-3700073/)
- Rune's own defaults, read in its source at `fe9b5cfd`
