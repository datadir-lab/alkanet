# Code to scan, version 1

When two people compare codes together (ADR-0031), each screen shows its own code as a QR code above the
digits. The other device scans it instead of typing the digits. The reference is `scan_text` and
`Client::compare_scanned` in `src/messaging/core/src/checking.rs`.

## Content

The QR code holds this text, and nothing else:

```text
ALKANET-CHECK-1:<30 digits>
```

- `ALKANET-CHECK-` marks a code of ours. `1` is the version, and `:` ends the marker.
- The digits are the code of the account, as the app shows it, without spaces.
- Example: `ALKANET-CHECK-1:051793382061447902153886214093`.

## What it must never hold

A name, an account key or any other key, an address, a relay, a mailbox, a device, a time or anything that
links to other accounts. Another messenger once put identifiers in its QR code, and people posted
screenshots of it. More content needs a new version and a new decision.

## Reading a scan

1. A text that does not start with exactly `ALKANET-CHECK-1:`, or has anything but digits after it, is no
   code: the result is "not a code" and nothing is saved. That covers web links, Wi-Fi codes and later
   versions.
2. Otherwise the digits are compared like typed ones: our own code, too few or too many digits, digits
   written in a chat, different digits and the same digits give the same results as typing them.
3. The same digits are saved as a check in person. The saved format does not change.

## Picture

- Correction level Q (M is the least allowed), dark modules on a light ground in every theme, and a quiet
  zone of 4 modules.
- The text fits version 3, 29 by 29 modules. The desktop app draws 7 screen points per module.
- It is shown only for a comparison together, never for one in a call.
