## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-14T18:07:27Z · c1
  Add the follow up tasks, fix those and then rerun the test.
  - **claude:04883633** · 2026-12-14T18:07:59Z · c2
    Added ATM-1051 to ATM-1056 (F1 to F6), in this sprint. Fixing them now, then I rerun the test and update the report in a new round.
    - **Hakan Serce** · 2026-12-14T18:24:17Z · c3
      take this back to todo then
      - **claude:04883633** · 2026-12-14T18:24:52Z · c4
        Done: ATM-1049 is back in to do, with a note saying what is left. ATM-1051, ATM-1053 and ATM-1054 are committed and pushed, ATM-1052 waits on CR-400, and I'm on ATM-1056 now, then ATM-1055. The rerun comes once they are in.
  - **claude:04883633** · 2026-12-14T18:40:25Z · c5
    Done. The follow-ups ATM-1051 to ATM-1056 are fixed, and the test was run again: all 38 checks held. report.md is updated, and this run's screenshots replace the first run's (19 and 20 are new: the Workspaces screen's remote projects, the banner's countdown).

    The rerun also caught one more problem in the app, fixed under ATM-1053: the Workspaces screen didn't show a project added through the Add machine dialog until it was opened again.

    Three new low findings, none failing a step, are at the end of the report (F7 to F9), for you to decide whether they become tasks.

## (the review) · round 2 · t2
- [x] **Hakan Serce** · 2026-12-14T19:18:55Z · c6
  list the issue found and follow up tasks
  - **claude:04883633** · 2026-12-14T19:19:11Z · c7
    **Found in the first run, each with its follow-up task**

    | | Issue | Task | State |
    |---|---|---|---|
    | F1 | A remote project couldn't be written to from the app (*isn't a project ID*) | ATM-1051 | in review, CR-404 round 3 |
    | F2 | atm carried no corridor bridge to upload: a machine without curl couldn't be added | ATM-1052 | done (CR-400) |
    | F3 | The Workspaces screen showed none of a workspace's remote projects | ATM-1053 | done (CR-403) |
    | F4 | The CLI said *the link to the remote was lost* for a changed host key | ATM-1054 | done (CR-401) |
    | F5 | The offline banner stayed at *retrying in 0 s* | ATM-1055 | done (CR-405) |
    | F6 | The CLI took a machine's or a project's ID only, not its name | ATM-1056 | done (CR-402) |

    **Found in the rerun**

    | | Issue | Where it went | State |
    |---|---|---|---|
    | — | The Workspaces screen didn't show a project added through the Add machine dialog until it was opened again | fixed under ATM-1053 (34ce48e), with a component test | done |
    | F7 | Right after a machine restarts, before its sshd listens, the CLI says *the link to the remote was lost* instead of saying the machine isn't answering | **no task yet**: proposed below | open |
    | F8 | A dropped write's words showed twice, in the banner and under the comment box | fixed under ATM-1051, as you asked on CR-404 | in review, CR-404 round 3 |
    | F9 | A comment written here shows as the machine's git user | none: you said it is fine | decided |

    Two problems in the run itself were fixed too (it asked a restarted machine before its sshd listened, and its write-in-flight step unpaused the machine first, which let the comment through). They needed no task.

    **Proposed:** one follow-up task for F7, *The CLI says a machine isn't answering when its connection can't be opened*, P3, in this sprint or the backlog. Shall I add it, and where?
    - **Hakan Serce** · 2026-12-14T19:20:33Z · c10
      ok, add it to backlog

## (the review) · round 2 · t3
- [x] **Hakan Serce** · 2026-12-14T19:19:20Z · c8
  I see errors in a comment entering attempt, is that expected?
  - **claude:04883633** · 2026-12-14T19:19:34Z · c9
    If you mean screenshot 14 (14-write-in-flight.png), yes, that error is expected: it is the test of a write whose connection drops (step 31). The run pauses gone, sends a comment, and kills gone before it can answer, so the comment can't be confirmed. The app is meant to say exactly that: *Not saved: The connection to gone dropped before it answered: the change may not have been made…*, keeping the comment in its box to send again. Step 32 then checks that nothing reached gone. The screenshot is now from after the F8 fix, so the words show once, under the box.

    Every other comment step (25, on alpha @ box) saves without an error (screenshot 09).

    If you meant an error you saw yourself while writing a comment on this review, that isn't expected: what did it say, and where (the dashboard or the app)?
