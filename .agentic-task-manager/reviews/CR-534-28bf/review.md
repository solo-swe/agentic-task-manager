+++
id = "01a2a085-99aa-74ff-9147-4633322128bf"
number = 534
title = "The Inbox page as the inbox collection in the task views"
status = "approved"
tasks = ["ATM-1172"]
author = "claude:1e915263"
reviewers = []
baseline = "a073df0c96e572f802b5ac7b0f45175a08e1da5a"
created = 2026-12-23T01:30:39Z
updated = 2026-12-23T01:47:30Z
+++

The Inbox tab is now the inbox collection shown in the task views, not a page of its own: the same board, list, filters and details, with what the inbox's policy leaves out hidden.

**What to check**

- **The collection through the layers.** `atm-lib`'s `tasks(collection, filters)`. The v1 tasks route's `?collection=` (an unknown one is a 400; the ETag covers the inbox's stamp). The app's `TaskFilters.collection`. The snapshot's `collection` and `features` (`Policy::features()`).
- **Made into.** An item's view derives the tasks made from it (`derived.made_into`). Cards show it as "→ keys", and the details as a "Became" section.
- **The page's state.** On the Inbox tab, `dashboard.collection` is the inbox, and the loader asks for it. `has(feature)` hides claims, sprints, reviews, types and priorities on cards and in the details (always true off a project page). Worktree merging is for tasks only.
- **A task's conversation.** `TaskConversation` holds threads, replies, issues and resolving. It goes through the new app commands `comment_on_task` and `resolve_task_thread` (capabilities, I27), or the task routes over HTTP. The details show it once a task has a conversation, or after the header's Comment.
- **Inbox moves.** `ItemMoves` covers Discard, with a reason, and Restore. The item is named `IN-<number>`.
- **Inbox quick add.** `InboxView` adds by Enter, keeps a parked draft per tab, has board and list layouts, and offers "Waiting on you".
- **Removed.** `InboxPage`, `InboxThread`, inbox-replies, inbox-outcome and their tests, plus the inbox listing's API and address code.
- **A task without a type** (an inbox item) no longer breaks `typeLabel` or the type filter.

**Left for later**

Add, discard and restore still go through the inbox's own routes. ATM-1182 moves them onto the task routes once ATM-1179 makes the collection a task attribute.

**Tests**

All of these pass:
- Rust tests, clippy and the CLI suite
- the dashboard's unit, integration and checks projects, svelte-check and eslint
- the e2e specs for detail, inbox, tabs, kanban, cards, list and card-tabs (90 tests)

The full functional run had no other failures beyond the screenshots, which are regenerated at the sprint's end, and the local zz specs.
