+++
id = "01a23fe3-d5d0-730c-b652-af5601fd22a6"
number = 271
title = "The update notice: one line at the bottom, an Update pill and What’s new"
status = "approved"
tasks = ["ATM-891"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-04T07:10:25Z
updated = 2026-12-04T07:52:24Z
+++

The *new version ready* popup is now one line at the window's bottom, centered over the footer and status bar, in the theme's colors (accent-tinted surface, accent pill).

## The line
- **The message names the version:** *atm 0.48.0 is ready*, with the version you have on hover.
  - The dashboard's version comes from the server's whoami, which already returned `version` beside `build`; `serverBuild` now reads both.
  - A server that doesn't say it keeps the old text.
- **Update**, a pill in the accent: it reloads (a new dashboard), or installs and restarts (the app's update). It reads *Restart now* once installed, and *Try again* after an error.
- **What's new**
  - The app's update: its notes, in a panel above the line.
  - The dashboard's, and an app update without notes: that version's release page (`<repository>/releases/tag/v<version>`). The old page can't hold the new version's notes; the app opens the link in the browser, as every external link.
- **×** to dismiss, as before (*Not now*).
- **While installing:** the step (downloading, installing, restarting) and a thin bar replace Update and What's new on the same line. An error shows on the line.
- **At phone width:** it wraps to two lines.

## Effects on the other layout
Both layouts change the same: the bar is the window's, centered over the whole window; checked one line and inside the window in tab-focused.

## To decide
- At phone width the two lines float over the footer's text, as the old toast did. Say if it should sit higher.
- *Update* is the pill's word in both cases (Hakan's), with *Reload with the new dashboard* or *Install atm X and restart* on hover. The task listed *Reload* / *Install and restart* as its labels.

## Tests
- Component tests for each state: nothing, the dashboard ready (with and without its version), the app available with notes, downloading, installed, an error, × for both.
- `serverBuild` reads the version.
- e2e:
  - one line, centered at the bottom, the pill in the accent, What's new's link, × (browser, `@webkit`);
  - the app's: wording, notes, Try again, the download on the line;
  - tab-focused, one line inside the window above the status bar (`@webkit`).

Checks, unit tests (2,773) and the functional suite (757) pass. The screenshot baselines change in the release task.
