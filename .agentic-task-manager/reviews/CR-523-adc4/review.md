+++
id = "01a29674-cb7f-7700-a68f-e5fcd8ccadc4"
number = 523
title = "The signal ref as the JSON store’s own, in ADR-012 and ADR-013"
status = "approved"
tasks = ["ATM-1072"]
author = "claude:04883633"
reviewers = []
baseline = "38d558a4ef72ebb93460c730997807b5f149f554"
created = 2026-12-21T02:36:06Z
updated = 2026-12-22T06:27:31Z
+++

Your point in CR-422 (c31), written into the ADRs. ADR-017, already accepted, holds the decision (its header and §4). This change brings the older ADRs in line with it, so no new ADR is needed.

## What to check
- **ADR-012 §5.2:** a note at its top. The signal is `json-git`'s own: no coordination backend and no API.
  - Its sync writes the signal on a start, a finish or a hand-back, and reads others' when it pulls.
  - Nothing above the store knows how the store learned who is on a task.
  - What sidedb projects lose: nothing.
  - The build task for the signal sits in atm-db's `jsongit`.
  - **§5.3:** `jsongit`'s `push` writes the signal, and its `pull` reads others' signals into the tasks' workers.
  - **Status line:** points to the note.
- **The one fact the rules read**, defined once: the task's **worker** and **heartbeat** (ADR-017 §4).
  - `json-git` fills them from the task's fields and, for another person's work, from the signal: an open task in their signal is the task with them as worker and the signal's time as heartbeat.
  - sidedb fills them from the synced task.
  - Check this mapping is what you meant by "the store's view of a task carries that fact".
- **ADR-013 §4:** a note above the backends' table. Its shared backends and C5 are replaced by ADR-017 §4. The signal is no backend (it was never exact, and it belongs to one store). The local tier (C1 to C4) stands. Its Amends line says the signal's part is undone.
- **git-ref-store-design.md, question 6:** settled by these notes.
