+++
id = "01a28846-7040-74a0-b7ac-d3e8d8746354"
number = 444
title = "Review rules that just work: comments on ended reviews, approve with open comments, reopen, skip task"
status = "approved"
tasks = ["ATM-1111"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T08:30:47Z
updated = 2026-12-19T04:19:22Z
+++

ATM-1111, the build half of ATM-1020 (the analysis's §3.2 and §3.5, approved in CR-440). It comes in two commits: the rules, CLI and agent docs (3976474), then the page, the API, the app and the tests (22d1a35). The UI test report, with screenshots against a real atm, is [docs/test-reports/ATM-1111/report.md](docs/test-reports/ATM-1111/report.md).

## What changed
- **A comment lands on what the page shows.** A file of any round up to the anchor's round is accepted, not only one that round changed.
- **An ended review takes comments.** Comments, replies, edits, resolving, pokes and drafts all work on an approved or closed review. Decisions don't.
- **Approve with open comments.** Open comments stay open, as notes, and the page offers Approve as the decision at hand.
- **Reopen.**
  - A person runs `atm review reopen CR --reason '…'`, or presses Reopen on the page (`POST …/reviews/<CR>/reopenings`). The review waits again, its tasks go back in review, and the reason goes on its record.
  - An agent is refused, and pointed to `atm review round`. The author's round on an ended review reopens it, except a closed review whose task was skipped: only a person reopens that one.
- **Skip from review in one step.**
  - A person's `atm task state X skipped --reason` works from review.
  - On the page, **Skip task** sits beside Request changes and Approve, with the summary as its reason. It sends `PATCH …/reviews/<CR>` with `skip_tasks`, next to the existing `reject_tasks`.
  - Either way the task is skipped and its review closes with a note. An agent's skip from review still needs a rejection first.
- **A review follows its task's decision.** A person's done approves the reviews still waiting on the task, and a skip or rejection closes them, each with a resolved note. An agent's move ends no review.
- **Block from review.** One step for a person, leaving the review as it is. An agent is refused.
- **The agent docs and atm-close-sprint's skill** point a person to Skip task on the page, never to a command.

## Your call
1. **A new app permission:** `allow-reopen-review` in `app/src-tauri/capabilities/main.json`, for the new `reopen_review` command. It is listed in I27, and its route in I11.
2. **A new route** (`POST …/reopenings`), **and a new field on an existing one** (`skip_tasks`). Both are added to I11 and `docs/multi-project-api.md`.
3. **The skill changed** (`skills/atm-close-sprint/SKILL.md`), and so did `docs/agent/reviews.md` and `docs/agent/states.md`: the agent sandbox should run before the release PR merges.
4. **Not built: "Request changes puts the task in progress".** Today a sent-back task stays in review, changes requested, until its agent takes it back with `atm loop next`, under its own claim. Moving it to in progress in the decision's write would leave it there with no claim, nobody's: it wouldn't come back to its agent first, and its lease couldn't lapse it back to to do. Do you want it anyway, with the task in progress claimed by its last agent, or should it stay as it is?
5. **Already like this before ATM-1111:** atm-review answers every "the review can't do that now" refusal with `Error::failed`. The API maps that to **500**, not 403 or 409: reopening a waiting review answers 500. Changing it changes the CLI's exit codes for those refusals too. Shall I make it a refusal (exit 1, HTTP 403)?

## Tests
- atm-review's rules and table.
- atm-lib: lifecycle, the follow-ups, skip_tasks, state, the page's `can`, and the request layer.
- The API route's tables, and the app command.
- The CLI's reopen and its dry run.
- The CLI suite: lifecycle, and `skip.json` for a person's and an agent's skip.
- Dashboard: component, client and e2e tests.
- Runs: the Rust workspace (3068 tests), clippy, the CLI suite, the dashboard's Vitest projects (3911 tests), svelte-check, and the review specs in Chromium and WebKit. The visual specs fail on this host, as always without Docker; the review submit popup's baseline will change in the release task.
