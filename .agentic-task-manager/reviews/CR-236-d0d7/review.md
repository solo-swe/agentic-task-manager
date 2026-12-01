+++
id = "01a2336c-9d58-70e7-a968-71941c1dd0d7"
number = 236
title = "claim hold on Windows: five green runs in CI"
status = "approved"
tasks = ["ATM-823"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T21:04:45Z
updated = 2026-12-01T21:29:55Z
+++

The proof ATM-823 asked for: the `claim hold` test green on Windows in CI, five runs in a row.

The code is CR-206's, which you approved; nothing changed since. This review only records the proof, over the same commit, so you can approve the task's last step.

## The runs on `dev/0.46.0`
| Run | Kind | Rust (Windows) |
|---|---|---|
| 46733096359 | push | passed |
| 46733114235 | dispatch | passed |
| 46736352808 | push | passed |
| 46736357108 | dispatch | passed |
| 46740106265 | push | passed (the whole run green) |

The other failures in those runs had other causes:
- the screenshot baselines, not yet committed for the sprint;
- the update notice's screenshot, drifting with the time of day (fixed in the release);
- twice, GitHub assigned no macOS runner.

The release used to wait for a re-run of the Windows job; it didn't this time.
