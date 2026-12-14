+++
id = "01a26e97-0dcc-7122-a0af-11d85c8cb6fe"
number = 361
title = "atm db init --dry-run says what the real run would do"
status = "approved"
tasks = ["ATM-971"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T08:48:42Z
updated = 2026-12-13T09:00:35Z
+++

The dry run of `atm db init` now makes each decision the same way the real run does. It used to print a fixed line.

- **atm-db:** `merge_driver_setup` works out what is missing (the driver in git config, the `.gitattributes` line) without changing anything. `set_up_merge_driver` does that work and returns what it did. `ensure_merge_driver` behaves as before.
- **atm-lib:** `plan_project_setup` decides the meta keys, the `meta.id`, the repository address and the git setup without writing. `StoreSetup` and `ProjectSetup` now say whether the driver was registered.
- **CLI:** the dry run lists only the steps that would change something, then what is already in place. `--json` gives the same keys as the real run, plus `gives_id`. The real run now says "Already registered" when the driver was already there. A meta file that isn't a JSON object is refused in the dry run too.

**Tests**
- A table-driven unit test covers four starting states: fresh, fresh with a meta file, task data without an id, and task data with one. For each, it runs the dry run, checks nothing was written, runs the real run, and checks the two agree.
- `plan_lines` has a unit test for the git cases.
- A CLI suite test covers FIG's case, a fresh clone with the `meta.id` and `.gitattributes` committed. The dry run announces only the driver, and the real run registers only the driver.
- Results: CLI suite 962 pass; nextest on atm-db, atm-lib and atm-cli 1548 pass; clippy clean.

What to check: the wording of the dry-run lines, and the new `driver_registered` key in `atm db init --json`.
