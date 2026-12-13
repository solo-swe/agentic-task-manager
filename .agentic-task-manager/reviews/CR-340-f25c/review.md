+++
id = "01a2693a-297f-7597-b8c3-5c8403c4f25c"
number = 340
title = "Settings and Help as pages, and the task cards’ chips in Look"
status = "approved"
tasks = ["ATM-964", "ATM-905"]
author = "claude:04883633"
reviewers = []
created = 2026-12-12T07:49:09Z
updated = 2026-12-12T07:49:18Z
+++

Settings and Help become pages of their own (ATM-964, from the mock approved in CR-336), and the task cards' chips move into Settings ▸ Look (ATM-905, after CR-330).

## Settings (`/settings/<section>`)
- One page, a tab in the app (the one already open is shown again), its own address in the browser. Opened from the ⋯ menu's Settings… and the app's Settings… (⌘,). The settings sheet, the Customization dialog and the About dialog are gone.
- Sections:
  - **Look:** mode, board style, color theme with its colors, and **Task cards**: which chips the cards show, in which order, each as Text or Color. A sample Kanban column, using the real card, follows each change.
  - **Documents:** the document style and text size.
  - **Header and tabs:** the header's pills on top, then each view's tabs, with Show everything and Back to the defaults.
  - **Features:** master switches with finer ones (Tasks, Code reviews, Inbox, Timeline, Analysis, Projects). Timeline is one switch for both Timeline tabs. The new Projects card has **Workspaces**, with Remote projects marked Soon.
  - **General:** Updates (auto-refresh) and Notifications (the app's icon count and notifications).
  - **About:** version, license, source, author. No What's new button.
- A search box finds a setting by name.
- The Settings and Help pages, and the Workspaces screen, have the full title bar with the project chooser, which is how you get back to a project.

## Help (`/help`)
- A page of its own with topics, opened like Settings. The Help dialog is gone.

## The ⋯ menu and the title bar
- The ⋯ menu: the mode switch, Settings…, Workspaces… (with the Workspaces feature on), Help and What's new. What's new says "new" while this version's notes are unread.
- The version pill beside the project chooser is gone. The version stays in the status bar, which also opens What's new.
- Configure Workspaces… is no longer in the project chooser.

## The Workspaces feature
- Off, nothing about workspaces shows: no Workspaces… in the ⋯ menu, no Workspaces menu in the app's menu bar, and no workspace switcher, mark or swipe in the app's sidebar.
- On, the menu bar's last item is **Workspaces…**, named as in the ⋯ menu.
- In the app, the Workspaces screen opens as its one tab, like Settings, from every way into it: the ⋯ menu, the menu bar, the sidebar's + and right-click, and a project's right-click.

## Also
- Project monograms (the initials when a project has no logo) are larger and bolder everywhere.
- `atm serve` knows the new pages (`crates/atm-api/src/pages.rs`), and atm keeps the new features (`crates/atm-common/src/customization.rs`).

## Not in this change yet
- **CR-330's colors:** a color you pick for each label and component is not built. The Text/Color choice is there, but the color is the automatic one. Do you want it here, or as a task of its own?
- **e2e specs:** some still drive the old dialogs (customization, theme, documents, refresh, logo, widgets, help, about, and the About tests in projects.spec). I'll update them, then run the whole suite.
- **Docs:** CHANGELOG and WHATS-NEW entries, docs/settings-page-design.md as built, and docs/security-architecture.md for the new routes.

## Checked
- svelte-check, ESLint, Prettier, cargo fmt and clippy are clean, and the repository checks pass (879).
- The unit and component tests of every area touched pass, and so do the app's menu tests and atm's customization and pages tests.
- The e2e specs for What's new, the status bar, workspaces, the Workspaces screen and the app's workspace tests pass.
