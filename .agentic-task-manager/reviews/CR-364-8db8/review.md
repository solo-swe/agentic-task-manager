+++
id = "01a26ea7-856f-75f1-8cf7-532cdf5a8db8"
number = 364
title = "No AI attribution in commit messages: hook and CI check"
status = "approved"
tasks = ["ATM-1018"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T09:06:42Z
updated = 2026-12-13T09:10:46Z
+++

One check, `.githooks/attribution.mjs`, refuses AI attribution in a commit message:
- a `Co-Authored-By` trailer naming an assistant or its address;
- a `…-Session:` trailer (an AI's, or any with a link);
- a link to an AI chat or session;
- a "Generated with <assistant>" line.

A plain mention in the body, git comments and anything below the scissors line are let through.

**Where it runs**
- `.githooks/commit-msg`: git's hook (Node), saying which line and why.
- `.githooks/check-commits.mjs`: CI's backstop. It runs in the `check` job on `origin/main..HEAD`, with `fetch-depth: 0` so the history is there. It catches `--no-verify` and clones without the hook. `ci-workflow.test.ts` checks the step.
- I36 in `docs/security-architecture.md`, and one line in AGENTS.md.

**Checked on real history:** on all 2245 commits of `main`, it reports 517: the 22 Co-Authored-By trailers and the rest `Claude-Session:` trailers. No other line is reported, so no false positives. On this branch: 45 commits, none reported.

**Tests:** `tests/scripts/attribution.test.mjs`, 24 tests. They cover the check's cases, the hook run directly and by a real `git commit`, and the CI script on a real range, including its usage errors.

**Not done; your decision**
- **Turning the hook on in your clone.** That needs `git config core.hooksPath .githooks`, and hook settings are yours, so I didn't run it. AGENTS.md says how.
- **`atm db init` installing the hook (the task asked for this).** I left it out on purpose. `db init` runs in every atm user's project, not just this repo. Doing it would put this repo's commit policy, and possibly a `core.hooksPath` change, into every user's repository, overriding hooks of their own. If you want it, I see two options:
  1. Make it opt-in through a project setting.
  2. Keep it repo-local, with the CI check as the enforcement (what's here now).

  Tell me which, and I'll add a task or extend this one.
