+++
id = "01a264b2-3967-73d0-a69a-bfcdf6b46d17"
number = 324
title = "Customization: which tabs a project and All Projects show, and in which order"
status = "approved"
tasks = ["ATM-903"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T10:42:11Z
updated = 2026-12-11T10:59:42Z
+++

Customization: which tabs a project and All Projects show, and in which order (docs/ui-simplification-design.md §5, §5.1, §6).

What to check:
- **Kept by atm, not by its backend** (§6 as revised): `Customization` and the lenient `CustomizationRecord` in atm-common; atm-db's `CustomizationStore` (file and memory backends, revision = sha1 of the text); `AtmRuntime::customization` and `customize`; nothing above atm-db names a file.
- **The route** `GET`/`PUT /api/v1/customization`: behind the review routes' checks, 64 KB, `deny_unknown_fields`, every view checked, `If-Match` a revision, a stale one a 409. The app's `customization` and `customize` commands do the same. `docs/security-architecture.md` (I11 and an entry) and `docs/multi-project-api.md` §2.11 updated.
- **The dashboard:** a *Customize…* entry in Settings (app and browser) opens a dialog: the default project view, the All Projects view with Overview's timeline strip, and the page's project's own view. Drag by ⠿ or ⌥↑/⌥↓; the last shown tab can't be unchecked. *Show everything* and *Back to the defaults* ask first, inline.
- **The tabs follow it:** `ViewPanel` and `ProjectsOverview` show the view's tabs in its order; the strip only when on. A link to a hidden tab shows it last, dashed, with *Add to my tabs* (§2.3). A project with no tab in its address opens on its view's first, or keeps the current tab if its view shows it.
- **Changes go one at a time** from the revision the last left; a change a newer one replaced is not sent; a conflict drops the queued ones and shows the other window's.
- The e2e fixture serves the customization, every tab by default, so the earlier specs are unchanged.

Not in this task, noted on ATM-904: the upgrade rule (§7, earlier users start with Show everything) and the project row's *Customize ATM view…*. Until ATM-904, everyone starts with the defaults (Kanban only). The right-click on a tab (*Hide this tab*, *Customize this view…*) isn't done either.

Also: version 0.49.0 with its CHANGELOG and WHATS-NEW entries (dated the sprint's due date); a formatting fix in `tests/scripts/shared-branch.test.mjs` (ATM-900's).

Checks: Rust unit tests and coverage, clippy, fmt; dashboard unit, integration, checks, svelte-check, ESLint, Prettier; the e2e suite, where only the screenshots (not run locally) and five Timeline specs fail. The Timeline failures come from a regression already on the branch (the timeline names a sprint by its ID, since 9fc867bb), filed as ATM-960.
