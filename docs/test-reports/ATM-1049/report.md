# ATM-1049: remote projects end to end, against Docker machines

Run again on 2026-12-14 with this branch's debug build (`remote-projects`, after ATM-1051 to ATM-1056), by
[`tests/remote-e2e/run.mjs`](../../../tests/remote-e2e/README.md), which is kept in the repository and never run by CI.
The first run's findings (F1 to F6, below) are fixed. This run's screenshots replace the first run's.

## How

- **Machines:** three Docker containers of one Ubuntu 26.04 image (`tests/remote-e2e/`), each running `sshd` and
  `atm service`:
  - `box`, on port 22: `alpha` and `beta` in its default workspace, `gamma` in `team`;
  - `alt`, with `sshd` on port 2222, reached through a `Host alt-ssh` entry: `delta`;
  - `gone`, stopped, paused, killed and started during the run: `omega`.

  Each project (`seed.sh`) is a git repository with three tasks (one in progress), a document and a review of its last
  commit.
- **Client:** a fourth container, holding the CLI and the real app (`atm-app`, a debug build) under Xvfb.
  - The app is driven through its window over WebDriver: Ubuntu's WebKitWebDriver starts it in WebKitGTK automation
    mode. That is what `tauri-driver` does, without installing it.
  - Every screenshot below is of the app's own window. None is from a browser playing the app.
- **SSH:** a throwaway ed25519 key, an ssh config and an empty known-hosts file, made in a fresh temporary folder for
  the run.
  - They are mounted as the client's `~/.ssh`, and deleted with the containers at the end.
  - The machines' only authorized key is the key's public half.
  - The machines make their host keys on their first start.
  - Nothing of the user's `~/.ssh` is read or used, and no credential is committed.
- **No curl on the machines.** atm now carries corridor's bridge and uploads it (ATM-1052), so the image no longer
  installs curl.

## Result

**All 38 of the run's checks held.** Each one now checks what it names. The steps that only recorded what atm
answered in the first run now expect the right answer: adding by a name (ATM-1056), and the write in flight (ATM-1051).

Two steps are new:
- the Workspaces screen's remote projects (ATM-1053, step 20);
- the offline banner's countdown (ATM-1055, step 28).

Getting there, the rerun found two problems in the run itself and one in the app. All three are fixed:
- **The app:** the Workspaces screen read a workspace's projects once, when it opened. A project added through the
  Add machine dialog didn't show there until the screen was opened again. It now reads them again whenever the
  workspaces are reloaded. That fix is committed under ATM-1053, with a component test.
- **The run's timing:** it asked a restarted machine before its `sshd` listened. The CLI then said *the link to the
  remote was lost* rather than *the host key changed* (finding F7 below). The run now waits for `sshd` too.
- **The write in flight:** the first run unpaused gone before stopping it, and that let the comment through. It now
  kills gone while it is still paused, so the request is never answered.

| # | Step | Expected | Happened | |
|---|---|---|---|---|
| 1 | `atm machine list`, before any | none | *No machines.* | ✅ |
| 2 | `atm machine add box`, not on a terminal | refused: the new host key can't be confirmed | the fingerprint, then *atm's input isn't a terminal, so it can't be confirmed here … nothing was added* | ✅ |
| 3 | the same on a terminal, answering `n` | nothing added | *box's host key wasn't confirmed: nothing was added* | ✅ |
| 4 | answering `y` | the fingerprint is one of box's host keys (`ssh-keygen -lf` there); box added | box's ED25519 key's fingerprint; *Installing corridor's bridge on box… Added box (box): atm 0.49.0 answered there*, with no curl on box | ✅ |
| 5 | `atm machine add alt --port 2222` | refused, pointing to a `Host` entry | *alt is on port 2222, which atm can't give ssh yet: add a Host entry for it to ~/.ssh/config…* | ✅ |
| 6 | `atm machine add alt-ssh --name alt` (the `Host` entry, port 2222) | added | added, its ID `alt-ssh`, its name `alt` | ✅ |
| 7 | `atm machine list` | box and alt | both, each *in no workspace* | ✅ |
| 8 | `atm machine projects box` | its workspaces' projects with their IDs | `default`: alpha, beta; `team`: gamma | ✅ |
| 9 | `atm workspace add-project --machine box alpha` (by name) | alpha of box in `default` | *Added to default: alpha of default on box.* | ✅ |
| 10 | the same with alpha's ID | already there, nothing added twice | *Already in default: 074e… of default on box.* | ✅ |
| 11 | `… --machine box --all --server-workspace team remote-team` | all of box's `team` in `remote-team` | *Added to remote-team: all of team's projects on box.* | ✅ |
| 12 | `… --machine alt --all` (by the name given it) | all of alt's default workspace | *Added to default: all of default's projects on alt.* | ✅ |
| 13 | the same by its ID, `alt-ssh` | already there | *Already in default: …* | ✅ |
| 14 | `atm workspace projects default` | alpha on box, all of alt's default | both listed | ✅ |
| 15 | `atm workspace projects remote-team` | all of box's team | listed | ✅ |
| 16 | the app's sidebar | alpha @ box and delta @ alt, marked | *ALPHA · alpha @ box*, *DELTA · delta @ alt* ([01](01-sidebar.png)) | ✅ |
| 17 | the app's Add a machine: `gone` | its new host key's fingerprint to confirm | gone's ED25519 fingerprint, *Trust and connect* ([02](02-add-machine-fingerprint.png)) | ✅ |
| 18 | *Trust and connect* | gone added | *gone is added · atm 0.49.0 answered there* ([03](03-add-machine-added.png)) | ✅ |
| 19 | `default`'s Add project → gone → omega | omega @ gone in the sidebar | added ([04](04-machine-projects.png)) | ✅ |
| 20 | `default` on the Workspaces screen | its remote projects by machine, counted | *On box*: alpha; *On alt*: All projects of its default workspace; *On gone*: omega; *Projects 3* ([19](19-workspace-remote-projects.png)) | ✅ |
| 21 | alpha @ box's board | its tasks, read from box, the title marked | *ALPHA @ box - Tasks*, its 3 tasks ([05](05-remote-board.png)) | ✅ |
| 22 | ALPHA-1's page | its description | shown ([06](06-remote-task.png)) | ✅ |
| 23 | `docs/notes.md` | the document as box has it | shown ([07](07-remote-document.png)) | ✅ |
| 24 | CR-1 | the review, its round and diff | shown ([08](08-remote-review.png)) | ✅ |
| 25 | a comment on CR-1, *Comment now* | on box's CR-1 | there: `atm review comments CR-1` on box lists it ([09](09-remote-comment.png)) | ✅ |
| 26 | a task added on box (`atm task add` there) | on the board here, without a reload | *Made on box* appeared, 4 cards ([10](10-change-from-there.png)) | ✅ |
| 27 | gone stopped, on omega's board | offline, dimmed, read-only, the last answer kept, *Retry now* | all of it ([11](11-machine-offline.png)) | ✅ |
| 28 | the banner, read every 1.5 s | counts down to the next retry, never stuck at *0 s* | *retrying…* → *retrying in 1 s* → *retrying in 1 s* → *retrying…* → *retrying in 5 s* ([20](20-offline-countdown.png)) | ✅ |
| 29 | All projects' board, gone away | omega left out, said so | *gone's 1 project isn't shown: offline* ([12](12-board-absent.png)) | ✅ |
| 30 | gone started, *Retry now* | connected, the banner gone | so ([13](13-machine-back.png)) | ✅ |
| 31 | a comment sent with gone paused, then gone killed | *may not have been made*, the page reloaded (design §5.2) | *The connection to gone dropped before it answered: the change may not have been made. The page reloads; check it before trying again.* The comment stays in its box ([14](14-write-in-flight.png)) | ✅ |
| 32 | what reached gone | the comment once, or not at all | not at all: *CR-1: no comments* | ✅ |
| 33 | alt on the Workspaces screen | its route, host, atm's version, the workspaces using it | *SSH · alt-ssh · atm 0.49.0 · Linux x64*, used by *default: all projects* ([15](15-machine-detail.png)) | ✅ |
| 34 | Rename alt to *Alt box* | the new name here and in the sidebar | *DELTA · delta @ Alt box* ([16](16-machine-renamed.png)) | ✅ |
| 35 | Remove machine | alt and delta leave the app; nothing on alt changes | *Alt box is removed, and its projects from default. Nothing on Alt box changed.*; on alt, its workspace, tasks and git log the same before and after ([17](17-machine-removed.png)) | ✅ |
| 36 | gone's host key made again, the CLI (`atm machine projects gone`) | refused, saying the key changed | *gone's host key changed since it was trusted: check with whoever runs it… atm won't connect until the old key is removed from atm's known hosts* | ✅ |
| 37 | the same, in the app | the key changed, and what to do | the same words, over omega's last answer ([18](18-host-key-changed.png)) | ✅ |

(The run counts 38: seeding the machines is its first step.)

## The first run's findings, and what fixed them

| | Finding | Fixed by | Checked in step |
|---|---|---|---|
| F1 | A remote project couldn't be written to from the app | ATM-1051: the app's writes to a remote project go to its machine | 25, 31, 32 |
| F2 | atm carried no corridor bridge to upload | ATM-1052: the bridges are built into atm | 4 (no curl on the machines) |
| F3 | The Workspaces screen showed no remote projects | ATM-1053, and its reread fix above | 20 |
| F4 | The CLI didn't say a host key changed | ATM-1054: a call lost under a stopped connection says why it stopped | 36 |
| F5 | The offline banner stayed at *retrying in 0 s* | ATM-1055: the banner counts down | 28 |
| F6 | The CLI took IDs only | ATM-1056: a machine's or a project's name is taken too | 9, 12 |

F6's doubled space (*all projects of default␣␣on alt*) is left as it is: the CLI separates its columns with two spaces
everywhere. CR-402 says so, for you to decide.

## New findings

None of these failed a step. Each is for you to decide whether it becomes a task.

**F7. The CLI says *the link to the remote was lost* when a machine isn't taking connections** (low).
- Right after gone restarted, before its `sshd` listened, `atm machine projects gone` said *gone: the link to the
  remote was lost*.
- A second later, the same command said the host key changed, as it should.
- ATM-1054 waits up to 2 s for the connection's state to settle. Here the connection was still retrying when that
  ran out, so the CLI fell back to the call's own error.
- Better words would be *gone isn't answering (connection refused)*, or the connection's state when it stopped
  trying.
- **Decided on CR-399: ATM-1057**, then pulled into the sprint and fixed. Asked right after box restarted, the CLI
  now says *box isn't answering (ssh: connect to host box port 22: Connection refused): try again once it is back*.

**F8. A write that may not have been made says so twice** (low) ([14](14-write-in-flight.png)).
- Once in the review page's banner, and once under the comment box, as *Not saved: …*.
- One place is enough. The box's place is the one next to what the user typed.
- **Decided on CR-404: fixed, under ATM-1051.** Screenshot 14 is now from a run after the fix: the words show once,
  under the comment box.

**F9. A comment made from the client is the machine's user's** (observation) ([09](09-remote-comment.png)).
- The comment written in the client's app shows as *Dev on box*: atm on the machine writes it, as its own git
  user.
- **Decided on CR-404: this is fine.** No task.
