# ADR-019: The inbox is a collection of the task store

- **Status:** proposed, 2026-12-21 (ATM-1168), recording [the design](../inbox-as-tasks-design.md) Hakan approved in
  CR-518 (ATM-1167). §3's store opened per collection is replaced by [ADR-020](ADR-020-a-collection-is-a-task-attribute.md):
  a collection is a task attribute, seen through filtered views of one store
- **Replaces:** [ADR-013](ADR-013-stores-addresses-and-config.md) §1.1, *the inbox on the task store*: there is no
  `InboxStore` of its own, generic or not. The inbox is a collection of the task store, with nothing of its own but
  its vocabulary and its policy.
- **Amends:** [ADR-017](ADR-017-atm-on-sidedb.md) §1: "the inbox goes with the task store" holds by construction. On
  sidedb a task item has an indexed `collection` field, and there is no `inbox_item` kind.
- **Context:** Hakan (2026-12-20): the inbox shouldn't be an entity of its own. It has its own records
  (`InboxItem`), store (`inbox.json`, `inbox-archive.json`), merge driver, migrations, REST routes and pages. ATM-1164
  would have added a sidedb kind for it too. [The design](../inbox-as-tasks-design.md) compares four ways other tools
  hold incoming work (its §2.4 and Appendix A) and picks a container with its own key, numbers and workflow, as Jira
  spaces, Linear teams and Todoist's Inbox are.

## Decision

1. **A project's task store holds collections.** Each has its vocabulary (statuses with their kinds, types,
   priorities), its key prefix, its own numbers and its **policy**. There are two, fixed in code: `tasks` (the
   project's vocabulary, every feature on, today's behavior) and `inbox` (`created`, `injected` and `discarded`, of
   the kinds todo, done and skipped; no types or priorities; keys `ATM-IN-N`). A task belongs to one collection for
   good.
2. **The policy is the one place that says what applies to a collection.** It covers claims, workers and the loop,
   sprints and releases, reviews, who may add, edit and restore, and what is archived. Every rule asks the policy,
   never "is this the inbox". On `inbox`: no claims, loop, sprints or reviews; only a person adds (an agent only into
   another project's inbox, recorded as `from_project`), edits an open item and restores one.
3. **The inbox is the `inbox` collection.** `InboxStore`, the inbox's own types (`InboxItem` and its views), its
   merge driver and its routes go. On `json-git`, `inbox.json` and `inbox-archive.json` keep their names as task files
   of their own. On sidedb, both collections are in one database. The `Store` is opened per collection, and a change
   that touches both (inject) runs on both under one lock.
4. **Every task has notes and a conversation.** Notes stay a flat list, up to 20,000 characters each. The
   conversation is threads, as a review's chains without the code anchor. A thread ticked *Issue* needs an outcome and
   is open until resolved. An open issue started by someone other than the task's requester waits on the requester.
   The inbox's own questions and answers go.
5. **`from` is a list of task references, read from both ends.** An item's tasks are the tasks whose `from` names
   it, never stored on the item. `from_project` is a task field.
6. **One UI for every collection:** the board, the list, the cards and the details, the collection's policy
   deciding what shows and who may change what. Task editing is built once, for both.
7. **`atm inbox …` stays,** as wrappers of the task commands with `--collection inbox`, so the skills and people
   keep their words.

## Consequences

- No second model, store, merge driver or set of pages to keep in step. A feature built for tasks (editing, search,
  history, sidedb) is the inbox's at once, unless its policy turns it off.
- The rules gain a policy check where they had an inbox check, or none. The loop's selection, claims, sprints and
  reviews read only collections whose policy has them.
- `inbox.json`'s format changes, and its `version` goes up: an older atm refuses the new files rather than misreading
  them, so a project's machines upgrade together.
- An item never becomes the task itself: triage makes tasks from it, as today. A move between collections could come
  later, if one item should become one task as it is.
- The build tasks are ATM-1168 to ATM-1173, and ATM-1164 checks the collection on sidedb.
