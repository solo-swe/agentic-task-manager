+++
id = "01a27ccc-4b7b-75b0-af27-cb71a4620256"
number = 426
title = "Settings ▸ Sidebar: stripe, project names, tabs grouped by project"
status = "approved"
tasks = ["ATM-1091"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T03:01:33Z
updated = 2026-12-16T04:57:27Z
+++

Settings ▸ **Sidebar**, a seventh section after Header and tabs (`/settings/sidebar`), with a sample sidebar of two projects beside the choices that follows each at once, as the sidebar itself does:

- **Color stripe:** each tab's project color at its left edge, on or off.
- **Project names:** key, name or both, in the Projects rows and the project headers. A tab has little room: with both it gives the key, as before; with name, the name cut short.
- **Tabs:** each titled with its project (as before), or **grouped by project**: in Pinned and in Open, each project's tabs under a subtle header (its logo and name, like a machine's), groups in the order of their first tab, each tab titled without its project. All Projects' tabs and Settings go under *Other* with their whole title. A screen reader hears the project with each tab.
- A dragged tab lands within its project's group (or between groups when its section has none); never inside another project's group. The rail keeps each header's line.
- Remote projects stay grouped by machine, with no setting (ATM-1092).

Worth a look:
- The rules are in `dashboard/src/lib/sidebar-look.ts` (naming, grouping, where a grouped drop lands), unit-tested case by case.
- The headers carry no color stripe: I first gave them one, and it repeated the tabs' (see the report's *Changed after the first look*).
- The kept order of tabs is unchanged by grouping: grouping is only how they are shown, so switching back to titled shows them as they were.

Test report with screenshots (Chromium and WebKit, dark and light): `docs/test-reports/ATM-1091/report.md`. The app's own window on Linux couldn't be driven here (no display), so it's the page in the app's layout, as the e2e fixture plays it.

Tests: unit 2079, integration 809, checks 956, the functional e2e suite 755 (the new spec 5× in each engine), atm-api's page tests.
