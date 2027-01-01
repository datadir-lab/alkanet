# Identity

## Purpose

How people find each other without accounts, phone numbers or a directory.

## Public interface

- `Account`: what we know about someone's devices. `meet` starts from a trusted invite, `learn` judges news, and
  `devices` says whom to write to.
- `Own`: our own account. `Introduction` and `Meeting`: how two accounts show themselves when a chat starts.
- `Proof`, `Term`, `DeviceList`, `Device`: what the recovery key, the main device and each device sign.
- `Phrase`: the recovery phrase, 12 words from the EFF list. `create` takes only random bytes, `read` refuses
  anything that is not exactly a phrase, `words` is the only way to see it, and `key` gives the recovery key
  ([ADR-0068](../../docs/adr/0068-the-recovery-phrase-is-12-words-from-the-eff-list.md)).
- `Invite`: lets one person write to us. `to_text` and `from_text` turn it into a line of text and back.
- `PublicAddress` and `Card`: let anyone ask someone, with keys that their account signed.

## Rules

- Only the recovery key names the main device, only the main device lists devices, and each device agrees itself
  ([ADR-0022](../../docs/adr/0022-one-account-separate-devices.md)).
- News may come from anyone, in any order. Two valid statements that contradict each other block the account.
- Both sides sign the keys of the invite, so nobody can stand in between
  ([ADR-0025](../../docs/adr/0025-people-sign-how-they-met.md)).
- A card counts only for the account and the mailbox in the address
  ([ADR-0038](../../docs/adr/0038-public-addresses-show-weekly-keys.md)).
- An invite works for one person, until its end, and the mailbox in it is used for nobody else.
- Whoever sees an invite first can use it, so it needs a trusted channel. People compare codes
  afterwards to be sure.

## Tests

`cargo test --package alkanet-identity-core`. `tests/attacks` holds the attacks from
[docs/threats](../../docs/threats/README.md), and tries random ones with every key that was ever stolen.
`tests/e2e/tests/attacks` runs the same attacks with real signatures: `cargo test --package e2e-tests --test attacks`.
