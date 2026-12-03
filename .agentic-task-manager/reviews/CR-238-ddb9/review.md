+++
id = "01a233c8-00dc-7405-b0ed-c5256961ddb9"
number = 238
title = "The project tab's screenshot: green in CI"
status = "approved"
tasks = ["ATM-836"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T22:44:35Z
updated = 2026-12-01T23:25:26Z
+++

The proof ATM-836's *Done when* asked for: the project tab's screenshot passes in CI, and PR #71's checks are green.

The code is CR-237's, which you approved; nothing changed since. I took the task back to in progress to hold its claim while CI ran, which clears an approval in atm. This review records the result over the same commit, so the task can close.

## CI on PR #71, at `f1aa0977` and after
- Run 46758242857 (push): every job green, Playwright included.
- Run 46758258342 (pull request): every job green. Its macOS job got no runner at first (GitHub's capacity) and passed when rerun.
- The *visual: project tab* screenshot passed in both, where it had failed 5 times in 6 before the fix.
