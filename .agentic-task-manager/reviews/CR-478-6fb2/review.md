+++
id = "01a29000-7652-764e-9ebf-c25aefd76fb2"
number = 478
title = "Component styles out of app.css"
status = "approved"
tasks = ["ATM-1144"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T20:31:19Z
updated = 2026-12-19T20:39:39Z
+++

Component styles out of `app.css` (ATM-1144). A rule moved into a component's `<style>` only where that component alone writes the class. A class two or more components use stays in `app.css`, under a comment naming its users.

## What moved
22 steps, one area each, in commit order:
- footer, About, the dialogs, the workspaces, Settings' tab lists
- the project selector and logo, the Progress popover, the Activity deep dive, the rings
- Filters, the velocity charts, By component, the List rows, the update notice, the landing page
- the project card, the overview toolbar, the All projects board
- the Timeline (frame, lanes, All projects' lanes, the last two weeks), the Agents tab
- the overview's Progress and Agents, the Project tab, the time per task
- Activity's heading and period stepper, the charts' idle bands, the time split
- the burndown chart, InfoTip, the Progress tab's filter banner, the sprint table, the releases
- the scope bar and its sprint facts, the sprint marker, the stranded sprint badge
- the dependency graph, its toolbar and minimap, the needs-you list

An element drawn by a child component or passed in a snippet is styled with `:global(...)` under the owner's class (InfoTip's popover text, HintScroll's scroller in the needs-you list).

## What to check: specificity
A scoped rule weighs more than the global one it replaces. A declaration that used to lose to a later rule in `app.css` can now win, and change the look. Before each move I checked for such later rules. Where one existed:
- **The last two weeks card** (bdbed3c, a fix of d6f4b73). `.tl-recent-card`'s `min-height: 0` and `gap` had always lost to `.project-card`'s. Scoped, they won, and a project's card shrank. They are dropped, so the card keeps its height.
- **Rules already dead are dropped, not moved.** Examples: `.period-label`'s weight lost to `.panel-heading span`, and `.graph-zoom-level`'s width and size lost to the toolbar's rule. Each place says so in a comment. Also dropped: the unused `.idle-swatch` and `.project-card-counts`.
- **`.scope-facts > *` stays global** at one class. Scoped, it would outweigh the colors that beat it now (`.scope-filtered`, `.scope-done`, `.sprint-review-pending`, `.sprint-due.overdue`, `.scope-leftovers`).

## What stays in app.css
- **Theme hooks:** the Kanban and the document viewer. The sticky-notes and hand-drawn themes restyle their classes from their own global files. Scoped rules would outweigh those overrides, so they stay as they are.
- **Shared kits:**
  - the card frame and label
  - the time views' toolbar, ticks, bars and labels (Agents and the Timeline)
  - the phase table (SprintTable, ComponentTable)
  - the section heading row and range picker (Progress tab, overview, Activity)
  - `.progress-empty`, `.attention-chip`, `.sprint-state`, `.scope-leftovers`, `.graph-controls`, `.graph-dimmed`
  - the compact menus (Refresh, Settings, the app's menus)
  - the tab strips, the select box, the searches
  - the workspace screens' and Settings' kits
  - the List group header, the badges and chips
- **Print styles and the page layout**, which are global by nature.

**Proposed follow-up:** turn the larger kits into components of their own, so their styles move with them. Candidates: the card frame, the time views' toolbar, the phase table and the section heading row. I can draft the task if you want it.

## Tests
- svelte-check: 0 warnings after every step. It flags an unused selector, so each moved selector still matches something.
- The functional specs of each area pass. The unit tests (2326), the component tests (903) and the repository checks (987) pass. The TimeSplitBar test now reads a segment's part from its classes, because the element also carries the scope class (7ca1b29).
- The full functional run: 13 failures in the review page, the reviews diff viewer and Mermaid, with the screenshots running beside them (the functional step still runs them). Run alone, all of these pass, and the one that failed then (`reviews.spec.ts:2875`) passes five times in a row. This looks like load sensitivity, nothing this change touches. Worth its own look.
- **Screenshots, checked locally.** My machine differs from CI's in monospace glyphs (task keys, `code`, chips, ⌘, ▸), so many shots differ locally before and after this work. For each area I compared the counts with HEAD (stash check) or looked at the diff images.
  - Exact matches: scope bar, scope menu, needs-you list.
  - Differences only in those glyphs: project card, overview, Agents, Progress tab, the progress panels, the release view, the list by sprint, the dependency graph, all themes.
  - CI's run is the one that counts.
