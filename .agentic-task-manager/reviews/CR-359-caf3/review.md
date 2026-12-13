+++
id = "01a26e5c-cbd1-7702-b751-02ac5ee2caf3"
number = 359
title = "Test: chart, data table, Spotify and YouTube in a CompMD document"
status = "changes_requested"
tasks = ["ATM-1017"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T07:45:04Z
updated = 2026-12-13T08:38:47Z
+++

A test document with four CompMD packs atm doesn't bundle, so they load from the registry (ATM-897).

**What to check**
- **Chart** (`@comp-markdown/chart`): a stacked bar chart of the 0.49.0 release's CI runs by day, colored by result.
- **Data table** (`@comp-markdown/data-table`): the same seven rows, sortable by a header click and searchable.
- **Spotify** (`@comp-markdown/embed-spotify`): Today's Top Hits. Strict by default, so the box should show the player's address and an Open button first.
- **YouTube** (`@comp-markdown/embed-youtube`): YouTube's player demo video, from youtube-nocookie.com, also asking first.

Not checked locally: there is no CompMD processor on the command line here, so the syntax follows the packs' READMEs and has not been rendered.
