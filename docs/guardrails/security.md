# Security

## Rules

1. Keep a message waiting rather than sending it with less protection (ADR-0013).
2. For anything that lets someone in, such as linking or recovery, write the attack first. List it in
   `docs/threats/README.md` with its tests, its issue, or why it is not solved (ADR-0023).
3. Say what is unverified. Passing tests is not a security review.
4. Never write your own cryptographic primitives (ADR-0016).
5. Put no real messages, contacts, keys, addresses or personal paths in code, tests, logs or issues.
6. Do not send issues, pull requests or security reports to other projects. A person does that.
7. Report a vulnerability as `SECURITY.md` says, never in a public issue.
8. Changes to cryptography, test vectors or guardrails go in their own pull request and need an owner.

## Decisions to know

| Topic | ADR |
|---|---|
| Account signatures need both methods | ADR-0024 |
| People check each other's accounts when they meet | ADR-0025, ADR-0031 |
| Nobody becomes a contact before a person agrees | ADR-0030 |
| Private mode uses only Tor, and only onion relays | ADR-0026, ADR-0028, ADR-0029 |
| Requests to relays are encrypted to the key of the relay | ADR-0027 |
| Saved data is sealed | ADR-0021 |
| Receipts say little; nobody learns our name unless we choose | ADR-0032, ADR-0036 |
| Pictures are decoded in their own program | ADR-0041 |
| That program is locked in on Linux | ADR-0055 |
| A locked app has no keys and no chats in use | ADR-0049 |

## Secrets

1. `gitleaks` scans staged changes on every commit and the history in CI. `.gitleaks.toml` holds its
   settings.
2. Never commit `.env` files or keys. `.gitignore` excludes them.
3. The relay key comes from `ALKANET_RELAY_KEY`, never from a file in the repository.
