+++
id = "01a26081-b9e4-766d-b793-2b46355d08df"
number = 287
title = "The project's meta, private to the record"
status = "approved"
tasks = ["ATM-924"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T15:10:44Z
updated = 2026-12-10T17:47:44Z
+++

The project's meta, private to the record (ATM-924).

What to check:
- `ProjectRecord::stored_meta` (the stored value, whatever it is) is private; `format` and `key` read through it. The record's own tests still use it (they are its child modules).
- `ProjectRecord::meta()` (the settings when they are an object) is public, documented for the one reader that passes `meta` on whole: the REST snapshot (`snapshot.rs`), which the dashboard reads. Same result as before: an empty object when `meta` is empty or not one.
- The sprints' view of an unmigrated project (`sprints/views.rs`) runs the phases migration on the record's own document (`to_value()`), not on one rebuilt from `meta` and the working tasks: both stores list exactly the record's tasks, so it is the same document. `an_unmigrated_projects_phases_are_the_sprints_the_migration_would_make` covers it.
- atm-lib's archive test support reads `meta` through `to_value()`, as the CLI's test project does.
- No behavior change. The project's key (`Option<&str>`) is left for ATM-925, noted there.

Checks: clippy clean, 1907 unit tests, 199 integration tests, the CLI suite (exit 0), repository checks 838.
