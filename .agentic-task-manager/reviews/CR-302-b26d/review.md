+++
id = "01a2628a-63c6-72d1-9e16-0a052e44b26d"
number = 302
title = "ATM-943: atm_common::py retired"
status = "approved"
tasks = ["ATM-943"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T00:39:26Z
updated = 2026-12-11T00:47:23Z
+++

ATM-943: `atm_common::py` retired (CR-299 c14: "they all need to go, we do not have any python in this repo any more").

What to check:
- **Where what was kept went.** `atm_common::json_text` (`to_json`, the pretty JSON atm writes; `as_text`, a value's text as it is, anything else as its JSON) and `atm_common::quote` (`quoted`, the quoting messages use, `repr_str`'s algorithm; `quoted_value`, a text quoted and any other value as compact JSON; `invisible_format`, which `output.rs` strips too).
- **What was Python's own went:** `strip`/`splitlines` are `str::trim`/`str::lines`; each `truthy` is the check the caller means (`== Bool(true)`, a non-empty text or list, an object; `migrate.rs`, `migrate/phases.rs`, `server_record.rs`, `new_task.rs`, `claim.rs`); `py_str`/`py_str_opt` a typed read or `as_text`; `capitalize` the vocabulary's private `label_of`; `dumps` `serde_json::to_string`; `py_number` and the lease's `{:g}` a number's `Display`.
- `components::fnmatchcase` is `glob_matches` (its crate-private wrapper of that name went).
- **No comment names the Python atm** or a Python function as the spec (`grep -rni python crates app/src-tauri/src` leaves only atm-docs' `.py` → `python` highlighting). Most went with their parenthetical; where the comment said why (a sort's stability, a glob's rules, path normalization) it now says it in its own words.
- **Behavior (for the changelog):** a message naming a value that isn't text shows its JSON (`null`, `true`, `{"number":"x"}`, `["UC-1"]`, where it showed `None`, `True`, `{'number': 'x'}`, `['UC-1']`): doctor's malformed fields, `atm task add`'s refusals, the vocabulary's checks (a status with no kind: `has the kind none`). The lock's unreadable owner fields say `unknown`. Days kept and lease minutes print as numbers (`3`, not `3.0`). A whoami answer is an atm server's only with `"atm": true`. A hook's `session_id` that isn't text is no session. `None` printed for a field a line lacks (task, claim, sprint, release lines) is unchanged.
- The handoff's ATM-943 section and the diagram's `NoPython` node; ATM-944 (no `serde_json::Value` in production code) follows.

Checks: clippy clean, 2344 unit and integration tests, the CLI suite.
