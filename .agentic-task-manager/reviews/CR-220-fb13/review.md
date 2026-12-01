+++
id = "01a230a4-53ab-77aa-86fa-6189f6b3fb13"
number = 220
title = "Asked of you: inbox questions in the requester project"
status = "approved"
tasks = ["ATM-814"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T08:06:45Z
updated = 2026-12-01T08:13:20Z
+++

*Asked of you* in the requester's project (docs/inbox-replies-design.md §4, §8.4 as proposed: its status line and its inbox page).

- **atm-lib:** `inbox::asked_of(project)` reads, across the user's registered projects, the open items this project left there (`from_project`, its key or ID, any case) with a question waiting on it. Each comes as `{project, project_name, item}`: that project's ID and its key or name, the item with its thread. The rule is a pure `asked_in`, shared with `asked_elsewhere` (the status line's count, ATM-810). A project that can't be read is left out.
- **The route:** `GET …/projects/<p>/inbox/asked` (v2's and v1's), read only, with an `ETag` (304 while unchanged). **The app's command:** `inbox_asked`, the same read. Both are in `docs/multi-project-api.md` §2.10 and the security doc's entry.
- **The page:** an *Asked of you* section on the Inbox page, shown only when there is something: each item's project, ID and first line, its open questions (rendered as task text is), and *Answer in ATM's inbox*, a link to that project's inbox where a person of it answers through its own route. Asked again with the page's inbox, by its validators; a failure is logged and the page goes on.

Worth a look: answering happens in the other project's inbox, not here. The page never writes into another project, and the route answering as the requester's project (`--project`) stays the CLI's (ATM-811). The link opens that project's inbox, not the item opened on its thread (the inbox has no address for an open item yet).

**Tests:** atm-lib (`asked_in` as a table: open, from this project in any case, answered, decided, from another project, from none, a plain item, an empty inbox); atm-api (the answer with its ETag and a 304, empty, each refusal); the app (empty with one project, an unknown project, refused from elsewhere); `serve.test.mjs` with two registered projects (only the waiting item, its project and open questions, 304, v1's path, the other project asks nothing of itself, a POST refused); unit (`askedUrl` and the command, `loadAsked` filtering malformed entries, the component: items, open questions only, the link, nothing shown when empty or failing, asked again by validators); e2e (an item another project asks about, its question rendered, the link to that project's inbox; nothing asked, no section). cargo test (workspace), clippy, fmt, `pnpm run check`, unit tests (2298) and the full functional e2e (686) pass.
