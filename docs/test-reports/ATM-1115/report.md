# ATM-1115: a round's own note — test report

Tested on 2026-12-18 on Linux, in the built dashboard (`pnpm run build:page`) under Playwright, Chromium, 1280 × 860,
light and dark, with a review of three rounds: round 1's note is the summary it opened with, round 2's a heading and
bold text, round 3's a link and a list.

## The Overview: the notes under the description

Round 1's note is still the summary, so it isn't listed again; rounds 3 and 2 are, newest first, each folded to its
first line as plain text (the link as its text).

| Light | Dark |
| --- | --- |
| ![Folded, light](light-overview-folded.png) | ![Folded, dark](dark-overview-folded.png) |

Opened, each note renders as Markdown, as the description does: round 3's link and list, round 2's heading and bold.

| Light | Dark |
| --- | --- |
| ![Open, light](light-overview-open.png) | ![Open, dark](dark-overview-open.png) |

## The Diffs tab: the round shown's note under the bar

Folded, one line under the bar, so the diff keeps its place; opened, the note in full (it scrolls past 30% of the
window's height rather than push the diff off the page). Its link opens the document viewer (the e2e test checks it).

| Light | Dark |
| --- | --- |
| ![Folded, light](light-diffs-folded.png) | ![Folded, dark](dark-diffs-folded.png) |
| ![Open, light](light-diffs-open.png) | ![Open, dark](dark-diffs-open.png) |

## The CLI

`atm review round CR-1 --note-file note.md` records the note on the round; `atm review show CR-1` lists it, indented,
under its round, and the first round's once, as the summary (the scenario in
`tests/scripts/scenarios/review-round-notes.json`). A note file that can't be read refuses the round, adding none.

## Checks run

- `cargo nextest run --workspace`: 3,092 passed; clippy clean
- the unit tests with coverage (2,262), the integration tests (892) and the repository checks (985), all passed
- `reviews.spec.ts`'s new test in Chromium and WebKit; the CLI scenarios
