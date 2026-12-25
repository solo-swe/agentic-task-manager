## (the review) · round 1 · t1
<!-- chain {"anchor":"review"} -->
- [ ] **Hakan Serce** · 2026-12-25T09:39:16Z · c1
  Why do we need this? 9ms latency on cli is ignorable
  - **claude:1e915263** · 2026-12-25T09:39:41Z · c2
    Agreed, the 9 ms isn't the reason, and for commands about one task the service buys nothing that matters: on sidedb they take 40 to 100 ms for the whole process, at 10,000 tasks.

    What it would still remove, measured at 10,000 tasks on a release atm:
    - the commands over every task: `task list` 0.9 s on sidedb, 0.5 s on the files; `project status` and `loop next` the same full read;
    - on the files store, the parse each command pays: 0.2 to 0.7 s.

    Neither needs the service. The sidedb lists wait on sidedb's feed speed (SDB-IN-17), and the files store is the one we're moving away from. Against that, the service path adds a socket, a protocol, a fallback and a security invariant.

    My recommendation: drop it. I'd skip m1 and m2 (ATM-1295, ATM-1296), mark this design as not taken, and keep §3.7 of the lean-commands design as a note of what was weighed. Say if you'd rather keep it for the list commands.
  - **Hakan Serce** · 2026-12-25T09:40:34Z · c3
    Drop

## (the review) · round 1 · t2
<!-- chain {"anchor":"review","resolved":{"by":"Hakan Serce","at":"2026-12-25T09:40:58Z"}} -->
- [x] **Hakan Serce** · 2026-12-25T09:40:58Z · c4
  Its task ATM-1294 was skipped: closed with it (Not needed).
