+++
id = "01a27846-ac37-756a-a5ed-e88fa6f31546"
number = 418
title = "No second CI run on the release PR, one gate check"
status = "approved"
tasks = ["ATM-1005"]
author = "claude:04883633"
reviewers = []
created = 2026-12-15T05:57:07Z
updated = 2026-12-15T06:46:33Z
+++

ADR-016 §2, with your decisions in this task (fork PRs: their own workflow, merged through a branch here).

## What changed
- **`ci.yml`** no longer runs on `pull_request`. A PR from this repository's branches gets its required check from its branch's push run of the same commit, so the release PR doesn't run CI a second time. It gains `workflow_call` so it can be reused.
- **The gate, `CI passed`**: the last job. It `needs` every other job, runs `if: always()`, and fails if any job it needs failed, was canceled or was **skipped** (GitHub reports a skipped job as Success to a required check).
- **`ci-fork.yml`** (new): on `pull_request`, only for a fork's PR (`head.repo.full_name != github.repository`), calls `ci.yml`. Its checks are named `Fork CI / …`, so they never satisfy `CI passed`. Read-only, no secrets. A fork's PR merges once its commits are pushed to a branch here.
- **`.github/rulesets/main.json`** requires only `CI passed` (it named 16 jobs before).
- **`ci-workflow.test.ts`**: the ruleset requires only the gate; the gate needs every other job (a new job left out fails); its two conditions; no PR trigger in `ci.yml`; `ci-fork.yml`'s trigger, permission, condition and reuse. The per-job ruleset tests are gone (the jobs' platform names are still checked).
- Docs: AGENTS.md (when CI runs, the ruleset), I21 and a new entry in `docs/security-architecture.md`, ADR-016 §2, `docs/ci-review.md`.

## Tried on a probe repository (solo-swe/ci-gate-probe, public, to be deleted)
Same gate, same fork workflow, a ruleset requiring `CI passed`:
- a failed job → gate failed; a skipped job → gate failed; a canceled run → gate failed (it still ran);
- a PR from a branch whose push run failed: **BLOCKED**; from a branch whose push run passed: **CLEAN**, with no PR run of CI (Fork CI's job skipped under its own name);
- not tried: a real fork's PR (it would need a fork under another account).

## To check
- The gate's `needs` list against the jobs, and that `CI passed` has no checkout (it runs from the workspace root).
- `'cancelled'` is GitHub's spelling, kept with the American-English check's `keep` marker.

## Yours to do on GitHub (not done)
- **Apply the ruleset** (`.github/rulesets/main.json`) before the release PR merges. The live one still requires `CLI suite (Windows)`, which no job reports since ATM-1004, so the release PR is blocked until then.
- Delete the probe repository when you're done looking at it (or tell me to; the token may lack `delete_repo`).
