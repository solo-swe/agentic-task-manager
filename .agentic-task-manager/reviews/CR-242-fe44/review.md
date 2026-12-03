+++
id = "01a2345f-4505-761c-9f73-ea5a9ab5fe44"
number = 242
title = "Design: workspaces in the app, as spaces in the sidebar"
status = "approved"
tasks = ["ATM-792"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T01:29:48Z
updated = 2026-12-02T02:55:12Z
+++

Workspaces in the app, from IN-11 and the choices you made in the session.

## Your choices, as written
- **Workspaces as spaces:** each workspace has its own Pinned and Open tabs, and switching swaps them in the same window (§3).
- **The switcher:** a row of icons at the bottom of the sidebar (emoji or initial, in a color), with `+`, overflow, `⌃1`–`⌃9`, a swipe and right-click (§4).
- **Projects:** added and removed on the workspace's page, through New Tab's *Add project…*, and by right-clicking a project (§5).
- **The Workspaces menu:** in both layouts. Project-focused keeps the title bar's switcher, as the webapp does (§6, §7).

## New, for you to check
- A window shows one workspace at a time, and two windows can show the same one. That replaces ADR-003's "one window per workspace" (§3, Q1).
- The app writes workspaces for the first time. I27 changes, and folders from the picker are checked as `atm db init` checks them (§8).
- §9 has 4 open questions: an ADR or a note, the webapp's share, starting a project from a folder, and whether two windows share pins.
- §10 proposes 8 implementation tasks.

There are four wireframes: the sidebar with the switcher, the workspace's page, New Tab's *Add project…* row, and the alternatives you didn't pick (§8a).
