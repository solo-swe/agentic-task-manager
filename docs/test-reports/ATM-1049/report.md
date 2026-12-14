# ATM-1049: remote projects end to end, against Docker machines

Tested on 2026-12-14 with this branch's debug build (`remote-projects`, after ATM-1041), by
[`tests/remote-e2e/run.mjs`](../../../tests/remote-e2e/README.md), which is kept in the repository and never run by CI.

## How

- **Machines:** three Docker containers of one Ubuntu 26.04 image (`tests/remote-e2e/`), each running `sshd` and
  `atm service`:
  - `box`, on port 22: `alpha` and `beta` in its default workspace, `gamma` in `team`;
  - `alt`, with `sshd` on port 2222, reached through a `Host alt-ssh` entry: `delta`;
  - `gone`, stopped and started during the run: `omega`.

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
- **The machines need curl.** `Dockerfile` installs it so that corridor's bridge can be downloaded; why is finding
  F2.

## Result

34 of the run's 36 checks held, but 4 of them didn't test what they named. One was the write-in-flight step: it was
hard-coded to pass, and couldn't be tested anyway while F1 stands (the script now checks it properly). The other
three only record what atm answered:
- adding a project by its name;
- adding a machine's projects by the name given to the machine;
- the default workspace's listing.

The 2 failures are real (F1, F4). Two more problems showed only in the screenshots (F3, F5), and the first runs
found one in the install (F2). Six findings in all, F1 to F6 below.

| # | Step | Expected | Happened | |
|---|---|---|---|---|
| 1 | `atm machine list`, before any | none | *No machines.* | ✅ |
| 2 | `atm machine add box`, not on a terminal | refused: the new host key can't be confirmed | the fingerprint, then *atm's input isn't a terminal, so it can't be confirmed here … nothing was added* | ✅ |
| 3 | the same on a terminal, answering `n` | nothing added | *box's host key wasn't confirmed: nothing was added* | ✅ |
| 4 | answering `y` | the fingerprint is one of box's host keys (`ssh-keygen -lf` there); box added | box's ED25519 key's fingerprint; *Installing corridor's bridge on box… Added box (box): atm 0.49.0 answered there* | ✅ |
| 5 | `atm machine add alt --port 2222` | refused, pointing to a `Host` entry | *alt is on port 2222, which atm can't give ssh yet: add a Host entry for it to ~/.ssh/config…* | ✅ |
| 6 | `atm machine add alt-ssh --name alt` (the `Host` entry, port 2222) | added | added, its ID `alt-ssh`, its name `alt` | ✅ |
| 7 | `atm machine list` | box and alt | both, each *in no workspace* | ✅ |
| 8 | `atm machine projects box` | its workspaces' projects with their IDs | `default`: alpha, beta; `team`: gamma | ✅ |
| 9 | `atm workspace add-project --machine box alpha` (by name) | (observed) | refused: *box's workspace default has no project alpha*; it takes the ID (F6) | — |
| 10 | the same with alpha's ID | alpha of box in `default` | *Added to default: e9b92bf6 of default on box.* | ✅ |
| 11 | `… --machine box --all --server-workspace team remote-team` | all of box's `team` in `remote-team` | *Added to remote-team: all of team's projects on box.* | ✅ |
| 12 | `… --machine alt --all` (by the name given it) | (observed) | refused: *no machine alt*; machines are named by their ID (F6) | — |
| 13 | `… --machine alt-ssh --all` | all of alt's default workspace | added | ✅ |
| 14 | `atm workspace projects default` and `remote-team` | the remote entries, with their machines | listed, with a doubled space: *all projects of default␣␣on alt* (F6) | ✅ |
| 15 | the app's sidebar | alpha @ box and delta @ alt, marked | *ALPHA · alpha @ box*, *DELTA · delta @ alt* ([01](01-sidebar.png)) | ✅ |
| 16 | the app's Add a machine: `gone` | its new host key's fingerprint to confirm | gone's ED25519 fingerprint, *Trust and connect* ([02](02-add-machine-fingerprint.png)) | ✅ |
| 17 | *Trust and connect* | gone added | *gone is added · atm 0.49.0 answered there* ([03](03-add-machine-added.png)) | ✅ |
| 18 | `default`'s Add project → gone → omega | omega @ gone in the sidebar | added ([04](04-machine-projects.png)) | ✅ |
| 19 | alpha @ box's board | its tasks, read from box, the title marked | *ALPHA @ box - Tasks*, its 3 tasks ([05](05-remote-board.png)) | ✅ |
| 20 | ALPHA-1's page | its description | shown ([06](06-remote-task.png)) | ✅ |
| 21 | `docs/notes.md` | the document as box has it | shown ([07](07-remote-document.png)) | ✅ |
| 22 | CR-1 | the review, its round and diff | shown ([08](08-remote-review.png)) | ✅ |
| 23 | a comment on CR-1, *Comment now* | on box's CR-1 | **not saved**: *invalid args `project` for command `add_review_comment`: "e9b92bf6@box" isn't a project ID* ([09](09-remote-comment.png), F1) | ❌ |
| 24 | a task added on box (`atm task add` there) | on the board here, without a reload | ALPHA-4 *Made on box* appeared ([10](10-change-from-there.png)) | ✅ |
| 25 | gone stopped (`docker compose stop`), on omega's board | offline, dimmed, read-only, the last answer kept, *Retry now* | all of it ([11](11-machine-offline.png)), the banner saying *retrying in 0 s* (F5) | ✅ |
| 26 | All projects' board, gone away | omega left out, said so | *gone's 1 project isn't shown: offline* ([12](12-board-absent.png)) | ✅ |
| 27 | gone started, *Retry now* | connected, the banner gone | so ([13](13-machine-back.png)) | ✅ |
| 28 | a comment sent with gone paused, then stopped | *may not have been made*, the page reloaded (design §5.2) | **not testable**: the comment is refused before it leaves, as in step 23 ([14](14-write-in-flight.png), F1) | ❌ |
| 29 | what reached gone | the comment once, or not at all | none | ✅ |
| 30 | alt on the Workspaces screen | its route, host, atm's version, the workspaces using it | *SSH · alt-ssh · atm 0.49.0 · Linux x64*, used by *default: all projects* ([15](15-machine-detail.png)) | ✅ |
| 31 | Rename alt to *Alt box* | the new name here and in the sidebar | *DELTA · delta @ Alt box* ([16](16-machine-renamed.png)) | ✅ |
| 32 | Remove machine | alt and delta leave the app; nothing on alt changes | *Alt box is removed, and its projects from default. Nothing on Alt box changed.*; on alt, its workspace, tasks and git log the same before and after ([17](17-machine-removed.png)) | ✅ |
| 33 | gone's host key made again, the CLI (`atm machine projects gone`) | refused, saying the key changed | **_gone: the link to the remote was lost_** (F4) | ❌ |
| 34 | the same, in the app | the key changed, and what to do | *gone's host key changed since it was trusted: check with whoever runs it… atm won't connect until the old key is removed from atm's known hosts* ([18](18-host-key-changed.png)) | ✅ |

In steps 25, 27 and 34, gone kept its host key across the stop and start, and atm reconnected on its own key. Step 33
made a new key on purpose.

## Findings

Each is proposed as a follow-up task; none was fixed here.

**F1. A remote project can't be written to from the app** (high).
- `send` in `dashboard/src/lib/api/review-changes.ts` hands every change to the app's local command
  (`add_review_comment`, …) with the page's ID `<id>@<machine>`. The command refuses it as a project ID.
- So every review change and every inbox change on a remote project fails, though the design has writes reach the
  machine (§5.2, *A write while the machine isn't connected is refused before it leaves*).
- The fixture-based e2e specs read remote pages but never write to one, so nothing caught it.
- It also leaves step 28, a write whose connection drops, untested.

**F2. atm carries no corridor bridge to upload** (high, found on the first runs, before the image had curl).
- The workspace's `Cargo.toml` turns corridor's default features off, its `embedded-bridges` with them. Its comment
  says *which only the app needs*, but neither the app nor the CLI turns the feature back on.
- On a machine without curl or wget, adding it failed, in the CLI and the app alike: *corridor's bridge couldn't be
  installed on box (the download on the remote: the remote has neither curl nor wget; the download on this machine:
  this machine has no curl)*.
- A machine without access to github.com fails the same way.
- Proposed: turn `embedded-bridges` on where a connection is opened (atm-lib, or the app and the CLI). It adds the
  Linux bridge builds to the binary, so the size is a decision.

**F3. The Workspaces screen shows no remote projects in a workspace** (medium).
- `default` shows *0 projects* and *No projects yet* while it lists alpha @ box, delta @ alt and omega @ gone, all
  in the sidebar ([02](02-add-machine-fingerprint.png), [17](17-machine-removed.png)).
- The design's §2 has the workspace's *Projects* list show its remote projects grouped by machine, after its local
  ones (*On build-box*), and count them.

**F4. The CLI doesn't say a host key changed** (medium).
- With gone's key made again, `atm machine projects gone` says *gone: the link to the remote was lost*. That is the
  call's error, not the connection's state.
- The app says the key changed and what to do (step 34). The CLI should say the same when a call fails because the
  connection stopped.

**F5. The offline banner's countdown stays at *retrying in 0 s*** (low) ([11](11-machine-offline.png)).
- The words are the state's when it came, and nothing counts them down.
- Seen twice. Each time, a reconnect attempt was already due when the screenshot was taken.

**F6. The CLI's names for things** (low).
- `atm workspace add-project --machine` takes a project's ID only (`e9b92bf6`). The name `machine projects` prints
  beside it is refused (*has no project alpha*).
- A machine is named by its ID only. The name given with `--name` is refused (*no machine alt*), where
  `alt-ssh` is accepted.
- `atm workspace projects` prints an entry for all of a workspace with a doubled space: *all projects of default␣␣on
  alt*.
- The first two may be by design. Taking the name too, where it names one thing, would match what `machine projects`
  shows.
