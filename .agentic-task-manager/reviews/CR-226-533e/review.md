+++
id = "01a2329b-efd0-709d-a778-de5ca980533e"
number = 226
title = "Timeline as its own tab, out of Analysis"
status = "approved"
tasks = ["ATM-827"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T17:16:50Z
updated = 2026-12-01T18:21:41Z
+++

The Timeline is its own tab now, out of Analysis, for a project and for All projects.

## What you see
- **The items:** Overview, Inbox, Tasks, **Timeline**, Code Reviews, Documents, Analysis for a project; Overview, Tasks, **Timeline**, Code Reviews, Analysis for All projects. The same in the app's sidebar and on New Tab (calendar icon).
- **Analysis** keeps Progress and Agents as its sub-tabs; the Timeline has none.
- **Addresses unchanged** (`/projects/<id>/timeline`, `/timeline`): links, `atm://` links and the Overview strip's link work as before.

## How
- A `timeline` item in `address.ts` (`ITEMS`, `ALL_ITEMS`, the view's item), its name and icon, its one view in `tabs.ts`; `VIEWS` and the route matcher's list in the items' order.

## Checks
Check, unit tests (2,421), the full e2e (697).
