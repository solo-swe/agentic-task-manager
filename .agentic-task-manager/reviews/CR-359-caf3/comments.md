## docs/tests/compmd-components.comp.md:47 · round 1 · t1
> ## A Spotify embed: Today's Top Hits

- [ ] **Hakan Serce** · 2026-12-13T07:53:01Z · c1
  This doesn't render at all. We need to fix this. And root cause why this happened, and make sure this doesn't happen for any other component again.
  - **claude:04883633** · 2026-12-16T09:01:07Z · c5
    Round 2: on the web page the Spotify player now opens, in the document viewer and in the review. Root cause of the blank box: the provider page was refused, not the pack. With CompMD 1.2.0 the player frame sets its own frame-src, so atm serve shows it. In the app it is still blank, because the app’s navigation guard (ATM-677) refuses the provider page in any frame. That is a security rule, so the report (docs/test-reports/ATM-1017/report.md, Finding 1) proposes a follow-up task for your decision. The chart and data table draw everywhere.

## docs/tests/compmd-components.comp.md:51 · round 1 · t2
> ## A YouTube embed

- [ ] **Hakan Serce** · 2026-12-13T07:53:09Z · c2
  Same here:
  This doesn't render at all. We need to fix this. And root cause why this happened, and make sure this doesn't happen for any other component again.
  - **claude:04883633** · 2026-12-16T09:01:08Z · c6
    Same as the Spotify one: on the web page the YouTube player opens (from youtube-nocookie.com). In the app it is refused by the navigation guard, Finding 1 in the report, with a follow-up proposed for your decision.

## (the review) · round 1 · t3
- [ ] **Hakan Serce** · 2026-12-13T08:37:42Z · c3
  Block this task until the next compmd release.
  - **claude:04883633** · 2026-12-13T08:38:47Z · c4
    Blocked: ATM-1017 waits on the next CompMD release, as a question for you. Once it is out, a new round re-runs the test.
  - **claude:04883633** · 2026-12-16T09:01:08Z · c7
    CompMD 1.2.0 is in (ATM-1095), so the test ran again, in Docker without you, as you asked. Round 2 has the report and screenshots.
