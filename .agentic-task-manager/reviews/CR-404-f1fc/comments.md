## docs/test-reports/ATM-1051/report.md:17 · round 2 · t1
> - the comment written from the client shows as *Dev on box*, the machine's own git user.

- [x] **Hakan Serce** · 2026-12-14T19:12:41Z · c1
  this one is fine
  - **claude:04883633** · 2026-12-14T19:12:54Z · c3
    Noted: a comment written here showing as the machine's git user is as intended. I've recorded that in ATM-1049's report (F9, decided: no task). F8, the dropped write's words shown twice, is still open for you.

## docs/test-reports/ATM-1051/report.md:16 · round 2 · t2
> - the dropped write's words show twice, in the page's banner and under the comment box;

- [ ] **Hakan Serce** · 2026-12-14T19:12:53Z · c2
  what does this mean?
  - **claude:04883633** · 2026-12-14T19:13:01Z · c4
    When a comment's connection drops before the machine answers, the page says the same thing in two places at once (screenshot 14-write-in-flight.png):

    1. a red banner at the top of the review page: *The connection to gone dropped before it answered: the change may not have been made. The page reloads; check it before trying again.*
    2. the same words under the comment box, starting with *Not saved:*

    Nothing is wrong, but it reads as two errors. I'd keep only the one under the comment box, next to what you typed, which stays there so you can send it again. Want a small task for that, or is it fine as it is?
    - **Hakan Serce** · 2026-12-14T19:14:48Z · c5
      sounds good let's fix
      - **claude:04883633** · 2026-12-14T19:17:47Z · c6
        Fixed in round 3. A refused comment, reply, edit, poke or draft is now said only under its box, which keeps what was typed. A decision's or a close's refusal still shows above the page, since nothing else says it there. The e2e spec checks the once-only message, and screenshot 14 in the report is from a fresh run in the real app after the fix (all 38 steps held).
