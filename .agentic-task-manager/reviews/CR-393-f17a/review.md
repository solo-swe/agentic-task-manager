+++
id = "01a2743e-b88b-7194-a91c-5c58e275f17a"
number = 393
title = "Remote projects in the shell: their pages through remote_request, the @ machine marks, states and Retry now"
status = "approved"
tasks = ["ATM-1039"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T11:09:57Z
updated = 2026-12-14T16:09:48Z
+++

Remote projects in the app's shell (docs/remote-projects-design.md §5.1, §5.2): another machine's projects are projects of the page, their pages read through the app's `remote_request`, marked with their machine, with the connection's states and *Retry now*.

## What to check

- **Routing** (`dashboard/src/lib/api/remote.ts`, `api/http.ts`): in the app, `browserFetch` sends a remote project's routes (v1, another workspace's v2, `p/<id>/{claims.json,worktrees.json,logo}`) to its machine, on that machine's own workspace's v2 routes, through `remote_request`; the answer comes back as `fetch`'s (no body for 204 and 304). A write while the machine isn't connected is refused before it leaves (503, *nothing was changed*); a write whose link dropped says it may not have been made and reloads the page (§5.2). An app error keeps its status. `idSegment` moved to `api/id-segment.ts` so `remote.ts` doesn't import `http.ts` (re-exported there).
- **Listing** (`lib/remote-projects.ts`, `state.svelte.ts` `refreshProjects`/`listRemote`): the workspace's remote entries grouped by machine and workspace there, each read once (`api/v2/workspaces/<w>/projects` with its ETag, 3 s at most); only the projects the workspace names (all for an `all` entry); one the machine no longer lists is missing; a machine not read shows its last answer, else the names the workspace gave. Page IDs `<id>@<machine>`, names `<name> @ <machine>`, no logo. The project's own name gets the mark too (`#named`), and a tab's scope keeps the mark whole (`places.ts` `scopeName`, `ProjectNaming.machine`).
- **Connection states** (`machines/links.svelte.ts`, `machine-link.ts`, `machines/RemoteStatus.svelte`, `App.svelte`): the layout watches each listed machine (`subscribe_machine`, `api/machines.ts` `watchMachine`); the page over a remote project shows atm-lib's words: a quiet line while connecting/installing, the approval banner, away (reconnecting, offline) with *Retry now*, stopped with *Retry*. Not connected, `#app-main` is dimmed and the page polls on the auto-refresh interval (its own timer in `RemoteStatus`).
- **Retry now** (`crates/atm-lib/src/machines.rs` `Machines::retry`, app `retry_machine`, registered in `lib.rs`, `build.rs`, `capabilities/main.json`): drops the machine's connection and opens a new one; the page then subscribes again (`machineLinks.generation`) and reloads.
- **Changes** (`api/changes.ts`): a remote project's data and working copy are watched with `subscribe_remote` on its machine.
- **Copy path on <machine>** (`workspaces/project-menu.ts`, `ui/AppContextMenu.svelte`): a remote project's right-click offers it in place of the workspace items.
- **Two fixes the screenshots found:** the list kept for the next start now keeps the remote entries (`kept-projects.ts`, `load.ts` `remoteListed`), else an unchanged answer after a restart lost them; and the all-projects strip (`AllTimelineStrip.svelte`) draws the projects that answered instead of failing when one can't be read.
- In the app, *open it in the app* (`RemoteProjects.svelte`) is no longer listed under the cards: they are cards now. The browser keeps the list.

## Tests

- Unit: `api-remote.test.ts`, `remote-projects.test.ts`, `machine-link.test.ts`, `machine-links.test.ts`, and additions to `api-machines`, `changes`, `http`, `state`, `places`, `project-menu`, `kept-projects`, `load`; atm-lib `a_retry_opens_a_new_connection_kept_from_then_on`; app `a_retry_connects_again_and_an_unknown_machine_is_refused`.
- Component: `RemoteStatus.component.test.ts`, `AllTimelineStrip.component.test.ts` (one project failing).
- e2e: `remote-projects.spec.ts` (4), the fixture playing `remote_request`, `subscribe_machine`, `retry_machine`, `subscribe_remote` (`helpers.ts`; machine channels reset on a new document).
- Test report with screenshots: `docs/test-reports/ATM-1039/report.md`.

## Docs

`docs/remote-projects-design.md` §5.1 and §5.2 "As built (ATM-1039)"; `docs/security-architecture.md` I27 (`retry_machine`); README.

## Checks

svelte-check 0 errors, ESLint and Prettier clean, checks (923), unit with coverage (floor kept), integration (768), clippy, `cargo fmt`. e2e: 740 functional passed; the 67 `visual.spec.ts` screenshots fail on this host as on every run here (CI's Linux baselines); WebKit and timed, 75 passed. The Rust coverage gate (`cargo make coverage-rust`) was not run locally; `Machines::retry` and `retry_machine` have their tests.
