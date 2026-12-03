+++
id = "01a233af-9175-7568-9e8c-0811baa493bd"
number = 237
title = "The project tab's screenshot steady in CI"
status = "approved"
tasks = ["ATM-836"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T22:17:53Z
updated = 2026-12-01T22:20:31Z
+++

The *visual: project tab* screenshot, steady in CI.

## The failure
In CI it failed 5 times in 6 since 21:30, each time 46,203 pixels. It was the same Overview, drawn 2 px lower than its baseline. Locally it passed every time.

## The cause
The Overview is taller than the test's window (1280×900) since its two-week strip (ATM-819). So the screenshot helper scrolled it first, and waited for the sticky title bar's scrolled state. On CI's slower runners that state settled differently, 2 px off.

## The fix
- The test opens the page in a 1280×1100 window, which the whole Overview fits in, so nothing scrolls.
- Its baseline is regenerated in Docker: the same page, unscrolled.

No other test or baseline changed. The 84 screenshots pass locally. PR #71's CI will show whether it holds there.
