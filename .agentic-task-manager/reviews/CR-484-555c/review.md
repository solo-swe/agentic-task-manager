+++
id = "01a29076-5eea-7391-960a-6105c849555c"
number = 484
title = "The review page tasks point at the merged design"
status = "approved"
tasks = ["ATM-1146"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T22:40:06Z
updated = 2026-12-19T22:41:21Z
+++

The last part of ATM-1146, which you asked to see in a new review: the task edits CR-474 listed, now made. CR-474 approved the merged design itself.

**What changed (52ac035, in `tasks.json`):**
- ATM-1129 (§3), ATM-1130 (§5), ATM-1132 (§10) and ATM-1133 (§6) link `docs/review-page-design.md` where they linked the old UI document.
- ATM-1136 to ATM-1142 use the merged document's section numbers:
  - 1136: §3, §4 and §14, its round menu "a round, a span of rounds or the whole review"
  - 1137: §5
  - 1138: §3
  - 1139: §3, §5 and §11
  - 1140: §7
  - 1141: §8
  - 1142: §11

**To check:** read those tasks' descriptions (`atm task details ATM-1129 ATM-1130 ATM-1132 ATM-1133 ATM-1136 ATM-1137 ATM-1138 ATM-1139 ATM-1140 ATM-1141 ATM-1142`) against the merged document's sections.

**Done when:** no document or code links `docs/reviews-redesign-ui.md` (a search of docs, crates, dashboard and skills finds none), and the old document is gone.
