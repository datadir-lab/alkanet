# 0050. Commits follow the shared convention

- **Status:** Accepted
- **Date:** 2026-12-28
- **Enforced by:** `commits_follow_the_shared_convention`

## Context

The maintainers keep several repositories. Each had its own idea of a valid commit, so tools and people
could not rely on one rule. The squash commit takes the title of the pull request, so the title needs the
same rule, and room for ` (#1234)`.

## Decision

- Commits and titles follow Conventional Commits 1.0.0 with the shared choices: the types `feat fix perf
  refactor docs test build ci chore revert style deps release ops content ux seo`; a lower case scope;
  a subject that does not end with a full stop and is not all upper case; a header of at most 100
  characters; an empty line before the body.
- A title has at most 90 characters. It may end with the key of the maintainers' tracker, `(KEY-12)`.
  The key is optional, so outside contributors can leave it out.
- `docs/guardrails/commit-vectors.json` holds the shared cases. The checker must accept every valid case
  and reject every invalid one. The file is the shared one, byte for byte.
- Git's own merge, revert, `fixup!` and `squash!` messages are accepted.
- Co-author lines that name people are allowed. This narrows ADR-0009 for commits: tool attribution
  stays forbidden everywhere.
- The commit hook checks each message. CI checks the title and every commit of a pull request, and the
  headers that land on `main`.

## Consequences

One rule for all repositories of the maintainers. Pull requests are squash-merged, so `main` gets one
commit per pull request with the title and ` (#12)`.

## Alternatives

Keeping the shorter list of types was rejected, because the shared cases use the longer one.
