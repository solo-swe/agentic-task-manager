# Claims: which agent works on which task, and how long

- **A claim** says which agent works on a task: `atm loop next --claim` and `atm task state <id> in_progress` take one,
  every other change of status drops it. Claims are shared by every git worktree of a clone.
- **A claim informs, it never refuses** (ATM-1161): `atm loop next` skips a task another agent claims, but a status
  change you make on one goes through and takes it over, with a "Taken over from …" note on the task. Do it only on
  purpose: a person asked you, or the task is yours to finish. The agent it was taken from is told at its next
  command on it (exit code 4) and takes nothing back. Only a claim's own agent renews it (`atm claim heartbeat`).
- **The lease:** a claim lasts two hours by default (`meta.lease_minutes` sets a project's own). Every atm command you
  run renews your claims (once their last renewal is ten minutes old), so you don't need to; `atm claim heartbeat <id>`
  renews one by hand.
- **Long commands** (a full test suite, a build, waiting on CI) run no atm command for a while: start them after
  `atm claim hold <id>`, in the same shell (`atm claim hold <id> && <command>`). It runs nothing: a watcher renews the
  claim while that shell lives (four hours at most).
- **Taking a task takes its open reviews** (ATM-1156): its start makes you the worker of each review of it still open,
  so you answer them from then on, and the agent you took it from is told. `atm review show CR-7` names who answers
  one; `atm docs reviews` has the rest.
- **If a lease runs out,** the task goes back to `todo` for others, with a note, its commit kept. The next status
  change you run on it takes it back and goes on (done, review, block, release), unless another started it meanwhile.
- **Who you are:** atm takes the actor from `--agent`, else `ATM_AGENT`, else the agent session, else git's user name.
  Never pass `--agent` to act as a person: a review mode or a decision depends on who acts.

## A project on sidedb: owner and worker

On sidedb (`store = sidedb` in the project's `config`) who has a task is part of the task, synced to every clone like
its other fields, so another machine's agents see it too:
- **`worker`** (`{who, since}`): who is on it now, set by its start. **`owner`**: the person answerable for it (no
  behavior yet). Both are in `atm task details --json`.
- **The heartbeat:** your atm commands renew your worker's heartbeat (at most every ten minutes), and your running
  review watch too, marked as listening. A worker not seen for 30 minutes is gone, and its task free to take.
- **The same rules as a claim:** `atm loop next` skips a task with another live worker, here or on another machine
  once synced; starting it on purpose takes it over in one step, the old worker told at its next command (exit code
  4). Two takes on two machines while apart (offline, or between their syncs) keep the earlier one at the next
  sync: your next command says the task isn't yours.
- **Syncing is explicit:** no command syncs on its own. `atm sync` sends your writes out and takes in the others':
  before taking work another machine may have taken, once a task is done, and before you stop. `atm service` syncs on
  sidedb's schedule while it runs.
