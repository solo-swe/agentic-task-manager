+++
id = "01a22f2a-ee35-7408-9d5b-636f9ca32fc6"
number = 207
title = "The layout setting: Project-focused or Tab-focused"
status = "approved"
tasks = ["ATM-803"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T01:14:32Z
updated = 2026-12-01T05:31:37Z
+++

The app's **Layout** setting (docs/tab-focused-layout-design.md §3), the first task of the tab-focused layout.

- **Settings ▸ Layout**, in the app only: *Project-focused* (the default) and *Tab-focused*, each with a line saying what it is. A choice applies at once: the page and its tabs stay.
- **Kept** with the app's other settings (`prefs.ts`, `layout`). An unknown stored value reads as Project-focused.
- **The web** has no choice and is always project-focused, whatever an app on the same origin chose.
- **What the next tasks read:** `dashboard.layout` (the layout shown: the choice in the app, Project-focused on the web), and `data-layout` on `<html>`, beside `data-theme`. Nothing draws differently yet; ATM-804 (project-focused) and ATM-807 (tab-focused's sidebar) build the layouts on it.

Worth a look: the two lines' wording, and the setting's place (after Text size, before What needs you).

**Tests:** unit (the layouts, `knownLayout`, `layoutIn`, `data-layout`); e2e in the app (the default, Tab-focused applied at once, stored, kept after a reload, back to Project-focused) and on the web (no control, Project-focused with `tab` stored). The checks, 2210 unit tests and the full e2e (666) pass.
