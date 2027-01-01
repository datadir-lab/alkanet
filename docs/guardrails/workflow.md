# Workflow: issues, commits and pull requests

## Issues

1. Work from an open issue. Create one first if there is none. Its title starts with the kind:
   `Bug: `, `Feature: `, `Epic: ` or `Task: `, and it uses the headings of its form in
   `.github/ISSUE_TEMPLATE/`.
2. Give every issue a milestone. The milestones are the roadmap.
3. Anything you find but do not finish becomes a new issue in the right milestone.
4. Issue state is automatic: `in progress` while a pull request is open, closed when it is merged.
5. The maintainers also track work in their own tracker. Its key may appear in a branch name or at the
   end of a title. Nobody else needs it.

## Branches

1. Branch from the newest `origin/main`.
2. Name the branch after the issue, in lower case with hyphens, for example `12-resend-envelopes`.

## Commits (ADR-0050)

1. Header: `<type>[(<scope>)][!]: <subject>`, at most 100 characters.
2. Types: feat, fix, perf, refactor, docs, test, build, ci, chore, revert, style, deps, release, ops, content, ux, seo.
3. Scope: optional, lower case, `a-z 0-9 . _ / , -`. Several scopes are separated by a comma.
4. `!` before the colon marks a breaking change, or use a `BREAKING CHANGE:` footer.
5. Subject: imperative ("add", not "added"). It does not end with a full stop and is not all upper case.
6. One empty line between the header and the body. Body lines may be long.
7. Footers are Git trailers: `Refs: #12`, `Signed-off-by: ...`.
8. No tool or session attribution, ever: no `Co-Authored-By:` that names a tool, no "Generated with".
   A co-author line that names a person is fine. Headers and titles must not name tools at all.
9. Git's own `Merge ...` and `Revert "..."` messages, `fixup!` and `squash!` are accepted.
10. `docs/guardrails/commit-vectors.json` holds the shared cases that prove the checker. Do not edit it:
    the maintainers keep it the same in all their repositories.

## Sign-off (ADR-0010)

1. Every commit is signed off by its author: `git commit --signoff`. The sign-off is a legal statement
   by a person that they may contribute the code (see `DCO`).
2. Agents ask an owner before signing off, unless an owner has told them to.

## Pull requests (ADR-0009, ADR-0015)

1. The title is a valid commit header of at most 90 characters, because the squash commit adds
   ` (#1234)`. The tracker key at the end, `(KEY-12)`, is optional.
2. The description has exactly two sections, `## Changes` and `## Known risks`, with only bullet points.
3. `## Changes` links an issue with a bullet point of its own: `- Closes #12`, or `- Part of #12` if work
   remains.
4. Assign the pull request to its author, and give it the milestone of a linked issue.
5. One purpose per pull request, working end to end.
6. Changes to guardrails, cryptography, test vectors or CI go in their own pull request and need an owner.
7. Add an outside crate only with a reason in the pull request.

```sh
gh pr create --assignee "@me" --milestone "3. Command-line clients" \
  --title "feat(sync): resend envelopes" --body-file body.md
```

## What CI checks on a pull request

1. `cargo xtask check-pr`: the title, every commit from the base to the head, the description, linked
   issues, milestone, sign-off and assignee.
2. `cargo xtask gate checks` on Linux, Windows and macOS, and `cargo xtask gate policy` on Linux.
3. On a push to `main`, `cargo xtask check-main` checks the headers that landed.
4. In the merge queue, `gate checks` and `gate policy` run again on top of the newest `main`.
   `pull request rules` is skipped there, which GitHub counts as passed, because the pull request was
   already checked.

## Merging

1. `main` accepts only squash-merged pull requests with passing checks. The squash commit is the title
   and ` (#12)`.
2. The repository allows only squash merges, and the commit title is the title of the pull request.
3. Pull requests merge through GitHub's merge queue. `gh pr merge --squash` on an approved pull request
   with passing checks adds it to the queue; GitHub tests it on top of the newest `main` and merges it.
   Do not update a branch only because it is behind `main`: the queue does that. A pull request that
   fails in the queue leaves it and needs a fix.
4. Agents squash-merge a pull request with passing checks after an owner's ok on it. Changes to
   cryptography, the message format, keys, privacy guarantees, the licence, releases and anything people
   see always need an owner's ok before merge.
5. Agents squash-merge low-risk pull requests themselves when all checks pass: only docs, only tests,
   CI checks that publish nothing, or dependency bumps that touch no cryptography.
6. macOS is tested but not required, because GitHub sometimes has no Mac available. Look at a failed
   macOS run before merging.

## Ask an owner before

1. Signing off commits, unless they have told you to.
2. Changing guardrails, cryptography, test vectors, CI, the licence or an accepted ADR.
3. Sending issues, pull requests or security reports to other projects. A person does that.
