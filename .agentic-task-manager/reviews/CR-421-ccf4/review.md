+++
id = "01a27a5b-d9ee-75a1-9db8-d6426b5bccf4"
number = 421
title = "CI timings after the sprint, and a 10-minute budget warning on every job"
status = "approved"
tasks = ["ATM-1008"]
author = "claude:04883633"
reviewers = []
created = 2026-12-15T15:39:29Z
updated = 2026-12-15T16:35:22Z
+++

CI measured against the 10-minute target after this sprint, and a warning on each job that goes over it.

## What to check

1. **`docs/ci-timings.md`**, its new section. Three runs on `fast-releases`, one warm and two cold. Warm, every job is under 10 minutes. Cold, `Rust build` is 11 to 23 minutes. Clippy on Windows goes over at times, because its cache is `main`'s only. Playwright went over once. The release can't be timed until the release PR merges (ATM-1006's dry run is dispatched on `main`).
2. **`.github/workflows/ci.yml`**, a CI workflow change for you to decide on.
   - Each job but the gate gets a first step that notes the time, and a last step (`if: always()`) that writes a `::warning` annotation when the job ran past 10 minutes, with by how much.
   - The two steps are written once, as YAML anchors (`&clock`, `&budget`), and named in every other job (`*clock`, `*budget`). GitHub Docs: "You can use YAML anchors and aliases to reduce repetition in your workflows" (reusing-workflow-configurations). A local YAML parse shows every job gets both steps.
   - No permission, token, action or secret changes. The steps run `bash` and `date` only, in the workspace's root, as the job starts before its checkout.
   - The first run after the push shows whether GitHub takes a whole step as an alias. Its docs show anchors on mappings and jobs, not on steps.
3. **`ci-workflow.test.ts`**: every job but the gate starts with the clock and ends with the budget step, each defined once.

## Still over (also in the task's note)

- Warm: Clippy (Windows) at times, 7m 43s to 11m 53s, and Playwright once, 13m 04s.
- Cold: Rust build at 11m (Linux), 13m (macOS) and 23m (Windows).
- The run's wall time warm is 12m 48s.
