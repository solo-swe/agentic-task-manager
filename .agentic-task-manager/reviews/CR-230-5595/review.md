+++
id = "01a232ee-1608-70e3-8460-9c006ea45595"
number = 230
title = "The timeline strip on All projects' Overview"
status = "approved"
tasks = ["ATM-829"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T18:46:33Z
updated = 2026-12-01T19:31:37Z
+++

Your notes on the last round:

- **All's strip** fits its card again: the rows had the names' column added to their full width. The e2e spec now checks each part ends inside the card.
- **A document's line numbers** (tab-focused) are left of the page, outside it, as an editor's gutter. The body keeps room for them, and a code file's page no longer leaves its own margin for them. The app's test fixture doesn't render a document, so please look at a code file and a Markdown one.

One commit for both reviews (`app.css`).
