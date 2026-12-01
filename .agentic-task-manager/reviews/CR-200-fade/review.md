+++
id = "01a22e3c-c48c-75ab-bf35-32183f93fade"
number = 200
title = "A new tab from + opens at the end of the tab strip"
status = "approved"
tasks = ["ATM-785"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-30T20:54:24Z
updated = 2026-11-30T22:42:08Z
+++

A new tab from **+**, File ▸ New Tab, ⌘T or the tab's right-click *New Tab* now opens at the end of the strip, whichever tab is selected (IN-3): `AppTabs.append`, which the tab actions use when no address is given.

As in browsers, a tab opened from a link (⌘-click, a middle click, a link from outside) and *Duplicate* still open right beside the tab they came from.

Tests: unit tests of `append` and of the actions (+ with the first tab selected, then links beside their opener), and an e2e test in the app: three tabs, the first selected, + opens a fourth at the end. The checks, 2206 unit tests and the full e2e (664) pass.
