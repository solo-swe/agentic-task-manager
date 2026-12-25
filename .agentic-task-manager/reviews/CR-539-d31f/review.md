+++
format = 2
id = "01a2aabf-81cb-7045-8088-2dcafcead31f"
number = 539
title = "ADR-021: scoped changes and the change set"
status = "approved"
covers = ["ATM-1286"]
author = "claude:1e915263"
reviewers = []
baseline = "bb5e704f6e3444bb3f56d3715abe65addb8fa46d"
created = 2026-12-25T01:10:07Z
updated = 2026-12-25T03:19:06Z
+++

The change set, decided: ADR-021 (docs/adr/ADR-021-scoped-changes-and-the-change-set.md), and the line in the lean-commands design pointing to it.

What to decide: option B. Rules declare a **scope** (the settings, tasks by ID, their dependencies or the tasks naming them, the agent's active tasks, or everything) and keep editing a `ChangeData` record, now holding only that scope. The store compares the scope before and after and writes that difference, the **change set**. Option A (every rule emits explicit operations, 45 rules rewritten) stays open for rules that gain from it.

Worth checking:
- The risk of a rule reading beyond its scope and seeing too little, and the three guards against it (the partial mark with its helpers asking the store, tests on a store answering only the scope, the CLI suite on both stores).
- The order of h1 to h4: per-task rules first; renames, archive and convert stay on everything.
- Undo working on change sets.

Nothing of h1 to h4 starts before this is decided.
