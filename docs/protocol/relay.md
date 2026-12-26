# Relay protocol, version 1

A client sends a request, and the relay answers with one response. Each has a 4-byte length in front, at
most 80,100. Numbers are big-endian, and "sized" means a 4-byte length followed by that many bytes. The
reference is `src/relays/core`.

Every request and response starts with the version, `1`, and its kind, one byte each.

| Request | Kind | Content |
|---|---|---|
| Open a mailbox | 1 | Address (32), secret (32) |
| Drop off an envelope | 2 | Envelope (sized) |
| Next envelope | 3 | Address (32), secret (32), then `0`, or `1` and the number of the finished envelope (8) |

| Response | Kind | Content |
|---|---|---|
| Done | 1 | |
| Envelope | 2 | Number (8), envelope (sized) |
| Empty | 3 | |
| No access: no such mailbox, or a wrong secret | 4 | |
| Full | 5 | |
| Expired | 6 | |
| Malformed | 7 | |

- The first request for an unused address creates the mailbox and sets its secret.
- An envelope is deleted when its reader finishes it, when it expires, or after 14 days by default.
- Dropping off the same envelope again while it waits changes nothing, so clients can safely repeat.
- The protocol has no encryption of its own. Over a direct connection, an observer sees what the relay sees.
