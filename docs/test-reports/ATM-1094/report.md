# ATM-1094 test report: Settings ▸ General ▸ Notifications

What counts as needing you (four kinds), in which scope (all sprints or the active one), and where the count shows
(the app's icon, the title bar, a project's tab, and the system notification).

## Setup

The dashboard in app mode (Playwright's `asApp`, the e2e fixture), on Linux, in Chromium and WebKit (the app's engine
on macOS), 1280 × 800. One project, `CNT · Counted`, its summary made by this branch's atm:

| Task | Status | Sprint |
| --- | --- | --- |
| T-1 | in review | Now (active) |
| T-2 | blocked on you | Later |
| T-3 | to do with you, ready | Later |

## What was checked

| Step | Expected | Result |
| --- | --- | --- |
| Every kind, all sprints | 3 beside the title bar's title and on the project's row; the window title starts `(3) ` | ✅ [01](01-all-sprints-chromium.png), [WebKit](01-all-sprints-webkit.png) |
| Settings ▸ General: Active sprint only | 1: only T-1 is in the active sprint | ✅ [02](02-settings-active-sprint-chromium.png), [WebKit](02-settings-active-sprint-webkit.png) |
| Tasks in review off, then active sprint only | nothing counted: no count in the title bar or on the row, no `(N)` in the window title | ✅ (e2e) |
| All sprints again | 2: T-2 and T-3 | ✅ (e2e) |
| The count on the title bar off | the title bar's count gone, the row's 2 stays | ✅ [03](03-no-review-title-off-chromium.png), [WebKit](03-no-review-title-off-webkit.png) |
| The count on a project's tab off | the row's count gone | ✅ (e2e) |
| Reload | every choice remembered | ✅ (e2e) |
| The app is told | `needs_you` gets the choice with the workspace and the two switches, again on each change | ✅ (e2e, T-518's spec) |
| In the browser | the icon's and the notification's switches aren't offered; a note says the app has them | ✅ (component test) |

The title bar's "2 need you" chip in 01 is the header's own list of what needs you in the open project,
which Settings doesn't change (nor the project picker's, the workspace switcher's or the overview cards').

## Tests run

- atm-lib's summary tests (32) and the app's badge tests (14), including the new scope and choice tests.
- Dashboard unit tests with coverage: 2103 passed, the floor held; `needs-you-choice.ts` at 100% lines.
- Integration tests: 815 passed. `pnpm run check`: svelte-check, ESLint and Prettier clean, 955 checks passed.
- The CLI suite's `serve.test.mjs`: 57 passed.
- e2e: the two notification specs passed 3 times in a row; the full functional suite passed (758), the 67 screenshot
  tests failing only because they run outside Docker here.
