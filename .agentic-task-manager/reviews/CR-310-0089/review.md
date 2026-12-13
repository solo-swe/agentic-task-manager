+++
id = "01a26356-32d3-77a6-9b88-1f9b8eef0089"
number = 310
title = "Unit coverage of atm-common, atm-vcs, atm-review, atm-api and atm-docs, case by case"
status = "approved"
tasks = ["ATM-947"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T04:22:03Z
updated = 2026-12-11T05:05:25Z
+++

ATM-947: the lower crates' unit coverage, case by case. atm-docs and atm-review at 100%, atm-vcs 99.94%, atm-common
99.60%, atm-api 95.83%, the floors raised to them; `cargo make coverage-combined` passes, with system git
(`crates/atm-vcs/src/git/system.rs`) the first adapter on the allowlist, every line run by the integration tests.

What to check:
- The seams: `SystemGit` moved to its own file; `assets.rs` takes the bundle, proxy and asset list as values; whoami's
  answer read by `identity_answered`; the review folder's counter folder and working copies decided from git's answers
  (`counter_dir_in`, `working_copies`, `list_in`).
- The fakes: `FakeRepository::unlisted_history` and `unreadable`; the routes' `unopenable` project.
- What was removed as no input reaches it (listed in the handoff's ATM-947 section): is each truly unreachable or
  unused? In particular `back_to_todo`'s fallback (the vocabulary refuses statuses with no to-do one) and `quoted`'s
  `\U` form.
- One behavior fix: `Layout::adopt` now clears the record's default for the field it takes, so the other record's
  value is written (it was dropped).
- The security check I24 now names `atm-vcs/src/git/system.rs` as where git is started.

Left for later tasks (in the handoff): atm-api's `serve`, `listen` and signals and whoami's TCP side (ATM-954), the
document listing's arm for a project that can't be opened (ATM-948), `ATM_NOW` and a missing home (ATM-949),
`pathtext`'s Windows-only branches.
