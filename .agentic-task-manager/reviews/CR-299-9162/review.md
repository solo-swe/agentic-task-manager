+++
id = "01a26221-76e9-77fa-9931-aedfbedb9162"
number = 299
title = "Typed strings: the audit of atm-lib's API"
status = "approved"
tasks = ["ATM-925"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T22:44:50Z
updated = 2026-12-11T00:22:53Z
+++

The audit of atm-lib's public API for strings that are really typed values. It went in two passes, b1e1860 and 2d10f43. The handoff's ATM-925 section has the details.

## What was typed
- **Statuses:** a new `StatusId`, used in the vocabulary (`statuses_of`, `status_for`) and by `Task::set_status` and `rename_status`.
- **The project key:** `ProjectKey` through every keyed lookup. `keys::project_key()` is gone.
- **A project's own `meta.id`:** `ProjectUid`, in `ForeignReference`, `foreign::*`, the foreign cache, the summary and the snapshot.
- **Listings and timelines:** `ProjectId` and `WorkspaceId` in listings, the registry stamp and the timelines (atm-api and the app included).
- **Who acted on a task:** `Actor` for `start`, `complete`, `mark_created` and `add_tasks`.
- **Releases and components:** `ReleaseId` and `ComponentId` for a rename's new ID, and for `add_release`, all parsed at the CLI's edge.
- **Sprints:** `SprintId` for every sprint lookup and new name. `sprint_name` is the edge parser for a new name. `SprintNumbers` is typed.
- **Inbox:** an inbox item reference is an `ItemReference { key: Option<ProjectKey>, number }`.

The REST JSON and every `--json` output are unchanged: each new type serializes as its text.

## Behavior changes, for the changelog
- A status change to a kind the project has no status for is refused (`the project has no review status`). Before, it wrote an empty status.
- An actor with an empty name is left out of `started_by`, `completed_by` and `created_by`.
- A name that can't be a sprint name is refused with the reason instead of "no sprint …". New IDs and names are checked before the project is opened.
- `atm sprint rename` to a blank name says `a sprint needs a name`.
- `atm sprint close` checks a bad `--name` before the `--carry-to` check.
- An inbox reference whose key can't be a project key (`AB-IN-3`) is no longer an inbox reference: `atm db unarchive` looks for a task with that ID instead.
- A waiting copy's status that isn't a status ID is left out.

## Kept as text, with reasons
- A task's ID and fields: ATM-932's decision.
- Sprint destinations: they also accept `backlog`, `new`, `active` and `next`.
- A name to look up: it is simply not found when it can't be one.
- A malformed `meta.key` that doctor passes on.
- `RenamedTerm`'s type and priority IDs: they have no type of their own.

## Left
- atm-lib's inbox commands still parse the reference inside. Moving the parse out changes the error mapping in three front ends.

## Checks
- clippy: clean.
- nextest: 2334 passed.
- Repository checks: 838 passed.
- CLI suite: 0 failures.
