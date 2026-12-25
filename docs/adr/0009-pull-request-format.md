# 0009. Pull requests follow one format

- **Status:** Accepted
- **Date:** 2026-12-25
- **Enforced by:** `pull_requests_follow_one_format`

## Context

Long or generated descriptions hide what matters to a reviewer.

## Decision

- A description has exactly two sections, `## Changes` and `## Known risks`, with only bullet points.
- `## Changes` links at least one open issue with a bullet point of its own: `- Closes #12`, or
  `- Part of #12` if work remains.
- While the pull request is open, CI assigns linked issues to its author and labels them `in progress`.
  Merging closes issues linked with `Closes`.
- Titles, descriptions and commits carry no tool or co-author attribution.
- The author is assigned to the pull request.
- CI checks all of this. Agents also get the rules when they run `gh pr`, through a hook in
  `.claude/settings.json`.

## Consequences

Reasoning that does not fit in bullet points belongs in an ADR or issue. Dependency bots are exempt from
the description and assignee rules. Outside contributors are exempt from the assignee rule, because
GitHub does not let them assign themselves. Their issues are updated by hand, because workflows from
forks cannot write. Removing a link leaves the label on that issue.

## Alternatives

A template alone was rejected, because it is easy to ignore.
