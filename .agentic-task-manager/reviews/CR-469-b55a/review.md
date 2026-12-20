+++
id = "01a28d79-6d49-73bb-89f3-4209fd3cb55a"
number = 469
title = "ATM-745: the review page and state split, one request function, styles in components, Bits UI controls"
status = "approved"
tasks = ["ATM-745"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T08:44:35Z
updated = 2026-12-19T09:54:15Z
+++

ATM-745, the rest of ATM-683: the review page and the state split by concern, one request function, styles in their components, and the hand-made controls as Bits UI pieces. No behavior change was intended. The one exception is Home and End in the project selector, below.

The range has other tasks' commits between ATM-745's. Its commits:

- `227cc36` the review page split into components under `src/lib/reviews/`
- `bb12995` the app update (`update-offer.svelte.ts`) and the project cache (`project-cache.svelte.ts`) out of `state.svelte.ts`
- `f1917db`, `cf7ff58`, `55511b6` the cards' `SprintBadge` and `TaskWaits`, the Progress and Activity popovers on Bits UI, and no `div role=button` left
- `3f7793e` `request()` in `api/http.ts`: one answer type, errors mapped once, used by the review, workspace, document and customization calls. In the app, `since` is ignored (D14, Hakan's answer).
- `600b7aa` the `.detail-*` styles out of `app.css` into Dialog, DetailPanel, TaskPage and TaskDetails. The screenshots match the old ones.
- `71ae580` the project selector on Bits UI's Combobox. The current project stays `aria-selected`, and the keyboard's row is `data-highlighted`. Its screenshots match the old ones. [Test report](docs/test-reports/ATM-745/report.md)

## To check
- **The selector's Home and End** now move the caret in the filter, as the WAI-ARIA combobox pattern has them, rather than jumping to the first and last rows (Bits UI's input does that). The e2e checks the arrows instead.
- Left to follow-ups, as answered: the saved view and the loader out of the state class (ATM-1143), and the rest of `app.css` (ATM-1144).

## Tests
Unit tests (2294) with coverage at its floor, integration tests (903), checks (985), svelte-check and eslint. The functional e2e, the timed and the WebKit projects pass. The 69 screenshot failures outside Docker are the same as before.
