+++
id = "01a237a9-afc4-753d-a939-e95467469142"
number = 253
title = "The server’s workspace write routes: create, change, delete, add a known project, remove"
status = "approved"
tasks = ["ATM-841"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T16:49:57Z
updated = 2026-12-02T16:54:38Z
+++

The server's workspace write routes, for the webapp's Workspaces screen: the same atm-lib calls the app's commands make.

## What changed
- **Five routes** (`crates/atm-api/src/routes/workspaces.rs`):

  | Method | Route | Body | Answer |
  |---|---|---|---|
  | POST | `/api/v2/workspaces` | `{id, name?, icon?, color?}` | `201`; a taken ID `409` |
  | PATCH | `…/<w>` | `{name?, icon?, color?, order?: {before?}}` | `200` |
  | DELETE | `…/<w>` | `{}` | `200 {workspace, deleted}` |
  | POST | `…/<w>/projects` | `{workspace, project}` | `201` when added, `200` when it was there |
  | DELETE | `…/<w>/projects/<p>` | `{}` | `200 {removed, damaged}` |

  - **The checks** are exactly the review and inbox routes': `lib.rs` sends them through the same check (Origin, session token, JSON, 1 MB), then to their own dispatch.
  - **Answers:** each is stamped. A method a resource doesn't take is `405`; a resource there isn't, `404`.
- **No path, ever:** a project joins by its ID in a workspace that lists it. A `project` with `/`, `\` or a leading `~` is refused (`400`), and so is a `path` field (`deny_unknown_fields`). There is no set-up or prune route: a folder is the app's alone.
- **One call for both front ends:** the create-with-look (with its rollback), change and remove-by-ID logic moved from the app's commands into atm-lib (`Workspaces::create_with`, `change`, `remove_listed_project`), with the request types `NewWorkspace`, `WorkspaceChange`, `WorkspaceOrder` and `KnownProject`. The app's commands call them now; their tests are unchanged and pass.
- **The routes' source:** a `WorkspaceChanges` trait. atm-lib answers for the server; the routes' fake answers for the tests and records each call.
- **Docs:**
  - `multi-project-api.md` §2.8: the routes, their bodies and answers.
  - `security-architecture.md`: I11 names the workspace routes, plus an entry for them.
  - ADR-003 §5: a note naming both exceptions to "the routes stay read-only" (the last opened workspace, and these), and saying a window isn't tied to a workspace.

## Tests
- **atm-api unit tests on the fake:**
  - each route's call and answer;
  - a project already there is a `200`;
  - each of atm-lib's refusals as its status, for every route;
  - a body that isn't the request is `400`, with atm-lib not asked: a list, a missing ID, an unknown field, a path for a project;
  - `405` and `404` by method and path, and which paths are the change routes'.
- **`serve.test.mjs` on a real server:**
  - the whole flow, checked with `atm workspace list` and `projects`: made with its look, a taken ID, a refused look leaving nothing, changed and moved, a known project added (again, as it was) and removed, deleted;
  - refused: without the token, with another, from another origin, as a form, too large, a path for a project, OPTIONS, PUT, an unknown workspace; `default` never deleted.
- **atm-lib:** made with its look, the rollback, the conflict, a change and its refusals, removal by ID, a path refused.
- **Checks:** clippy, fmt, the atm-api, atm-lib, atm-cli and app tests, the whole CLI suite and `pnpm run check` pass.

## To check
- **The webapp's screen has no Remove missing projects:** the task lists five routes and no prune. Is a `POST …/<w>/prunings` (or similar) wanted for ATM-844, or does the webapp leave pruning to the app and the CLI?
