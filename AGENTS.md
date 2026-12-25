# Guide for agents

Alkanet is a private, resilient messenger. It is at the design stage.

## Read first

| When you are | Read |
|---|---|
| Starting any work | [CONTRIBUTING.md](CONTRIBUTING.md) |
| Designing or adding a crate | [Architecture design](docs/specs/2026-12-25-architecture-design.md) |
| Making or changing a decision | [docs/adr/README.md](docs/adr/README.md) |
| Fixing a failed architecture test | The ADR named in the failure |
| Checking what is enforced | [docs/guardrails/README.md](docs/guardrails/README.md) |

## Always

- Run `cargo xtask gate push` before saying that work is done, and report what it printed.
- Write the failing test first.
- Keep `core` free of I/O, clocks and randomness. Pass them in.
- Keep a message waiting rather than sending it with less protection.
- Say what is unverified. Passing tests is not a security review.

## Never

- Skip hooks, weaken a check or edit a test only to make it pass.
- Write your own cryptographic primitives.
- Add an outside crate without explaining why in the pull request.
- Put real messages, contacts, keys, addresses or personal paths in code, tests, logs or issues.
- Send issues, pull requests or security reports to other projects. A person does that.

## Ask an owner before

Changing guardrails, cryptography, test vectors, CI, the licence or an accepted ADR.
