+++
id = "01a2631b-8ace-7749-bf4e-b9961c38a628"
number = 308
title = "ATM-918 closing: unit coverage, the front ends' commands tested alone, the report"
status = "approved"
tasks = ["ATM-918"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T03:17:59Z
updated = 2026-12-11T04:19:05Z
+++

ATM-918's closing step: unit coverage, every front end's commands tested alone, all checks, and the coverage and timing report. The follow-ups (ATM-919 to ATM-944) were each reviewed in their own review; the plan and what each step did are in [docs/atm-918-handoff.md](docs/atm-918-handoff.md), and where each abstraction stands in [docs/atm-918-abstractions.comp.md](docs/atm-918-abstractions.comp.md).

## What to check

- **The report** (the handoff's "ATM-918: unit coverage and timing"): unit line coverage 92.8% (89.6% when this step began), 95.7% without the files decided integration-only in ATM-926 and ATM-927 (processes, git, real watchers, the network). Is that list the right one, and is what is left unit-testable (listed there) fine for a later pass?
- **The app's commands** on a mock app over memory parts (`app/src-tauri/src/commands/*/tests.rs`, `session/command_tests.rs`, `menu/command_tests.rs`, and the window, badge and navigation tests): each answer compared with atm-lib's, each refusal by its kind, and that a refusal writes nothing. Workspace writes are read back through the app's own state.
- **What the mock can't do**, left to the integration tests: setting the menu bar (no window menus), notifications (the plugin), the updater (it fetches the release manifest).
- **Store tests in folders of their own**: the migration's file paths, the JSON store's other working copies and stored data, the folder review store's stamp, pokes and first round. The session file's tests moved from `integration_tests` to unit tests on a `TestDir`.
- **The CLI**: `db`, `inbox` (another registered project's inbox, on an atm listing two projects: `test_project::two_projects` and `folder_on`), `docs`, `version`, the vocabulary rename's refusals, and task labels in lines.
- **Test fixtures added**: `reviews::test_support::project_on_in` (a project on version control in a runtime the test gives, for a state folder of its own).

## Seen, not changed

`atm inbox reply WEB:IN-1 --answer r1 …` prints `IN-1: r2 answers r1`, without the project the item is in, where `atm inbox add --project WEB` prints `WEB-IN-1`. The test records it as it is. Should it say `WEB-IN-1`?

## Checks

clippy clean; nextest 2,426 tests pass; the CLI suite 959 pass, 0 fail; `pnpm run check` passes (838 tests).

ATM-918's own earlier commits (steps 1 to 7, R1 to R4) aren't in this range. If you want them reviewed here too, say so and I'll add a round.
