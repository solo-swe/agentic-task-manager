+++
id = "01a23979-f88f-7135-b801-70c2854d33c3"
number = 258
title = "Help: workspaces and the app’s layouts"
status = "approved"
tasks = ["ATM-879"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-03T01:17:04Z
updated = 2026-12-03T01:17:19Z
+++

The in-app Help (`docs/help.md`) gets workspaces and the app's two layouts.

## What changed
- **Workspaces**, a new section after *Your projects*:
  - what a workspace is: `default` is always there, and a project can be in several;
  - switching: the Workspaces menu; tab-focused, the sidebar's icons (a click or a swipe; the hover's waiting count; the rail's icon); the webapp's switcher;
  - each workspace's own tabs, and that pinned tabs are shared between windows;
  - the Workspaces screen, where it opens from and what it does, saying that removing and deleting never touch a folder or tasks;
  - a project's right-click items, and New Tab's *Add project…*;
  - the `atm workspace` commands, `edit` and `move` included.
- **Layouts and tabs in the app** replaces *The sidebar and tabs*, which still described the scope selector the layouts removed:
  - the setting (Settings ▸ Layout);
  - project-focused: the strip, the chevron and item tabs, + on All projects, Pin;
  - tab-focused: New Tab's chooser, Pinned and Open (dragging, what closes on quit), the title bar's search and actions, tasks and documents as pages, the rail;
  - shared by both: tab titles, each tab's history, ⌘-click and the link menu, tabs per workspace.
- *Your projects*' *Choosing a project* now names the chevron and New Tab's chooser instead of the sidebar's top. The jump links name both new sections.

## Check
- The wording against the app: the Settings label and the CLI's `edit` and `move` commands (in this checkout; the installed atm predates them).
- The heading's slug: the Help's unit test caught an apostrophe in the first title, renamed to *Layouts and tabs in the app*.

## Tests
- `HelpDialog` (every link within the page goes to a heading that exists) and `american-english`;
- the Help e2e spec;
- the check;
- the full functional e2e (681), run after the workspaces section; the layouts section changes only the text.
