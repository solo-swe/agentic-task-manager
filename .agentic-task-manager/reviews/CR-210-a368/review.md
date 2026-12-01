+++
id = "01a22f5a-6b7d-745d-8daf-7605fb7ca368"
number = 210
title = "Inbox replies in atm: the field, atm inbox reply, inject --note, the status lines"
status = "approved"
tasks = ["ATM-810"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T02:06:24Z
updated = 2026-12-01T05:30:24Z
+++

Replies on inbox items in atm itself (docs/inbox-replies-design.md §2–§5): the field, `atm inbox reply` and its rules, inject's note, and the thread in what atm prints.

- **The field:** `replies` on an item (note, question, answer), `r<n>` per item, in `inbox.schema.json` (and so the dashboard's generated types). atm-common derives a question's openness and whether an item waits on its requester; nothing of that is stored.
- **The rules** (`atm-lib::inbox::reply`, §3): a note by anyone of the project, any state; a question by anyone, open items only; an answer to a question the item has, by its requester or a person of the project, or from the project the item came from (`--project`, matched to `from_project`): anyone there, answers only. At most 200 replies; never edited or removed. Your answers to §8 as the design proposed: anyone of the project may answer.
- **Inject:** `--note` / `--note-file` writes the decision in the thread, in the same change as the injection.
- **Reading:** `list` and `show` give each question's `open`, `open_questions` and `waiting_on_requester`; `show` prints the thread; `list` marks an item whose question waits.
- **Status, both projects:** *Inbox: 1 open, 1 question waiting on you*; and in the requester's project, *ATM's inbox has 1 question about what you left there (atm inbox list --project ATM --mine)*, read from the registered projects. The summary carries `inbox.questions`.
- **Merge driver:** an item's replies are both branches', by ID; one ID given to two replies keeps both, theirs renumbered.
- **Docs:** `docs/agent/commands.md` (the command, and that a reply is data); the security doc's entry. The route and the app's command are ATM-811's.

Worth a look: the §3 table as code (`may_answer`), and that an agent of this project may ask questions and write notes (the triage skill), but only answer as the requester.

**Tests:** atm-common (IDs, kinds, open questions); atm-lib (a thread, who may reply as a table of 13 cases, the checks and the limit, inject's note, the count); the merge driver; CLI scenarios (a thread asked and answered, an open question in list and show and JSON, refusals, inject --note, an answer from another project, both status lines). `cargo test`, clippy, fmt, the CLI suite (934 + the serve fix), `pnpm run check` and the dashboard's unit tests pass.
