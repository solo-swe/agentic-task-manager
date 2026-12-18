# ATM-1119: Review as a switch, and the review mode for new projects — test report

Tested on 2026-12-18 on Linux, in the built dashboard (`pnpm run build:page`) under Playwright, Chromium, 1280 × 760,
light and dark, on the standard fixture with T-004 in review (its code review CR-2).

## Review on

The In Review lane, and T-004's card with its review link.

| Light | Dark |
| --- | --- |
| ![Review on, light](light-1-review-on-board.png) | ![Review on, dark](dark-1-review-on-board.png) |

## Settings ▸ Features

Code reviews is a switch now, out of *Always on*. Under it is the review mode for new projects: None, Async, Blocker
or Batch, each with a line on what it means. Blocker is chosen here.

| Light | Dark |
| --- | --- |
| ![Review on, Blocker chosen, light](light-2-features-review-on.png) | ![Review on, Blocker chosen, dark](dark-2-features-review-on.png) |

Turned off, the modes gray out and show None. Blocker is kept, and comes back when Review is turned on again (the e2e
test checks that).

| Light | Dark |
| --- | --- |
| ![Review off, light](light-3-features-review-off.png) | ![Review off, dark](dark-3-features-review-off.png) |

## Review off

With T-004 still in review, the lane stays so the task isn't hidden. The card says *Waiting for review* but has no
review link.

| Light | Dark |
| --- | --- |
| ![Off, a task in review, light](light-4-review-off-task-in-review.png) | ![Off, a task in review, dark](dark-4-review-off-task-in-review.png) |

With nothing in review there is no In Review lane.

| Light | Dark |
| --- | --- |
| ![Off, no lane, light](light-5-review-off-no-lane.png) | ![Off, no lane, dark](dark-5-review-off-no-lane.png) |

## In the tests

- e2e (`customization.spec.ts`): Review off hides the empty lane and a card's link, and the lane stays for a task in
  review. On again, the link is back with the chosen mode kept.
- unit: the board's columns with Review off, on the project board and on the Omniboard, where the lanes line up across
  projects. The customization: Review off for a new user, on for one who kept features before the switch existed. The
  mode is read leniently, and is async until chosen.
- component: the switch and the modes in Features; a task's details with no review link when Review is off.
- Rust: a new project from `set_up_project` (the dashboard, the app and `atm db init`) gets the chosen mode as
  `meta.review`. It gets none while Review is off, async until a mode is chosen, and the meta file's own mode wins. An
  existing project is never changed.
- CLI suite (`init-review-mode.json`): `db init` writes the chosen mode, and `--dry-run` says it would, writing
  nothing. An existing project's meta is left alone.

## Checks run

- cargo nextest (the workspace, 3,096 passed), clippy, fmt: clean
- the CLI suite: passed, after `output.test.mjs`'s list of the keys `db init` sets gained `review`
- svelte-check, ESLint, Prettier: clean
- the unit tests with coverage (2,288), the integration tests and the repository checks (1,880): all passed
- the whole e2e suite: the 69 screenshot tests fail outside Docker, as expected. The one other failure
  (`customization.spec.ts`, Show everything) came from this change: the customization now carries
  `new_project_review`. Its expectation was updated and it passes.
