# Plugin system

- **Status:** Accepted design, not built
- **Date:** 2026-12-26
- **Decisions:** [ADR-0019](../adr/0019-all-plugins-run-in-one-sandbox.md),
  [ADR-0020](../adr/0020-plugin-sdk-licence.md)

This replaces the description of client plugins in
[section 9 of the architecture design](2026-12-25-architecture-design.md#9-plugins). Transports, bridges and
bots stay as described there.

## 1. Goals

- Most of what people see beyond a plain chat is a plugin: notifications, themes, stickers, search.
- Our own plugins get no privileges. If ours can be built, so can anyone's.
- Writing a plugin is easy: one command creates it, one command checks it, and a test runs in milliseconds.
- A person sees what a plugin may do before it runs, in a sentence.

**Not goals:** plugins in native code, plugins that change encryption or security screens, payments.

## 2. What is a plugin, and what is not

| Built into the app | Plugin |
|---|---|
| Keys, encryption, storage | Notifications |
| Routes, waiting, modes | Themes and sticker packs |
| Contacts, chats, message states | Search, reminders, polls, translations on the device |
| Security indicators and warnings | Workplace features |
| Installing and stopping plugins | |

Turning every plugin off leaves an app that still sends, receives and warns.

## 3. How it runs

```text
app process                       plugin process, no permissions
  host: permissions, limits  <->    one WebAssembly instance per plugin
  draws what a plugin describes     no files, network, clock or randomness
```

- One separate process holds the interpreter ([wasmi](https://github.com/wasmi-labs/wasmi)). The operating
  system denies it files, network and other processes. A bug in the interpreter therefore ends there.
- An interpreter is slower than a compiler, but also works where new machine code is forbidden, such as iOS.
- Each plugin has its own memory. Plugins cannot see or call each other.
- Limits on instructions, memory, message size and stored data. A plugin that exceeds one is stopped, and the
  person is told. Chats go on.
- Host and plugin exchange messages with a version. There are no shared pointers and no other imports.

Only the interface is stable, not the crates behind it. A version of the interface is supported for at least
one year after the next one appears.

## 4. Interface

| Direction | Examples |
|---|---|
| App to plugin | started, message arrived, button pressed, setting changed, timer reached |
| Plugin to app | show a notification, describe a panel, store a value, offer a reply for the person to send |

- A plugin describes its interface as data: text, lists, buttons, fields. The app draws it, always inside a
  frame that names the plugin. Security indicators stay outside this frame.
- Images are decoded by the app, not the plugin.
- A plugin offers text to send. The person sends it.

## 5. Permissions

| Permission | In words | Together with network |
|---|---|---|
| `read-messages` | Can read messages in the chats you choose | Never |
| `notify` | Can show notifications | Yes |
| `suggest` | Can write into the message field, but not send | Yes |
| `store` | Can save its own data, encrypted, up to a limit | Yes |
| `timer` | Can run at a chosen time | Yes |
| `network:<host>` | Can contact this address, through the route of the chat's mode | - |

- Reading and network never come together, in one plugin or through stored data of two.
- `suggest` and `read-messages` together let a plugin put one chat's text into another. The app shows the text
  before it is sent, and does not hide this risk.
- New permissions in an update need a new approval. Until then the old version keeps running.
- Never available: keys, the contact list, security screens, other plugins, sending.

### Example: notifications

The default plugin has `notify` only. It receives "a message arrived in a chat", without text or name. Showing
the text needs `read-messages`, which the person can grant. The operating system then sees that text too, and
the question says so.

## 6. One folder for each plugin

```text
plugins/
  sdk/                 what plugins import: interface and conveniences (alkanet-plugin-sdk)
  test-kit/            the pretended app for tests (alkanet-plugin-test-kit)
  template/            a real plugin that works and is tested like the others
  notifications/
    AGENTS.md          purpose, pitfalls, and rules shared with every plugin
    CLAUDE.md          points to AGENTS.md
    README.md
    plugin.toml        name, version, interface version, permissions with a reason for each
    Cargo.toml         its own workspace and lockfile
    src/
    tests/             rules, conversations with a pretended app, hostile input
    docs/adr/          its decisions, starting with those of the template
    docs/guardrails/   what is checked, and where
    lefthook.yml
```

It mirrors this repository, so an agent or person who knows one knows the other, and a folder can move to its
own repository unchanged.

`src/sdk` is something else: it is for people who build their own app from our crates.

Checks for each plugin:

- Its only dependencies from Alkanet are the SDK, and the test kit for tests. Nothing in `src/` depends on a
  plugin. The host in `src/plugins` uses the SDK for the types of the interface.
- It does not depend on another plugin.
- Files from the template are present. Shared rules are unchanged; a plugin may add rules, never remove them.
- `plugin.toml` lists exactly the permissions that the built file uses. Unused ones fail too.
- The limits on size and complexity of [ADR-0007](../adr/0007-small-simple-code.md) apply.

One checker does this for our plugins and for others.

## 7. Working on a plugin

| Command | What it does |
|---|---|
| `cargo alkanet new <name>` | Copies the template, and fills in the name |
| `cargo alkanet check` | Format, lints, tests, folder rules, permissions |
| `cargo alkanet try` | Opens the app with pretended chats and this plugin, and reloads it on change |
| `cargo alkanet pack` | Builds the same file every time, and prints its hash |

The test kit pretends to be the app, without a window or network:

```rust
let mut app = PretendApp::with(Notifications::default());
app.message_arrives("Ben");
assert_eq!(app.notifications(), ["New message"]);
```

It also has ready-made checks that every plugin runs: hostile input, too much input, missing permissions, and
an app of an older version.

## 8. Sharing plugins

A file `name.alkanet-plugin` contains the WebAssembly file, `plugin.toml`, the licence and a signature. It can
be sent as a file and works without any marketplace.

Later, a list in a Git repository names plugins from any Git host:

- An entry holds the source address, the commit, the hash of the built file, and the author's key.
- Entries are only added. A withdrawn version gets a second entry that blocks it, with a reason.
- The list is signed. Apps fetch all of it, so nobody learns which plugin a person looks at.

| Label | Meaning |
|---|---|
| Included | Built from this repository |
| Verified | We rebuilt this version from its source, got the same file, and a person read the changes |
| Listed | The checks passed. Nobody read it |
| Unlisted | From a file or address. The app asks more clearly |
| Blocked | Stopped, with the reason |

- A label belongs to one version, not to an author. A new version starts as Listed.
- Verified does not mean safe, and the app does not say so.

## 9. Order

1. Interface, manifest and permissions as crates without I/O, with vectors
2. Interpreter and limits, in the app process, for tests only
3. SDK, test kit and `plugins/template`, with the checker
4. Separate process on each desktop system, with hostile test plugins
5. `plugins/notifications`, installed by default. Plugins are now available in the app
6. Themes and sticker packs
7. Installing from a file, then the list

No plugin runs in a released app before step 4.

## 10. Open questions

- How well each system can restrict the process. Android has isolated services. iOS does not allow
  another process, so there only the interpreter and its limits protect the app.
- Whether app stores accept plugins that are installed later. Included ones are not affected.
- Notifications while the app is closed. A plugin cannot run then, and phones have rules of their own.
