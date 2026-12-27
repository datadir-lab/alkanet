# Alkanet

A private, resilient messenger with no central point of control. It is designed to work over the
internet, nearby links and radio, and to show people who can read what.

> **Status: early prototype.** Two people can chat, end-to-end encrypted, through a relay, and their
> chats are saved, locked with a passphrase. Tor is optional and has only been tested on a private network.
> Nothing here has had an outside security review. Do not rely on it for your safety.

## Try it

You need Rust and [`protoc`](https://protobuf.dev/installation/). The first build takes several minutes.

```sh
cargo run --package alkanet-apps-relay                    # a relay on this computer
cargo run --package alkanet-apps-desktop -- target/ana    # in a second terminal
cargo run --package alkanet-apps-desktop -- target/ben    # in a third terminal
```

The relay prints a line that starts with `people enter:`. Copy the address after it into both windows.
In one window choose "Invite someone", and paste the invite into the other with "Use an invite". Then accept in the
first window.
Each folder holds one identity and its chats, encrypted with the passphrase that you choose.

### With Tor

Relays do not see your IP address if they have an onion address. Add this to the settings of the Tor program next
to the relay, and restart it. Tor then writes the address into `hostname` in that folder.

```text
HiddenServiceDir /var/lib/tor/alkanet/
HiddenServicePort 4600 127.0.0.1:4600
```

The relay needs a key that stays the same. `cargo run --package alkanet-apps-relay -- new-key` prints a secret one.
Keep it in the variable `ALKANET_RELAY_KEY` of the relay, and show it to nobody. The relay then always prints the same
public key after `#`.

The app starts its own Tor program if the Tor plugin is installed:

```sh
cargo xtask plugins target/debug
```

It downloads the official program once and checks it. Without the plugin, everyone needs a running Tor program,
version 0.4.9.13 or later. Earlier ones can mix paths that must stay apart.

Enter the relay as `<address>.onion:4600#<key>`, or with both addresses as
`relay.example:4600,<address>.onion:4600#<key>`. The app uses port 9050. If your Tor listens
elsewhere, set `ALKANET_TOR_PORT`, for example to 9150 for Tor Browser.

## What we are building

- **Always encrypted.** Native chats have no unencrypted option.
- **A choice of routes.** Tor by default, with direct, nearby and LoRa radio modes. If no route meets
  your chosen protection, the message waits.
- **Honest indicators.** Bridges, bots and reduced protection are always visible.
- **Replaceable relays.** Relays store and forward ciphertext, and anyone can run one.
- **A small core.** Rust crates and an SDK that others can build on. Our own apps only consume them.
- **Plugins.** Themes, stickers, bots, bridges and workplace features stay out of the lean version.

Planned platforms: Windows, macOS, Linux, Android and iOS.

## Read more

- [Architecture design](docs/specs/2026-12-25-architecture-design.md) (draft)
- [Roadmap](https://github.com/datadir-lab/alkanet/milestones)
- [Research](docs/research/README.md)
- [Decisions](docs/adr/README.md) and [guardrails](docs/guardrails/README.md)
- [Contributing](CONTRIBUTING.md)
- [Reporting a security problem](SECURITY.md)

## Licence

[AGPL-3.0-or-later](LICENSE), with [additional permissions](LICENSE-EXCEPTIONS.md) for app stores and
plugins. The [name and logo](TRADEMARK.md) are not covered.
