+++
id = "01a23329-432f-7045-bc79-9d1f0bc875af"
number = 232
title = "All projects' in-review cards link their code review; the tab-focused window never scrolls sideways"
status = "approved"
tasks = ["ATM-833"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T19:51:11Z
updated = 2026-12-01T19:59:55Z
+++

Two follow-ups: All projects' in-review cards link their code review, and the tab-focused window never scrolls sideways.

## The CR link on All projects' cards
- **What you see:** on All projects' Board and List, an in-review card has its review's pill (CR-7 · Waiting for review, *needs you*), as a project's card does. A click opens the review's page in the card's project, not the task's details.
- **How:** atm's summary gives a review column's card its `review` (`{id, ref, status}`), the same value as a task view's `derived.review`, from the same reads. The cards draw the existing `ReviewLink`.
- The security doc has the new field's entry.

## The window never scrolls sideways (tab-focused)
- **The cause:** a two-finger sideways swipe on something wider than the window scrolled the whole page. The title bar only sticks to the top, so its start slid under macOS's window buttons.
- **The fix, tab-focused only** (the webapp and project-focused untouched):
  - the window doesn't scroll sideways, and doesn't bounce;
  - the body clips what is wider. Fixed elements (the sidebar, menus, popovers) aren't clipped by it;
  - the title bar's page part cuts what doesn't fit at its end, rather than widening the bar.

## Checks
- Check, unit tests, clippy and fmt.
- atm-lib's new summary test.
- The full e2e (707). New: the review link on the Board and the List (`all-projects-board.spec.ts`), and the window not scrolling sideways with something 4000px wide in the page and in the title bar (`app.spec.ts`).
