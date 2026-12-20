+++
id = "01a29279-fb17-7751-b018-7a497ddf311c"
number = 499
title = "A live view opens at once, saved as a review by its first comment"
status = "approved"
tasks = ["ATM-628"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T08:03:17Z
updated = 2026-12-20T08:06:58Z
+++

New live review now opens the working copy at once (`reviews/live`), with nothing stored. The first comment saves it as a live review (CR-N), and the page moves to that review's address.

## What to check
- **atm-lib**:
  - `review_pages::unsaved_live_page` and `unsaved_live_stamp` build a live review's page with no number. Its `can` allows only `comment`, `close` and `baseline`.
  - `review_requests::save_live_review` checks the comment on the unsaved view before writing, so a refused comment saves nothing. It then creates the live review titled *Live review* and adds the comment.
- **REST**:
  - `GET …/reviews/live?base=` serves the view, tagged like a live page (304 while the working copy is unchanged).
  - `POST …/reviews/live/comments` saves the view. `live` is never a review's reference.
- **App**: no new commands, so the window's capability is unchanged.
  - `project_review` takes `base`, and answers `live` with the unsaved view.
  - `add_review_comment` on `live` saves it.
- **Dashboard**:
  - The list's button navigates straight to the view; the form is gone.
  - The header reads *Live review (not saved)*, with a plain Close and no decisions.
  - The baseline picker changes `?base=`.
  - Drafts are off until the view is saved.
- **Docs**: `multi-project-api.md` (the route and the table) and `security-architecture.md` I11 (the new POST).

## Tests
- atm-lib: unit tests for the page, the stamp, the save and a refused save.
- The REST routes and the app commands: tests for the same cases.
- Dashboard: the address, URL and IPC mapping, the list component, and two e2e tests (open, comment, saved; close).
