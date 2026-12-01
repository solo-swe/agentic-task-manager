+++
id = "01a232bb-230f-763c-b8c1-4443fa7cb6d4"
number = 228
title = "Each tab's bar in the app's title bar"
status = "open"
tasks = ["ATM-830"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T17:50:54Z
updated = 2026-12-01T17:50:54Z
+++

In the tab-focused app the window's title bar now carries the tab's own bar, so the tab's content starts right under it. The browser and the project-focused layout are unchanged.

## What moved up
- **A project's tabs and All projects':** the row under the title bar is gone. Its search and Filters (the icon), the summary (*12 tasks across 3 sprints*, the archive toggle, what needs you) and the Progress and Activity pills now sit on the title bar's line, after the tab's title. *— loaded from tasks.json* stays in the browser only.
- **Sub-tabs** (Board · List · Dependencies, Progress · Agents, All's Board · List): on the title bar's line too, a little smaller.
- **A review's page:** its title row (Back, `[ATM-1] CR-7 Title`, the status, Poke, Approve or Submit review) takes the title's place in the bar. The Overview · Diffs · Comments tabs and the diff tools stay on the page, at its top.
- **A document's page:** its title, path, Copy path and Open on GitHub take the title's place.
- **Narrow windows:** the pills go first (under 760 px of room), then the summary (under 520 px); the title and the review's name cut short with …. There's no overflow menu yet: say if you want one.
- **Dragging:** the bar's empty space still drags the window.

## How
- `shell/title-bar.svelte.ts` and `InTitleBar.svelte`: a page wraps its bar in `InTitleBar`. Tab-focused, it is drawn in place in one element, which moves into the title bar; elsewhere it stays where it was.
  - The part stays the page's: it updates and goes away with the page.
  - My first version drew the page's snippet from the title bar, which updated it before its page went away: a closed document threw and Back got stuck.
- The review tool and the document viewer take a `titleHost` snippet prop, as they read no dashboard state.

## Not done
- The task page (its header is the details panel's).
- The Inbox and Documents pages' own toolbars.

## Checks
Check, unit tests (2,431; new `InTitleBar` tests: hosted in order, gone with its page, the rest untouched, a redrawn bar takes the parts in, the title replaced, project-focused in place), the full e2e. One timed review test once took 244 ms of its 200 ms budget with the machine loaded; alone, 106–113 ms, as before. I couldn't look at it in the app here: worth a look on a narrow window and on a review.
