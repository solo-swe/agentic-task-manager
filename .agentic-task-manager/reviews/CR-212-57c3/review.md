+++
id = "01a2301d-8cb5-7683-95e8-79b8c5b857c3"
number = 212
title = "Inbox replies: the route and the app command"
status = "approved"
tasks = ["ATM-811"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T05:39:32Z
updated = 2026-12-01T05:42:31Z
+++

The route and the app's command for replies on inbox items (docs/inbox-replies-design.md §5, §7).

- **Route:** `POST …/projects/<p>/inbox/<IN>/replies`, `{kind, body, answers?}`, `201` with `{reply}`. Behind the inbox routes' checks (Host, the server's own Origin, the session token, JSON at most 1 MB, `deny_unknown_fields`), as the user at the machine. A GET or PATCH there is 405, anything under it 404.
- **atm-lib:** `inbox::ItemReply` (the body) and `inbox::reply_to`, which reads the kind and calls ATM-810's `reply` as this project's user. Named `ItemReply`, like `ItemEdit` and `ItemDecision`: the reviews already have a `NewReply`.
- **The app's command:** `reply_inbox_item` (`id`, `reply`), the same atm-lib call. It's in the command list, `build.rs`'s manifest and the main window's capability.
- **A reply is this project's:** the body names no author and no origin (`from_project` is refused), so the page never answers as the project an item came from. That stays `atm inbox reply --project`.
- **Docs:** `docs/multi-project-api.md` §2.10 (the route, the rule, the app's command), and in `docs/security-architecture.md`, I11, I27 and the ATM-810 entry.

Worth a look: should the page's reply be able to answer as the item's origin? I left it out on purpose (design §7: the reach another project has is the CLI's, checked by `from_project`).

**Tests:** the route on a fake atm-lib (the call for each body, 201 with the reply, each refusal's status, bodies with an author, an origin or no body, the methods and resources around it); atm-lib (the body's fields, each kind, an unknown or capitalized kind, an answer without its question, a note with one, no such question or item, a question on a discarded item); the app (a question and its answer as the user, the refusals, no answer to a page from elsewhere, the thread in the listing); `serve.test.mjs` (a question and its answer through the real server, the listing's ETag moving, refusals: no such question, from another project, no token). cargo test, clippy, fmt and `pnpm run check` pass. No dashboard change (the page is the next task), so no e2e run.
