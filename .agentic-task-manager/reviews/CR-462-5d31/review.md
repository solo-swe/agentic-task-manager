+++
id = "01a28b65-dd9e-7787-b17d-4fcb93445d31"
number = 462
title = "A round’s own note, shown under the review’s description"
status = "approved"
tasks = ["ATM-1115"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T23:03:58Z
updated = 2026-12-19T03:30:18Z
+++

A round's own note (ATM-1115): an author says what a round changed in its note, instead of rewriting the review's one summary.

## What changed

- **The model:** `Round` and `NewRound` gain `note` (Markdown, optional; stored in `rounds/N.json`, left out when none, so older rounds read as before). Both stores keep it; the store contract checks it on the first round and a later one.
- **The CLI:** `atm review round CR-7 --note-file F` sets the round's note (read before anything is written: a file that can't be read refuses the round; one that says nothing is none). `atm review create` gives the first round its summary as its note. `atm review show` lists each round's note, indented, under its round; the first round's is skipped while it still equals the summary, so it isn't printed twice.
- **atm-lib:** a round rebuilt as its increment (ATM-725/786) keeps its author's note.
- **The review page:** the Overview's Description card lists the rounds' notes under the description, newest first, each folded to its first line (as plain text) and rendered with CompMD when opened; round 1's is left out while it is the summary. The Diffs tab shows the round shown's note under the bar, folded (none for *Now* on a live review). One component, `RoundNoteCard`, for both.
- **Skills and docs:** `atm-do-task` and `atm-loop-tasks` say to round with `--note-file`, and to leave the summary unless what the review is about changed; `docs/agent/reviews.md` explains notes vs the summary.

## To check

- Whether skipping round 1's note while it equals the summary reads right on the page and in `show` (the alternative: always list it).
- The Diffs strip's place: under the bar, folded; opened, it scrolls past 30vh.
- **Skills changed:** the agent sandbox runs before the release PR (with ATM-1111/1112/1107's).

## Tests

Store contract (both stores), atm-lib's increment test, CLI unit tests (notes kept, dry run, refusal), a CLI scenario, `page.ts` unit tests (notes, first line), component tests (Overview list, Diffs strip), an e2e test in Chromium and WebKit. Test report with screenshots: `docs/test-reports/ATM-1115/report.md`.
