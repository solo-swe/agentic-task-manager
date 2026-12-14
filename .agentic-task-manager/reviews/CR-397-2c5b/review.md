+++
id = "01a2755f-b315-73d9-8d2e-90c03ea52c5b"
number = 397
title = "Addresses for remote projects: /projects/<id>@<machine>/…"
status = "approved"
tasks = ["ATM-1040"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T16:25:35Z
updated = 2026-12-14T16:26:05Z
+++

A remote project's pages are under `/projects/<id>@<machine>/…` (design §5.3). Test report with screenshots: `docs/test-reports/ATM-1040/report.md`.

## What changed
- **The page** (`address.ts`): the `@` is written as it is (`/projects/atm@build-box/kanban`), and `%40` is read too. An ID that isn't the form stays encoded. `PAGE_PATH` takes `@` only as `<id>@<machine>`, with the machine's ID as atm takes one (1 to 32 letters, digits and `-`, not starting with `-`).
- **atm serve** (`pages.rs`): the same form, on every project page.
- **The app's `atm://` link check** (`links.rs`): this needs a careful look, since it is I28's check. It refused any `@` before, and `open_window` and the saved tabs go through it, so a remote project's page couldn't open in a new window or come back with its tab. It now takes `@` only in the project's segment and only in the form. I28 says so.
- **A project the workspace doesn't list** (`UnknownProjectNote`, with its decision in `unknown-project.ts`):
  - On a machine the app doesn't list: *No machine “…”*, with *Add a machine…*, which opens the dialog.
  - On a machine it lists: *No project “…” on Build box*, with *Configure Workspaces…*.
  - In the browser: that projects on other machines open in the app. The browser asks no machine.
- **Docs**: `docs/multi-project-api.md` §2.7 has the new row, and design §5.3 has an "As built" note.

## Tests
- `address.test.ts` (reading, writing, `PAGE_PATH`), `links.test.ts`, `unknown-project.test.ts`, `UnknownProjectNote.component.test.ts`.
- atm-api's `pages` tests and the app's `a_remote_projects_page_opens_and_an_at_sign_elsewhere_does_not`.
- 3 new tests in `remote-projects.spec.ts`: the address from page to page, the unknown machine, and a project not in the workspace.

## Checks run
Unit (1958), integration (782) and repository checks (932) pass, and so do svelte-check and ESLint. Clippy is clean on the whole workspace. The remote-projects e2e spec passes (7).

## To check
- *Add a machine…* opens the dialog empty. The link names the machine's ID, which isn't necessarily its host, so nothing is filled in.
- In the browser, the page names the machine by its ID (`“atm” is on box`), since the browser knows no machine names.
