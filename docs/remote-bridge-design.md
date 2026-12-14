# atm over corridor: the app's link to projects on other machines (ATM-821)

**Status:** replaced in part by [remote access](remote-access-design.md) (ATM-973, approved): atm doesn't ship a host program of its own; corridor's
bridge reaches `atm service` on the remote through a Unix socket, and carries the REST routes' requests rather
than a message per use case. §2, §3, §5, §6's messages, §8 and §9 are replaced, each marked; §1 (what it's for), §4
and §6's list of use cases still hold. Written before that design, it says what was proposed then. The library itself is
designed in [corridor's repository](https://github.com/solo-swe/corridor/blob/main/docs/design.md). This document covers what atm builds on it: what it gives the user, its
protocol, its host program, and how every atm use case maps onto corridor's streams. The app's screens for remote projects (adding a
machine, a remote project's place in a workspace) are ATM-822's.

## 1. What it's for

### 1.1 For the user: projects from another machine, in a workspace

A user's projects aren't all on the machine in front of them: a build box, a home server, a cloud VM where agents
run. corridor lets atm **add projects from another machine to a workspace**, where they work like local ones.

1. **Add a machine.** From the Workspaces screen's *Add project…*, a new way in: *From another machine…*. The user
   types an SSH destination (or a `~/.ssh/config` alias), or picks a machine from their tailnet's list. The first
   time, they confirm its host key, or approve the login in the browser if their tailnet asks.
2. **Choose its projects.** atm lists the atm projects on that machine (its registered projects, with their names,
   keys and summaries). The user adds **one**, **several**, or **all of them**. *All* is one entry that follows the
   machine: a project registered there later appears in the workspace by itself.
3. **Work with them.** Remote projects sit beside local ones in the workspace, marked with their machine's name: their
   boards, tasks, documents, reviews and inbox, live, with the same actions (deciding a review, answering an inbox
   question). The Projects overview, the board and the agents' view cover local and remote projects together.
4. **When the machine is out of reach** (asleep, offline, a network change), its projects stay listed, shown as
   offline with when atm tries again, and come back by themselves.

Agents don't change: they run on the remote machine with that machine's atm, as today. atm on the user's machine shows
and acts on their projects. The screens for these steps are ATM-822's.

### 1.2 Clients: desktop now, mobile later

| Client | Transport (corridor) | Tailscale | Status |
|---|---|---|---|
| **The desktop app** (macOS, Linux, Windows) | `SystemSsh`: the system's `ssh` with the user's setup | the `Tailscale` route: the tailnet's machine list, its host keys, approval | the first version |
| **A mobile app** (iOS, Android; Tauri 2 builds for both) | a Rust SSH library (`russh`) behind corridor's `Transport` trait: a phone has no `ssh` binary and no `~/.ssh` | the Tailscale app gives the network; there is no `tailscale` CLI on a phone, so machines are typed by name, host keys are pinned on first use, and Tailscale SSH's approval works through the same banner | later: needs corridor's in-library transport and a key kept in the platform's keychain |

Nothing in atm's protocol or host program depends on the client's platform: a mobile app sends the same calls to the
same host program. What a mobile client needs is corridor's (a second transport, and the `Tailscale` route without
the CLI), and the mobile app itself (Q4).

### 1.3 How it works, in short

- **atm's app** opens one `corridor::Client` per remote machine, and shows that machine's projects beside the local
  ones.
- **atm's host program** is a stdio program that `sshd` starts for the connection. Its handler calls **atm-lib
  directly**, the same functions that answer atm's REST routes and the app's commands today. There is no atm server
  on the remote, no port and no socket.
- **Every atm use case** (tasks, documents, reviews, the inbox, live changes) is a corridor call, subscription or byte
  stream (§6). The rules (who may decide a review, which files may be read) stay in atm-lib, in one place.
- **Agents are unchanged.** They run on the remote machine with that machine's atm, as today. corridor is how the app
  shows and acts on their projects.

```mermaid
flowchart LR
  subgraph local["The user's machine"]
    APP["atm app (Tauri)<br/>dashboard"] --> CL["corridor::Client&lt;AtmProtocol&gt;"]
    APP --> LLIB["atm-lib<br/>(local projects)"]
    CL -- "stdin / stdout pipes" --> SSH["ssh"]
  end
  subgraph remote["Remote machine"]
    SSHD["sshd, or tailscaled"] -- "the channel's stdin / stdout" --> HOST
    subgraph HOST["atm host program, one process per connection"]
      SERVE["corridor::host::run"] --> H["atm's Handler"]
      H --> RLIB["atm-lib, linked in"]
    end
    RLIB --> FILES[(".agentic-task-manager/<br/>and git, on disk")]
    AG["agents with the remote's atm CLI"] --> FILES
  end
  SSH == "one SSH exec channel" ==> SSHD
```

## 2. atm's protocol

> [!NOTE]
> **Replaced** ([remote access](remote-access-design.md) §5.4): `AtmProtocol` has one call, `Call::Http { method, path, headers, body }`,
> answered by `atm service`'s REST router; no message per use case, no subscriptions yet (pages poll with ETags).

A crate both halves depend on, `crates/atm-corridor-protocol` (on `atm-common`'s types), implements `corridor::Protocol`:

```rust
pub struct AtmProtocol;

impl corridor::Protocol for AtmProtocol {
    const NAME: &'static str = "atm";
    const VERSION: u32 = 1;      // both sides of an atm release match; bumped when a message changes
    type Call = Call;
    type Reply = Reply;
    type Subscribe = Watch;
    type Event = Change;
}
```

The messages are §6's, one `Call` variant per row: the request carries what the route's path and query carry today
(a project ID, a path, a review reference, filters, an ETag), and the reply is the same JSON view the route answers
with, from `atm-common`'s schema. So the dashboard reads a remote project's answer exactly as it reads a local one.

## 3. The host program

> [!NOTE]
> **Replaced** ([remote access](remote-access-design.md) §5.2, §5.4): no host program of atm's. corridor 0.4 installs its own bridge, which
> connects to an endpoint atm names: the Unix socket `~/.local/share/atm/corridor.sock`, served by `atm service`
> beside its HTTP listener, which starts at login (ATM-1046). §3.1's table weighed a daemon and `atm service`
> against linking atm-lib; corridor's endpoint and the REST routes as the one implementation changed that.

### 3.1 What answers on the remote

The handler links atm-lib and calls it in-process. The options atm has:

| Host-side API | How a request reaches atm-lib | Remote needs | Verdict |
|---|---|---|---|
| **The host program links atm-lib** (proposed) | frames on the SSH channel → `Handler` → atm-lib, in one process | a build of the host program | nothing running between connections, nothing listening, one code path for every route |
| A daemon on a Unix socket, relayed to | frames → host program → the socket → a daemon → atm-lib | a daemon kept running on every project machine | right for an app whose state lives in a server (herdr). atm's state lives in files, so a daemon adds a process and buys nothing |
| `atm service` (HTTP on `127.0.0.1`), through the host program or `ssh -L` | frames or a forwarded port → HTTP → atm-api → atm-lib | `atm service` running, its session token, `AllowTcpForwarding` for `-L` | two protocols for one request, the browser's Origin and token checks to work around, a port open on the remote |
| The `atm` CLI, one `ssh` command per call (`atm task list --json`) | a new exec channel and process per request | atm installed | no subscriptions, a process start per call, sshd's `MaxSessions` |

Live changes come from atm-lib's file watcher (`notify`) in the same process, as `atm service` and the app watch
local projects today.

### 3.2 atm itself, or a small atm-host

| | `atm corridor`, atm's own binary | `atm-host`, a binary from atm-lib alone |
|---|---|---|
| Size of what's uploaded | atm's binary (the dashboard is embedded in it, several MB) | atm-lib without the dashboard, the CLI or the server: smaller |
| A remote that already has atm (Homebrew, a release) | corridor's `existing` mode uses it when its version matches: nothing to upload | always uploaded |
| Builds in the release | none new: atm is already built for Linux and macOS | one more binary per target |

Proposed: **`atm corridor`**, so a machine with the same atm installed needs nothing, and the release builds no
new binary (Q1).

### 3.3 Builds and where the app gets them

atm's release already builds atm for Linux x86-64 and arm64 (musl) and macOS (signed and notarized). The app gets
the build for a remote from atm's GitHub release on first need, checked against the release's `SHA256SUMS`, and keeps
it in its cache, so the app's bundle doesn't grow by a binary per platform (corridor's `HostProgram::release`; Q2).
corridor uploads it to the remote, where it lives in `~/.local/share/atm/corridor/atm-<version>`.

## 4. Routes in atm

- **Plain SSH:** the user types a destination or a `~/.ssh/config` alias. An unknown host key shows its fingerprint
  for the user to confirm; a changed key stops, with what to check.
- **Tailscale:** the app lists the tailnet's machines from corridor's `Tailscale` route, so adding a machine is a pick
  from a list. A check-mode rule shows *Approve the connection to build-box in your browser* with a button that
  opens the URL.
- The screens for both, and how a remote project sits in a workspace, are ATM-822's.

## 5. Security

> [!NOTE]
> **Replaced** ([remote access](remote-access-design.md) §5.5, §5.6): the entry below is I39 there, for the socket's handler, which passes each
> call to the REST router as the machine's user, with the server's own token and Origin.

**The threat model:** the remote machine is trusted as far as the user's SSH login to it, and its answers are data.
corridor's own rules (host keys, credentials, fixed commands, checksums, frame limits) are in
[corridor's design §8](https://github.com/solo-swe/corridor/blob/main/docs/design.md#8-security). atm's on top:

| Rule | How |
|---|---|
| The host program does only what atm-lib's operations do | the handler maps each `Call` to the atm-lib function behind the matching REST route or app command, with the same checks: the same path refusals for documents (`.git`, `.env`, keys, ignored files), the same review rules, the inbox's rule that an agent doesn't add or edit |
| Changes act as the SSH user, never as an agent | a review decision, a comment or an inbox item is recorded under the remote's git identity for that user, as the REST routes act as the user at the machine |
| Replies are data | a remote reply is decoded into `atm-common`'s types; a document is rendered by CompMD as a local one is, with the dashboard's usual sanitizing; a path in a reply never opens a local file |
| No new listening entry point | the host program opens no port; the app's commands for remote projects are the app's own IPC (I25) |

**The entry for `docs/security-architecture.md`**, added by the task that ships the host program:

> **I-new: remote projects over corridor.** The app runs `ssh` to machines the user added, and atm's host program
> answers on one exec channel with atm-lib's operations. Checks: the handler's mapping is tested call by call against
> the REST routes' refusals (a fake atm-lib); changes act as the SSH user (a test that the recorded author is the
> user, never an agent); replies are decoded strictly (malformed and oversized replies refused). corridor's own checks
> are its README's.

## 6. atm's use cases over corridor

> [!NOTE]
> **The messages are replaced** ([remote access](remote-access-design.md) §5.4): each use case below is its REST route, carried over corridor as
> `Call::Http`, answered by the same route as from the page. The rows still list what a remote project needs.

Every place the dashboard or the app reads or changes a project today, from the routes in
[multi-project-api.md](multi-project-api.md) §2 and the app's commands, mapped to the corridor stream that carries
it for a project on another machine. Message names are illustrative until the `atm-corridor-protocol` task fixes them. On the host,
each is answered by the same atm-lib function that answers the route and the app's command today.

### 6.1 Projects, search, stats and the timeline

| Use case | Today (route · app command) | Stream | Message |
|---|---|---|---|
| The remote machine's projects and their summaries (cards, the project chooser) | `GET /api/projects` · `list_projects` | call | `Call::Projects` |
| Search across projects | `GET /api/search?q=` · `search` | call | `Call::Search { q }` |
| A project's tasks with what atm derives (Board, List, Dependencies, details) | `GET …/projects/<id>/tasks` · `project_tasks` | call, with the last ETag, answered `NotModified` while unchanged | `Call::Tasks { project, filters, etag }` |
| The archive's tasks (Progress, Overview) | `…/tasks?archived=true` · `project_tasks` | call | `Call::Tasks { project, archived: true, … }` |
| Stats, progress and the forecast | `GET …/stats` · `project_stats` | call | `Call::Stats { project, tasks, from, to }` |
| A project's timeline | `GET …/projects/<p>/timeline` · `project_timeline` | call | `Call::Timeline { project, from, to, bucket }` |
| The machine's projects on the all-projects timeline | `GET …/timeline` · `timeline` | call | `Call::Timeline { from, to }` |
| Live claims from every worktree (Agents, the cards' agent marks) | `GET /p/<id>/claims.json` · `claims` | call | `Call::Claims { project }` |
| A project's git worktrees | `GET /p/<id>/worktrees.json` · `worktrees` | call | `Call::Worktrees { project }` |
| A project's logo | `GET /p/<id>/logo` · `logo` | bytes | `Call::Logo { project }` |

### 6.2 Documents and files

| Use case | Today | Stream | Message |
|---|---|---|---|
| The Documents page's list | `GET …/documents` (no path) · `project_documents` | call | `Call::Documents { project, q }` |
| A document in the viewer (Markdown, code, text; at most 1 MB) | `GET …/documents?path=` · `document` | call (fits one `MSG`) | `Call::Document { project, path }` |
| A file as a commit or tree has it (a review round's side) | `…/documents?path=&at=` · `document` | call; at a full object ID the app caches it for good, as the browser does | `Call::Document { project, path, at }` |
| An image (at most 5 MB) | `GET …/files?path=` · `file` | bytes | `Call::File { project, path, at }` |

### 6.3 Code reviews

| Use case | Today | Stream | Message |
|---|---|---|---|
| The Reviews list | `GET …/reviews?q=&status=…` · `project_reviews` | call | `Call::Reviews { project, query }` |
| A review's page, one round or the change between two | `GET …/reviews/<CR>?round=&against=` · `project_review` | call; a page over 4 MiB (a huge diff) sends its file patches as bytes (Q3) | `Call::Review { project, review, round, against }` |
| The user's drafts on a review | `GET …/reviews/<CR>/drafts` · `list_review_drafts` | call | `Call::ReviewDrafts { project, review }` |
| Opening, closing, the tasks it reviews, a decision, a comment, an edit or resolve, a reply, a poke, a draft added, changed or removed | `POST`/`PATCH`/`PUT`/`DELETE …/reviews/…` · `create_review`, `close_review`, `set_review_tasks`, `submit_review_decision`, `add_review_comment`, `update_review_comment`, `reply_to_review_comment`, `poke_review`, `add_review_draft`, `update_review_draft`, `remove_review_draft` | call each, never resent by corridor after a drop | `Call::ReviewChange { project, review, change }` |
| A live review's page following the working copy | `subscribe_working_copy` | subscription | `Watch::WorkingCopy { project }` → `Change::WorkingCopy` |

### 6.4 The inbox

| Use case | Today | Stream | Message |
|---|---|---|---|
| A project's inbox, by state, of the archive | `GET …/inbox?state=&archived=` · `project_inbox` | call, with the ETag | `Call::Inbox { project, state, archived }` |
| *Asked of you* | `GET …/inbox/asked` · `inbox_asked` | call | `Call::InboxAsked { project }` |
| An item added, edited, discarded or restored, a reply | `POST`/`PATCH …/inbox…` · `add_inbox_item`, `edit_inbox_item`, `decide_inbox_item`, `reply_inbox_item` | call each, never resent | `Call::InboxChange { project, change }` |

### 6.5 Live changes

| Use case | Today | Stream | Message |
|---|---|---|---|
| A project's tasks, reviews, inbox or claims changed (the page refreshes what it shows) | the app's `subscribe_project`; the browser polls with ETags | subscription | `Watch::Project { project }` → `Change::Tasks { etag }`, `Change::Reviews`, `Change::Inbox`, `Change::Claims` |
| The machine's list of projects changed (one added, one gone missing) | the app's `subscribe_workspace` | subscription | `Watch::Projects` → `Change::Projects` |
| After a reconnect | — | corridor resubscribes; each stream yields `Resubscribed`, and the page reloads with its ETags (cheap when nothing changed) | — |

### 6.6 What stays on the user's machine

| Use case | Why it isn't a corridor call |
|---|---|
| Workspaces: which projects, local or remote, a workspace lists, and its look | the workspace file is the user's, on their machine (ADR-003). A remote project is an entry naming its machine and route; ATM-822 decides its shape |
| The app's tabs, windows, settings, the last workspace opened | the app's own state |
| The dashboard page, Help, What's new, About | in the app's bundle |
| The Projects overview, board and agents across machines | the app merges each machine's answers with the local projects; there is no cross-machine call |
| Show in Finder, open in an editor | a local action; for a remote project the app offers to copy the path, or an editor's remote mode if one is set up (ATM-822) |
| The server's identity check (`/__atm/whoami`) and the page's version check | replaced by corridor's HELLO, which carries the host program's version |

### 6.7 What this shows

- **Every use case is a call, a subscription or a byte stream.** None needs the host to open a stream, and none needs
  anything atm-lib doesn't already answer.
- **Changes are calls**, never resent after a drop. The app reloads, and asks the user about a change whose result it
  didn't see.
- **Size:** everything fits corridor's 4 MiB message limit but images (bytes) and an extreme review page (Q3).

## 7. Tests

- **The handler, alone:** each `Call` against a fake atm-lib behind a trait, checking the function it calls, the reply
  it maps each answer to (data, nothing, each refusal), and that changes carry the user's identity.
- **Through corridor's `Local` transport:** the app's client and atm's host program over pipes, on a temporary project:
  each use case of §6 once, a subscription told of a task change, a reconnect yielding `Resubscribed`.
- **The CLI suite:** `atm corridor` started as corridor starts it (preamble, HELLO, exit codes), in
  `tests/scripts/`.
- corridor's own SSH and Tailscale tests are in its repository.

## 8. Open questions

> [!NOTE]
> **Settled by** [remote access](remote-access-design.md): no host program (1, 2), a review page is a REST response (3), desktop first (4), and
> *All projects* is one entry that follows the machine (5, kept in [remote projects](remote-projects-design.md)).

1. **The host program:** `atm corridor` in atm's own binary (proposed, §3.2), or a smaller `atm-host`?
2. **Where the app gets remote builds:** downloaded from atm's release on first need (proposed, §3.3), or bundled in
   the app?
3. **A review page over 4 MiB:** its file patches as a byte stream, or one call per file?
4. **Mobile:** desktop first, with corridor's API and atm's protocol kept free of desktop assumptions (proposed,
   §1.2)? Or should corridor's `russh` transport come in its first version, so a mobile client can follow soon?
5. **"All projects" of a machine:** one workspace entry that follows the machine (proposed, §1.1), or a one-time
   import of the projects it has now?

## 9. Implementation tasks

> [!NOTE]
> **Replaced** by [remote access](remote-access-design.md) §9's tasks (ATM-1031 to ATM-1046); the ones below (ATM-857 to ATM-860) were skipped.

Once corridor's first tasks are in (its wire, host and client halves, `OpenSsh` and installing: COR-3 to COR-6 and
COR-8, in corridor's own task list):

1. **`atm-corridor-protocol`:** the protocol crate, its `Call`, `Reply`, `Watch` and `Change` from §6, on `atm-common`'s types.
2. **The host program:** `atm corridor`, the handler over atm-lib for every row of §6, the watcher's events as
   subscriptions; its unit tests and the CLI suite's.
3. **The app's client:** one `corridor::Client` per remote machine, the app's commands answered from a remote project
   when the project is one, the connection state for the UI; the `Local` transport's integration tests.
4. **Security:** the entry in `docs/security-architecture.md` (§5) and its checks.
5. **The screens** (adding a machine, the tailnet's list, host key confirmation, approval): ATM-822's design.
