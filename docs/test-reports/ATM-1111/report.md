# ATM-1111: review rules that just work, on the page

This checkout's atm (`target/debug/atm`, the dashboard built into it) served a project in git through `atm _serve`, on a
private state folder. The page was in Chromium (Linux), and its reader was the project's git user (`atm test`), the
reviewer of both reviews. Each review was opened by an agent, and the person's steps between the page's were made with
atm's own commands:

- **CR-1**: T-1's change, one line, with a comment of the reviewer's left open on it.
- **CR-2**: T-2's change.

| | What was done | Result |
|---|---|---|
| 1 | CR-1, waiting, with one comment open | Approve is offered as the decision at hand, with its ▾ for the others. The open comment doesn't hold it back: it stays open as a note. Before, Approve was disabled and named the comment. |
| 2 | `atm review submit CR-1 --approve` with the comment still open | Atm approved it: no comment had to be resolved first. The page offers no decision. It offers Poke and, in the decision's place, Reopen. Comments still count 1 open. |
| 3 | Reopen pressed | Its form asks why, and Reopen stays disabled until a reason is typed. |
| 4 | The reason sent | CR-1 is waiting again and *Needs you*, with Approve back. T-1 went from approved back to in review, waiting (`atm task details`). The reason is on the record as a resolved comment, "**Reopened**: One more case: an empty line.". The open comment is still there, and still editable. |
| 5 | CR-2, waiting: the ▾ beside Approve | Skip task sits beside Request changes and Approve. Like Close, it takes its reason from the summary and stays disabled without one. |
| 6 | Skip task pressed, T-2 in review | One step, with no rejection first: T-2 is skipped (`atm task details`). CR-2 is closed with it, and says why: "Its task T-2 was skipped: closed with it (Not needed after the redesign)." It can be reopened and poked like any ended review. A person's `atm task state T-2 skipped --reason '…'` does the same (the CLI suite's `skip.json`). |

![1: Approve with a comment open](01-approve-with-a-comment-open.png)
![2: Approved: Poke and Reopen](02-approved-reopen-and-poke.png)
![3: Reopen asks why](03-reopen-asks-why.png)
![4: Reopened](04-reopened.png)
![5: Skip task, the summary its reason](05-skip-task.png)
![6: A skipped task closes its review](06-skipped-task-closes-its-review.png)

## Tests

- atm-review, the rules and their table:
  - comments, pokes, replies, edits and resolving work in any status;
  - a reopening needs a reason, only on an ended review, and it waits again;
  - a round on an ended review waits again.
- atm-lib:
  - lifecycle: an agent is refused a reopening and pointed to a round;
  - `back_in_review`, by where the task is: done or skipped, rejected, in review, waiting;
  - a round on a closed review whose task was skipped is refused;
  - following a person's decision: done approves, skip and reject close, an agent's move leaves the review as it is;
  - *Skip task*: a person's skip of the review's tasks closes it; refused for an agent, on an ended review, with no
    task in review or no reason; the page's `can` answers it;
  - state: a person blocks or skips a task in review, an agent can't;
  - `reopen_review` for the page.
- REST route `POST …/reviews/<CR>/reopenings`:
  - it answers 201 with the header;
  - refusals: a waiting review, an empty reason, no such review, a malformed body, the wrong method.
- REST route `PATCH …/reviews/<CR>` with `skip_tasks`: refused with no task in review (403), and with both
  `reject_tasks` and `skip_tasks` (400).
- App command `reopen_review`: an integration call, and its unit tests with refusals.
- CLI:
  - `atm review reopen` and its dry run;
  - the suite: an ended review takes comments and replies but no decision; a person reopens it; an approved review is
    poked; a person's skip from review succeeds in one step and an agent's is refused (`skip.json`).
- Dashboard:
  - ReviewPage's component tests: the Reopen form, with no Reopen where atm doesn't allow it; Skip task (Skip tasks
    for several), its reason the summary, none where atm or the host offers none;
  - the client's HTTP and app calls;
  - e2e: Approve offered with comments open, the ▾ opening the other decisions, Skip task's closing sent, and an
    approved review offering Reopen, Poke and Edit, its reopening sent.
