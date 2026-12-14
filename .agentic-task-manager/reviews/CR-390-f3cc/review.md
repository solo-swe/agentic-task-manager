+++
id = "01a27408-b9a5-74b0-872f-eeb6db09f3cc"
number = 390
title = "A remote project's changes pushed over corridor"
status = "approved"
tasks = ["ATM-1048"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T10:10:58Z
updated = 2026-12-14T10:18:41Z
+++

A remote project's changes are pushed over corridor instead of polled (your comment on CR-384). Remote access §5.4 and remote projects §5.1 and §5.2 are updated to match.

**What to check**

- **The protocol** (`atm-protocol`): `Subscription` names a workspace on the server, a project in one, or that project's working copy, by the server's IDs (`RemoteId`: 1 to 128 letters, digits, `.`, `_`, `-`, checked as they are read). `Event` is only `Changed`. **This differs from the task's wording**, which had an event per kind of change. atm-lib's subscriptions report only that something changed (`OnChange`), and the app's own `ChangeNotice` carries no more either, so the page rereads through the routes and their `ETag`s, as a local page does. `VERSION` stays 1, since nothing has shipped.
- **The server** (`corridor_link::watch`, unit-tested): each subscription becomes atm-lib's own (`Workspace::subscribe`, `Member::subscribe`, `subscribe_working_copy`), so a lease renewed alone tells nothing (ATM-767). A workspace or project the server doesn't list, or an ID atm won't take, is refused with atm's error kind. `corridor_handler.rs` is the new adapter. It holds the subscription for as long as corridor keeps the future, and sends changes through a queue of one, so changes made meanwhile become one event and a slow client can't pile them up. The loop never falls through: a send that fails returns `closed`. That keeps it free of a line corridor never reaches, since corridor drops the future first.
- **The client** (atm-lib): `MachineLink::subscribe` returns `RemoteEvents`, corridor's subscription behind a small trait. `tell_updates` calls `OnChange` for each event, and for each `Resubscribed` after a reconnect (events may have been missed). Dropping it aborts the task, which drops corridor's subscription and ends it on the server. `Machines::subscribe` puts these together; `RemoteWatch` is atm-lib's value for what is watched.
- **The app**: `subscribe_remote(machine, watch, channel)`, with `PageWatch` (`{kind: workspace|project|working_copy, workspace, project}`) and `RemoteChangeNotice {machine, workspace, project}`, kept like the window's other subscriptions. It is registered in `lib.rs`, `build.rs` and the capability. The page's side (subscribing, and polling only while the machine isn't connected) is ATM-1039's.
- **Adapters under 40 lines:** `CorridorMachineLink::open` moved into `corridor_opener.rs`, the events adapter is `corridor_events.rs`, and the socket's handler is `corridor_handler.rs`. Each has its entry in `floors.json`.
- **`RemoteId` accepts a leading `-` or `.`**: a project ID may have one in atm, and it is never a path or an argument.
- **Security**: I39 covers subscriptions, and I27 covers `subscribe_remote`.

**Tests**: atm-protocol (round trips, malformed ones refused, IDs); atm-api `corridor_link` (what the page shows told, a renewal alone not, dropped tells nothing, refusals by kind) and an integration test over corridor's `Local` transport (a change reaching the client as an event, and a refused subscription ending with `not_found`); atm-lib `remote` (`tell_updates`, `RemoteWatch`) and `machines` (through the connection until dropped, ended by the machine, an unknown machine, a closed connection); the app's `commands::remote`. Unit coverage is 100% in every crate, and `coverage-combined` passes.
