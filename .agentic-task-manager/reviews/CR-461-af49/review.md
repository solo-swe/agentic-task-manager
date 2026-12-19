+++
id = "01a28b55-76f1-7545-bf27-411e0926af49"
number = 461
title = "Settings ▸ Sidebar: minimal or card tabs"
status = "approved"
tasks = ["ATM-1110"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T22:46:03Z
updated = 2026-12-19T04:12:07Z
+++

Settings ▸ Sidebar gets a **Tab size** choice: *Minimal* (the default, as before) or *Card*.

As cards, a Pinned or Open tab of a task's page, a code review or a document shows, under its id line, the title of what it shows on up to two lines. Tasks and reviews also show their status, under the page's icon, in the colors the Kanban and the reviews list use. A page with no title of its own (a project's Tasks, the Overview, Settings) stays one line, and so does the rail.

## Where the title and status come from

From what the page already has; nothing new is asked of the server.

- **Tasks:** the project shown, or one of the last few kept (`dashboard.cardTask`). The kind is atm's (`taskKind`); the label is the project's own vocabulary's.
- **Reviews:** `reviews/known.svelte.ts`, which already kept their statuses for a task's review link, now keeps their titles too. It is filled by the Code Reviews tab and now by the Overview's Reviews too.
- **Documents:** a new `known-documents.svelte.ts`, filled by the Documents page's listing and by each document the viewer loads (`documentTitle`, as the viewer titles it).

A tab whose item isn't known yet stays one line until it is.

`lib/tab-cards.ts` holds the rule, as a pure function over those sources: the card follows what the tab's title names (a task's page, else a document, else a review).

## Check

- The [test report](docs/test-reports/ATM-1110/report.md): minimal and card, titled and grouped, light and dark, and the settings preview.
- The status icons: done is a check, in progress a play triangle, in review an eye, blocked a pause, to do a dash; a review with changes asked is a turn-back arrow. Say if you'd like others.

## Tests

- Unit, all passing (2,258), with the coverage gate passing:
  - `tab-cards`, `known-documents`, `known-reviews`;
  - `state` (`cardTask`, and the setting kept), `sidebar-look`, `project-documents`.
- Component: `Sidebar` (5 new) and `SidebarSection` (the choice and the preview).
- e2e: `card-tabs.spec.ts` in Chromium and WebKit.
- The full e2e suite: 801 passed; the only failures are the 69 visual specs, which don't match outside Docker.
