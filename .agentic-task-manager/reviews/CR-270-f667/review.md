+++
id = "01a23f1f-865b-7091-b7b0-2c96dc69f667"
number = 270
title = "Project-focused: roughly one tab per project, no pinning or freezing"
status = "approved"
tasks = ["ATM-892"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-04T03:36:00Z
updated = 2026-12-04T06:49:34Z
+++

Project-focused is the simpler layout: roughly one tab per project, no pinning or freezing. One shared tab list; tab-focused's pins and freezes are hidden in project-focused, not lost.

## Designs (first commit)

Aligned on this: the layout design (§1, §4, §5.1, §7, §8 item 4 settled, §9), the workspaces design (§1, §3, §7, §9; §1 also now says the app's title bar has no switcher, as §7 already did), the tabs design (a note under §4.5's table) and the Help (project-focused part; freezing moved to tab-focused's part; "the same tabs in both").

## Project-focused, in the code

- **The strip:** pinned and frozen tabs drawn as every tab: title, ×, no pin mark (ee282614's is gone), no snowflake.
- **A tab's right-click:** no Pin, Unpin, Freeze, Unfreeze or Duplicate. Close Other Tabs closes the pinned ones too, as they are ordinary tabs here.
- **No freezing:** the frozen rule (`useElsewhere`) applies tab-focused only.
- **Roughly one tab per project** (`AppTabs.projectTab`, `visit`; `tabActions.open`; the layout's `useElsewhere`):
  - ⌘-click, ⇧⌘-click, a middle click or *Open in New Tab* on an item of this tab's project: opens here, as a plain click (a card: its details over the board).
  - The same on another project that has a tab: a step in that tab's history, in the background, or brought forward with ⇧⌘ / a plain *Open*.
  - A plain link or the chevron to another project that has a tab: that tab, shown, at that address; no new tab.
  - A project with no tab, All projects, New Tab: as before.

## Effects on the other layout

**Tab-focused changes:** nothing. Its menu, pins, freezing and ⌘-click are as they were; the switch back shows its pinned and frozen tabs as they were.

## To decide

- In the tab of the project itself, ⌘-click now acts as a plain click (the item opens in this tab). That fits one tab per project; say if you'd rather ⌘-click did nothing different from before there (a second tab of the same project).
- Close Other Tabs in project-focused closes tabs pinned in tab-focused (they look like ordinary tabs). The alternative is to leave them, unseen why.

## Tests

Unit: the rule (own project, another with a tab in the background and forward, no tab, All projects, tab-focused untouched; which tab is picked; a visit kept pinned and frozen); the menu per layout; the strip with a pinned, frozen tab. e2e (`@webkit`): pinned and frozen in tab-focused, then project-focused: plain titled tabs, no snowflake, no Pin/Freeze/Duplicate, a review link moves the tab, ⌘-click a card stays in the tab, the chevron to a project with a tab selects it; back in tab-focused still pinned and frozen. The multi-tab tests that need two tabs of one project (Submit review form, ⌘-click background tabs, a review's ⌘-click) run tab-focused now; the project-focused Pin test is gone. Checks, unit tests (2,754) and the functional suite pass.
