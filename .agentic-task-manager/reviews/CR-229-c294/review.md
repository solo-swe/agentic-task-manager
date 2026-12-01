+++
id = "01a232cb-8b26-760f-8af1-6b4fe9f0c294"
number = 229
title = "Inbox items named with their project's key: ATM-IN-15"
status = "approved"
tasks = ["ATM-831"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T18:08:49Z
updated = 2026-12-01T18:21:33Z
+++

Inbox items are named with their project's key: **ATM-IN-15**, so a name says which project's item it is (CMD-IN-15 is another).

## What changes
- **Shown everywhere as `ATM-IN-15`:** `atm inbox list`, `show`, each move's line, `--json` (a `key` beside `id`, as tasks have), the REST answers, the Timeline (its inbox lane's hover text, `atm project timeline`), the Inbox page and *Asked of you*. A project without a key keeps `IN-15`.
- **Taken either way:** every command and route takes `ATM-IN-15` (any case) or `IN-15`.
  - Another project's key is refused, saying whose item it is: *CMD-IN-1 is an item of CMD's inbox, not ATM's*.
  - In `atm inbox show` and `reply`, another registered project's key reads that project's item instead, as `--project` (or `KEY:IN-3`) did.
  - `atm db unarchive ATM-IN-3` works too.
- **Stored as before:** `inbox.json` keeps `IN-15`, and so does a task's `from`. The key is derived, as a task's is, so old files, merges and older atms need nothing.
- **Docs:** `atm docs commands` and `/atm-triage-inbox` use `ATM-IN-3` (the skill tells an older atm to use `IN-3`); `docs/inbox-design.md` notes it; a written skill review in `docs/security-architecture.md` (no sandbox run).
- In passing: *only an created item* became *only a created item*.

## Checks
- **Rust:** cargo tests (atm-common's naming and parsing; atm-lib's keyed project: found by either name, another key refused, messages named), clippy, fmt.
- **CLI scenarios:** 3 new, 3 updated.
- **Dashboard:** unit tests (`inbox-name`, the timeline text, the skill's commands), the full e2e (697).
