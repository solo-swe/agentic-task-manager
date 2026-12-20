+++
id = "01a28b83-84fb-7016-a097-bdb4b1e91269"
number = 464
title = "Review as a switch, and the review mode new projects start with"
status = "approved"
tasks = ["ATM-1119"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T23:36:22Z
updated = 2026-12-19T02:59:12Z
+++

Review is a switch now, and under it you choose the review mode new projects start with.

**Please check:**
- **Settings ▸ Features:** Code reviews has a switch and has left *Always on*. Under it are the four modes for new projects, each with a line on what it means. Off, they gray out and show None, and the choice is kept for when Review is on again.
- **Off hides the feature, never a task.** The In Review lane goes only while no task is in review. On the project board that counts every task, filtered out or not. On the Omniboard it counts every project, so the lanes line up. The review links go: cards, list rows, the Omniboard and a task's details. *In review* still shows.
- **Who keeps what:**
  - A new user starts with Review off.
  - Someone who kept their features before there was a switch has it on (`SWITCHED_LATER`).
  - A page now always sends every feature by name, so a page from before this can't turn reviews on by leaving it out.
- **New projects** (`set_up_project`, which the dashboard, the app and `atm db init` share) get `meta.review`:
  - Review on: the chosen mode.
  - Review off: `none`.
  - Until a mode is chosen: `async`, which is what new projects got before, so a user with Review on sees no change.
  - A meta file's own `review` wins, and an existing project is never changed.
- **One choice for you:** with Review off, new projects are now written `review: none`, so agents' tasks there are done without a code review. That is my reading of "Review off: none", but it is a behavior change for agents in those new projects. Say if you'd rather leave the mode out while Review is off, which means async.

Test report with screenshots: `docs/test-reports/ATM-1119/report.md`. The docs are `docs/settings-page-design.md` §8 and `atm docs commands` (`db init`).
