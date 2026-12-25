# 0005. Workflow actions are locked

- **Status:** Accepted
- **Date:** 2026-12-25
- **Enforced by:** `workflow_actions_are_locked`

## Context

A commit hash in a workflow pins that action, but not the actions it uses itself. GitHub now supports a
lockfile that covers both, and says that hashes in workflow files are then no longer needed.

## Decision

Workflows name exact versions. `.github/workflows/actions.lock` holds the commit of every action,
including indirect ones. `gh actions-lock` writes it, and CI runs `gh actions-lock --verify`. Tools
downloaded by CI are verified by checksum.

## Consequences

Versions are readable and changes to a commit show up in review. After changing an action, run
`gh actions-lock` and commit the result, also for update pull requests that leave the lockfile behind.

## Alternatives

Keeping hashes in workflows as well was rejected. The tool replaces them, and the two would drift apart.
