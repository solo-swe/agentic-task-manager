+++
id = "01a2a011-87b2-74a0-865a-62c5b57333ef"
number = 531
title = "Sync on sidedb’s schedule, the status rule by kind, key renumbering"
status = "approved"
tasks = ["ATM-1082"]
author = "claude:1e915263"
reviewers = []
baseline = "21b1a7ebfc4d67da3194ac5dd9709de7ad91449c"
created = 2026-12-22T23:23:53Z
updated = 2026-12-22T23:29:44Z
+++

Sync on sidedb, kept to what sidedb doesn't do itself (your decisions of 2026-12-22).

**Syncing is sidedb's.** atm sets the replica's interval (`store.sync_interval`, whole seconds, checked by `atm doctor`) and nothing else: no sync call after a write, no `atm sync`, no feed of the service's own. A due sync runs inside any call and in each followed change feed (the dashboard's, the review watches'). By hand: `sidedb sync`.

**The status as `{id, kind}`** on sidedb (`sidedb/record.rs`): the store writes it, atm reads back the ID alone, so atm's model is unchanged. `status_kind` is gone; the derived rules (ready, waiting, blocked) and the sprints' aggregates read `status.kind`.

**The status's merge rule** (`sidedb/schema.rs`, `status_rule`): one CEL expression for every project. The further kind along wins (todo < active < review < done or skipped). It gives null, a clash left in sidedb's feed for a person, when:
- two statuses of one kind meet;
- done meets skipped;
- blocked meets anything.

**Keys given alike on two clones** (`sidedb/renumber.rs`, ADR-009): before the next change, the task with the higher item ID takes the next free number and keeps its old key as an alias. This is atm code, not CEL: sidedb's rules see one field of one item.

**Moved out:**
- the worker rule, to ATM-1085, with the worker field;
- listing sidedb projects in the workspaces, to ATM-1178. The registry's sidedb fallback this task had added is gone again.

The range also holds ATM-1083's commit (7cfa7f7, the archive on sidedb, its own review CR-530). This task's commits are 4cd47df, 76227f4, 063c41f and 47cd0a1.

What to check:
- `sidedb/tests.rs`: `a_status_set_apart_on_two_clones_is_settled_by_kind`, a table of eight cases on two in-memory clones (settled cases report no clash, null cases report one on `status`), and `keys_given_alike_on_two_clones_are_settled_alike_at_the_next_change`.
- Whether blocked against an unfinished status should also be null (my reading of ADR-012 §6, which names only finished against blocked).
