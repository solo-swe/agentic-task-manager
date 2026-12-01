+++
id = "01a232bb-230f-763c-b8c1-4443fa7cb6d4"
number = 228
title = "Each tab's bar in the app's title bar"
status = "approved"
tasks = ["ATM-830"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T17:50:54Z
updated = 2026-12-01T19:31:32Z
+++

Round 5: what you found in the app.

- **Analysis' Agents froze the page** (`each_key_duplicate`). A lane keyed its bars by task. Since ATM-721 a task has a bar for each stretch of its work, and a task worked over several rounds by one agent made the same key twice. Svelte then stopped every update, so the content stayed what it was, even on another tab. Each bar now carries its stretch, and its key is task plus stretch (project/task plus stretch on All's). A unit test covers two rounds in one lane.
- **A document's line numbers blinking:** the app watches the project folder and reloads on each change. The document came back whole each time (the app's command has no "unchanged" answer, as the server's 304 is), so the page was drawn again and its numbers rebuilt. The viewer now keeps the document shown when the reload answers the same one. jsdom draws no layout, so the blink itself is the app's to check.
- **Line numbers on top of each other** (a frontmatter, many blank lines): a number that would overlap the last one shown isn't drawn. Line 1, then the next with room. A line that draws text takes the place of a blank one it would cover. Picking lines in a review still uses every line. Unit tests for the rule; the e2e spec now checks the numbers are in order, none over another, and the text lines keep theirs.

Checks: check, unit tests (2,450), the full e2e (705).
