# Guide for agents

Alkanet is a private, resilient messenger. It is an early prototype.

## Read first

| When you are | Read |
|---|---|
| Starting any work | [CONTRIBUTING.md](CONTRIBUTING.md) |
| Designing or adding a crate | [Architecture design](docs/specs/2026-12-25-architecture-design.md) |
| Opening a pull request | [ADR-0009](docs/adr/0009-pull-request-format.md) |
| Changing a workflow | [ADR-0005](docs/adr/0005-workflow-lockfile.md) |
| Making or changing a decision | [docs/adr/README.md](docs/adr/README.md) |
| Fixing a failed architecture test | The ADR named in the failure |
| Adding a way to get in, such as linking or recovery | [docs/threats](docs/threats/README.md) |
| Checking what is enforced | [docs/guardrails/README.md](docs/guardrails/README.md) |

## Always

- Run `cargo xtask gate push` before saying that work is done, and report what it printed.
- Look at the times that the gate prints. If it says `SLOW`, make it faster in the same pull request, without
  removing tests ([ADR-0033](docs/adr/0033-checks-stay-fast.md)).
- Work from an open issue, and link it: `- Closes #12`, or `- Part of #12` if work remains.
- Open an issue in the right milestone for anything you find but do not finish.
- Write the failing test first. For anything that lets someone in, write the attack first.
- Keep each capability in one slice, `src/<slice>/`, with the standard README.
- Assign pull requests to their author, set the milestone of the linked issue, and describe only Changes and Known risks as bullet points.
- Put texts for people into `src/messaging/ui/locales`, and name them with `tr!`. Use `field` for every input
  ([ADR-0034](docs/adr/0034-texts-come-from-language-files.md), [ADR-0035](docs/adr/0035-forms-explain-themselves.md)).
- Keep `core` free of I/O, clocks and randomness. Pass them in.
- Keep a message waiting rather than sending it with less protection.
- Say what is unverified. Passing tests is not a security review.

## Never

- Add tool, session or co-author attribution to commits, titles or descriptions.
- Skip hooks, weaken a check or edit a test only to make it pass.
- Write your own cryptographic primitives.
- Add an outside crate without explaining why in the pull request.
- Put real messages, contacts, keys, addresses or personal paths in code, tests, logs or issues.
- Send issues, pull requests or security reports to other projects. A person does that.

## Ask an owner before

Signing off commits, unless they have told you to. A sign-off is a legal statement by a person.

Also ask before changing guardrails, cryptography, test vectors, CI, the licence or an accepted ADR.
