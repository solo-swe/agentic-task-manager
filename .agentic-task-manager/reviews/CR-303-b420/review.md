+++
id = "01a26294-53c5-703d-81e5-7b296683b420"
number = 303
title = "ATM-939: the inbox model typed"
status = "approved"
tasks = ["ATM-939"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T00:50:17Z
updated = 2026-12-11T00:55:55Z
+++

The inbox model holds no ID or reference as text (ATM-925's audit, its inbox part).

What to check:
- `InboxItem` (atm-common `inbox/item.rs`): `id` an `ItemId`, `created_by`/`updated_by`/`decided_by` `Actor`s, `from_project` a `ProjectReference`, `tasks` `TaskHandle`s; a reply's `id`/`answers` `ReplyId`s, `by` an `Actor`, `from_project` a `ProjectReference`. Each read leniently: a stored value that isn't its type reads as absent and is written back as it was.
- `TaskHandle` (new, `ids.rs`): a task's key, else its ID (a project without keys); its text kept as read, named in any case. `ProjectReference::is`.
- `ItemId::numbered`/`number`, `ReplyId::numbered`/`number` replace `inbox::item_id`/`reply_id`; the merge driver uses them.
- `InboxItem::id()` is `Option<&ItemId>`; the inbox check keeps its message for a stored ID that isn't one (`refused_id`). Doctor and the timeline name an item by its number.
- `TaskState` (view.rs): key a `TaskHandle`, status a `StatusId`, kind a `Kind`, sprint a `SprintId`. `AskedItem.project_name` a `ProjectReference`; `InboxEvent.id` an `ItemId`.
- atm-lib `inbox.rs`: `person`/`actor` give an `Actor`; `added_by`, `may_answer`, `asked_of_requester` compare typed references; `inject` records `TaskHandle`s.
- atm-cli `commands/inbox.rs`: an absent value prints blank (`or_blank`), as an empty one did.

REST and `--json` output unchanged: each type serializes as its text. Checks: clippy clean, nextest 2346 passed, CLI suite 959 pass 0 fail, pnpm check passed. The handoff's ATM-939 section and the diagram's TypedInbox node.
