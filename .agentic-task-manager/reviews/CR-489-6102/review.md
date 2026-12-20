+++
id = "01a29151-92d6-72fc-a89e-2a65a2a56102"
number = 489
title = "Live reviews: the working copy against a baseline, with no rounds"
status = "approved"
tasks = ["ATM-1123"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T02:39:32Z
updated = 2026-12-20T02:46:59Z
+++

A live review is now what ADR-018 §4.7 models: its baseline commit and its chains, with no rounds and no task. Checkpoints and working-copy rounds are gone.

## What to check

- **Storage.** A live review is opened with `create_live_review`, with no round. Its comments have `round: None`. They are anchored by blame origin (a committed line) or Live (path, line, text), so `reanchor_live` moves them at `atm vcs commit`. Live reviews made before this, with rounds, still read as before (`is_live_review` is `rounds.is_empty()`).
- **Rules.** A live review takes no round and is never approved or sent back. It is commented on and closed. Its baseline is changed only by its author or a reviewer, and only while it is live (`ReviewEvent::SetBaseline`, answered in `can.baseline`).
- **CLI.**
  - `atm review live --baseline REV` (alias `--base`) opens one. It takes no `--task`.
  - `atm review live CR-7 --baseline REV` changes an open live review's baseline.
  - `atm review show CR-7 --round 1` prints the working copy against its baseline.
- **API and app.** There is a new `PUT …/reviews/<CR>/baseline` and a matching `set_review_baseline` command. The command is in the main window's capability. `docs/multi-project-api.md` and `docs/security-architecture.md` (I11) list the route.
- **Page.** The round menu is replaced by the baseline picker (a commit or a branch). The decisions are Comment and Close. The New live review form has no Task field. Screenshots: `docs/test-reports/ATM-1123/`.

## Known

- A rules "not now" refusal (for example a baseline on a closed review) maps to HTTP 500, as every other such refusal does today.
- The CHANGELOG and What's new entries come with the sprint's release.
- The agent sandbox should run before the release PR, because `docs/agent/reviews.md` changed.
