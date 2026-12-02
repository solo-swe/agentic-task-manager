# Remote projects in the app (ATM-822)

**Status:** draft, in review. §10 lists the open questions, §11 the implementation tasks. The connection itself (the
library, atm's protocol, its host program, and which atm operation travels as which stream) is settled in
[atm over corridor](remote-bridge-design.md) and corridor's own
[design](https://github.com/solo-swe/corridor/blob/main/docs/design.md). This document is what the user sees and
what atm keeps: machines, remote projects in workspaces, the screens, the states, and the security entry.

## 1. In short

- **A machine** is another computer the app reaches over corridor, given by its host, user and port; atm finds whether
  it's plain SSH or a tailnet machine. The app keeps a list of them.
- **A remote project** is a workspace entry naming a machine and one of its atm projects. *All projects on a machine*
  is one entry that follows that machine's list.
- **They are added where local projects are**: the Workspaces screen's *Add project…* gains *From another machine…*
  ([workspaces design](workspaces-sidebar-design.md) §5.1). The webapp doesn't add or show them (§8).
- **They work like local projects**, marked with their machine, and show plainly when their machine is out of reach.

## 2. Machines

### 2.1 What the app keeps

`machines.json` in atm's state folder, beside the workspaces ([multi-project-api.md](multi-project-api.md) §5), written
atomically under the folder's lock as the other files are:

```json
{
  "version": 1,
  "machines": [
    { "id": "build-box", "name": "Build box", "host": "build-box.lan", "user": "me", "port": 22, "route": "ssh", "added_at": "…" },
    { "id": "home-server", "name": "Home server", "host": "home-server", "user": "me", "route": "tailscale", "added_at": "…" }
  ]
}
```

- `id` is the machine's name in atm (letters, digits, `-`, at most 32), unique, chosen when it's added (from the host
  name) and never reused while the machine is listed. It appears in addresses (§5.3).
- `host`, `user` and `port` are what the user typed (§3.2): `user` and `port` only when given, else `ssh`'s own
  defaults and `~/.ssh/config` apply.
- `route` is the one atm found for that host when it was added (§3.2), corridor's `ssh` or `tailscale`, kept so later
  connections don't look again; *Reconnect* in the Workspaces screen (§6) looks again.
- **No credentials and no host keys here.** Keys stay with `ssh` and the agent; pinned host keys are in corridor's
  known-hosts file, in the same state folder (`corridor/known_hosts`).

### 2.2 Remote projects in a workspace

A workspace's `projects` ([ADR-003](adr/ADR-003-workspaces.md), the format in multi-project-api.md §5.1) gain two kinds
of entry beside today's local ones:

```json
{ "machine": "build-box", "id": "1f3a9c2e", "name": "Agentic Task Manager", "path": "/home/me/agentic-task-manager", "added_at": "…" }
{ "machine": "build-box", "all": true, "added_at": "…" }
```

- **One project** is keyed by its machine and its `path` there, as a local one is by its path. `id` and `name` are
  copied from the remote's answer and kept up to date, as for local projects.
- **All of a machine's projects** is one entry: the workspace shows whatever that machine lists, now and later. A
  project the user also added by itself is listed once.
- An older atm that reads the file skips the entries it doesn't know (an entry without `path` is already skipped);
  that is checked before the format changes. ADR-003 gets a note for the new entries.

### 2.3 The same project in two places

A project cloned on the laptop and on the build box has the same `meta.id` in both. They are **two projects** in atm:
different working copies, different claims, different agents. A remote project's identity is its machine plus its
ID, so both can be in one workspace, each marked with where it is (§5.1).

## 3. Adding a machine and its projects

### 3.1 Where it starts

The Workspaces screen's *Add project…* popover (workspaces design §5.1) gets a third way in, in the app only:

```wireframe {alt="The Add project popover with three ways in: a project atm knows, a folder, and from another machine"}
window "Add project to Work" device=desktop:
  panel:
    section "A project atm knows":
      list:
        item "CMD · CompMD · in Home"
        item "WEB · Website · in Experiments"
    separator
    button "Choose a folder…" icon="folder"
    button "From another machine…" icon="server" id=remote
    section "Machines":
      list:
        item "build-box · 3 projects · connected" chevron
        item "home-server · offline" chevron
annotation "Opens the Add machine dialog (§3.2)" target="remote" position=right
```

Machines already added are listed under it: picking one goes straight to choosing its projects (§3.4).

### 3.2 Choosing the machine

One form, the three things `ssh` needs. The user doesn't choose between SSH and Tailscale: atm finds the route.

```wireframe {alt="The Add machine dialog: host, user and port, with suggestions under the host field"}
window "Add a machine" device=desktop:
  panel:
    input placeholder="Host: a name, an address, a ~/.ssh/config alias or a tailnet machine" id=host
    list:
      item "home-server · tailnet"
      item "gpu-vm · tailnet"
      item "build-box · ~/.ssh/config"
    row:
      input placeholder="User (optional)"
      input placeholder="Port (optional)"
    text "atm uses your ssh setup: keys, the agent, ~/.ssh/config. Passwords aren't supported yet." muted size=small
  footer:
    row justify=end:
      button "Cancel"
      button "Connect" primary id=connect
annotation "Suggestions as you type, from your tailnet and ~/.ssh/config, only when they come quickly (below)" target="host" position=right
annotation "Connects, then shows the machine's projects (§3.4)" target="connect" position=bottom
```

- **Host, user, port.** The host is anything `ssh` takes: a host name, an IP address, a `~/.ssh/config` alias, or a
  tailnet machine's name, MagicDNS name or `100.x` address. User and port are optional; without them, `ssh`'s defaults
  and `~/.ssh/config` decide.
- **atm finds the route.** When the `tailscale` CLI is there and the host is a tailnet machine with Tailscale SSH on,
  the connection uses corridor's `Tailscale` route (the tailnet vouches for the host key, and check mode's approval
  works); otherwise it's the plain SSH route. A tailnet machine with its own `sshd` is plain SSH at its MagicDNS
  name. Nothing to choose, and nothing changes for a host the tailnet doesn't know.
- **Suggestions are a convenience, not a step.** Under the host field: the tailnet's online machines (one local call to
  `tailscaled`, `tailscale status --json`) and the `Host` aliases in `~/.ssh/config` (a file read). Each source is
  asked once when the dialog opens, with a short time limit (about 300 ms); a source that's missing, slow or fails is
  left out without a word, and the field works the same.
- **The machine's name in atm** defaults to the host's short name, editable after it connects.
- **corridor** needs one addition for this: a target built from host, user and port that resolves its route
  (`Target::host(…)`), beside today's `Target::ssh` and `Target::tailscale`. It's left as an item in corridor's own
  task list.

### 3.3 Connecting the first time

The dialog follows corridor's states (corridor design §7.1) in place, one at a time:

```wireframe {alt="The connect step's three cases: confirm a host key, approve in the browser, and setting up atm on the machine"}
window "Add a machine: build-box" device=desktop:
  section "A new host key":
    text "build-box's key isn't known yet. Check it matches the machine's before trusting it:"
    text "ED25519 SHA256:3fK1…Qe9w" bold id=fp
    row justify=end:
      button "Cancel"
      button "Trust and connect" primary
  section "Approve in your browser (Tailscale)":
    text "Your tailnet asks you to approve this connection."
    row justify=end:
      button "Open approval page" primary id=approve
  section "Setting up atm on build-box":
    progress value=8 max=18 label="Uploading atm 0.48.0 (8 of 18 MB)"
    text "Once per atm version. Nothing runs on build-box when the app isn't connected." muted size=small
annotation "Shown only for the SSH route; a host already in ~/.ssh/known_hosts connects with no question" target="fp" position=right
annotation "Opens the URL in the browser; the dialog goes on by itself once approved" target="approve" position=right
```

Each failure stops here with what to do: *a changed host key* (what to check, and that atm won't connect until the old
key is removed), *authentication failed* (set up a key; the public key to copy), *no build for this machine*
(its OS and CPU), *couldn't reach it* (retry).

### 3.4 Choosing its projects

```wireframe {alt="Choosing build-box's projects: all of them, or some, each with its key, name and path"}
window "Add projects from build-box to Work" device=desktop:
  panel:
    radio "All projects on build-box, now and later" group="which" id=all
    radio "Choose projects" group="which" selected
    section "build-box's projects" badge="3":
      checkbox "ATM · Agentic Task Manager · ~/agentic-task-manager" checked
      checkbox "FIG · Fig · ~/fig"
      checkbox "LAB · Experiments · ~/lab · already in Work" checked disabled
  footer:
    row justify=end:
      button "Cancel"
      button "Add 1 project" primary
annotation "One workspace entry that follows the machine: a project registered there later appears by itself" target="all" position=right
```

- The list is the machine's registered atm projects (`Call::Projects`), with their summaries.
- A machine with no atm projects says so: atm on that machine registers a project when it runs there
  (`atm db init`); the app doesn't create projects on another machine.

## 4. Removing

- **A remote project** is removed from a workspace as a local one is (workspaces design §5.1): it leaves this
  workspace only. Nothing on the machine changes.
- **A machine** is removed in the Workspaces screen's *Machines* list (§6): its entries leave every workspace, its
  pinned host key is forgotten, and its connection closes. The host program stays on the machine (a few MB in
  `~/.local/share/atm/corridor/`) and the dialog says how to delete it.

## 5. Remote projects at work

### 5.1 How they look

```wireframe {alt="A workspace with local and remote projects in the sidebar, one machine offline"}
window "atm, tab-focused, workspace Work" device=desktop:
  row:
    col 260:
      panel id=sidebar:
        button "New Tab" icon="plus"
        section "Pinned":
          list:
            item "ATM - Tasks"
            item "ATM @ build-box - Tasks"
            item "LAB @ home-server - Inbox"
        separator
        section "Open":
          list:
            item "ATM @ build-box - CR-12"
    col fill:
      header:
        row justify=between:
          text "LAB @ home-server - Inbox" bold
          text "home-server offline · retrying in 30 s" muted id=offline
      panel:
        text "The last answer, from 10:42, dimmed; actions disabled until it's back" muted
        row:
          button "Retry now" id=retry
annotation "A remote project carries its machine's name wherever a project's name shows" target="sidebar" position=right
annotation "Offline: the page keeps what it showed, read-only, and says since when" target="offline" position=bottom
```

- **Wherever a project's name shows** (tabs, the project chooser, All projects' cards, the Board's lanes, search
  results), a remote one reads `ATM @ build-box`, with the machine's icon. A local one has no mark.
- **Everything works as for a local project** ([atm over corridor](remote-bridge-design.md) §6): tasks, documents,
  reviews and their decisions, the inbox, live updates.
- **What doesn't:** *Show in Finder* and *Open in editor* become *Copy path on build-box*. A document link to a file
  outside the project doesn't open.

### 5.2 States

| corridor's state | What the user sees |
|---|---|
| Connecting, Installing | the project's pages show a quiet *Connecting to build-box…* line; the first connection's dialog shows progress (§3.3) |
| AwaitingApproval | a banner: *Approve the connection to home-server in your browser*, with the button |
| Connected | nothing extra |
| Reconnecting | *build-box offline · retrying in 30 s* in the page's header; the page keeps its last answer, dimmed and read-only; *Retry now* |
| Offline (the app stopped trying: no network) | the same, *waiting for the network* |
| Failed (a changed key, authentication) | the page says what happened and what to do, with *Retry*; it doesn't retry by itself |

- **The last answer is kept in memory only**, for the session: nothing from a remote machine is written to the local
  disk beyond the workspace entries.
- **A change in flight when the link drops** (a review decision, an inbox reply) reports that it may not have been
  made, and reloads before offering it again (atm over corridor §6.7).

### 5.3 Addresses

A remote project's pages are under `/projects/<id>@<machine>/…` (`/projects/1f3a9c2e@build-box/kanban`), so two
copies of one project stay apart and a link names where it is. The `@` and the machine's ID are the page's to read, as
the rest of the address (multi-project-api.md §2.7); `PAGE_PATH` and atm-api's `pages.rs` take the form. A link to a
machine that isn't listed opens a page saying so, with *Add a machine*.

### 5.4 Views across projects

The Projects overview, the Board, Agents, Progress, the timeline and search cover the workspace's local and remote
projects together: the app asks each machine's client and merges the answers. A machine that's offline leaves its
projects out of these views, with a line saying so (*home-server's 2 projects aren't shown: offline*).

## 6. The Workspaces screen's machines

The Workspaces screen (workspaces design §5.1) lists the machines under the workspaces:

```wireframe {alt="The Workspaces screen's Machines section: each machine with its route, state and projects"}
window "Workspaces" device=desktop:
  row:
    col 240:
      section "Workspaces":
        list:
          item "💼 Work · 5 projects" chevron
          item "🏠 Home · 2 projects" chevron
      section "Machines":
        list:
          item "build-box · ssh · connected" chevron
          item "home-server · tailscale · offline" chevron
        button "Add a machine" icon="plus"
    col fill:
      header:
        text "build-box" bold size=large
      section "Connection":
        text "SSH · me@build-box.lan · atm 0.48.0 · Linux arm64"
        row:
          button "Reconnect"
          button "Rename"
      section "In workspaces":
        list:
          item "Work: ATM, LAB"
          item "Home: all projects"
      section "Danger":
        button "Remove machine…" id=remove
annotation "Removes its projects from every workspace and forgets its host key; says how to delete atm's files on it" target="remove" position=right
```

## 7. The app underneath

- **atm-lib** reads and writes `machines.json` and the new workspace entries, with the checks of §2 (a machine's ID
  pattern, a host, user and port that `ssh` takes as separate arguments, never through a shell).
- **The app's commands** (I27, each on the user's action in the page): `list_machines`, `add_machine`, `rename_machine`,
  `remove_machine`, `machine_projects` (its project list), `add_remote_projects`; and the existing project commands
  answer for a remote project through its machine's client (ATM-859). The connection's state reaches the page as an
  event per machine.
- **The page** gets a project's machine and state from the workspace's listing, and draws §5's marks and states from
  them; nothing else in the page changes per project.

## 8. The webapp and the CLI

- **The webapp** (`atm serve`) shows its own machine's projects, as now. A workspace entry for a remote project is
  listed as *on build-box: open it in the app*, without its pages: the server doesn't connect to other machines.
- **The CLI: an `atm machine` group**, so machines are managed from a terminal as workspaces are (`atm workspace …`),
  through the same atm-lib calls as the app's commands:

  | Command | Does |
  |---|---|
  | `atm machine list [--json]` | the machines, each with its host, route and the workspaces that use it |
  | `atm machine add <host> [--user U] [--port P] [--name N]` | connects (the route found as in §3.2), asks to confirm an unknown host key's fingerprint on the terminal, sets atm up there if needed, and adds the machine |
  | `atm machine projects <machine> [--json]` | the machine's atm projects, over the connection |
  | `atm machine rename <machine> <name>`, `atm machine remove <machine>` | as in the Workspaces screen (§4, §6) |
  | `atm workspace add-project --machine <machine> (<project id> \| --all) [<workspace>]` | a remote project, or all of the machine's, in a workspace |

  `atm workspace projects` lists remote entries with their machine. Like `atm workspace create`, these are the
  user's to run: the skills don't pre-approve them, and an agent runs one only on the user's word. A check-mode
  approval prints its URL for the user to open.

## 9. Security

Corridor's rules (host keys, no stored credentials, fixed commands, checksums, frame limits) and atm over corridor's
(the handler does only what atm-lib's operations do, changes act as the SSH user, replies are data) hold. What this
design adds:

| Rule | How |
|---|---|
| Machines are added only by the user, in the app | `add_machine` runs on the user's action in the page (I27); nothing a remote sends adds a machine or a project |
| A host never reaches a shell | the machine's `host`, `user` and `port` are checked (a host-name or address pattern, a user-name pattern, a port number) and passed to `ssh` as separate arguments |
| Suggestions are data | the tailnet's machine names and `~/.ssh/config`'s aliases fill a list the user picks from; nothing in them runs |
| Nothing remote is kept on disk | the last answers are in memory for the session (§5.2); `machines.json` and the workspace entries hold names, IDs and paths only |
| A remote page can't reach the local machine | links in a remote document open inside that project only; *Show in Finder* and *Open in editor* aren't offered (§5.1) |
| The webapp gets no new entry point | it lists remote entries as text and connects nowhere (§8) |

**The entry for `docs/security-architecture.md`**, with the app's machine commands:

> **I-new: machines and remote projects.** The app keeps `machines.json` (no credentials, no host keys) and remote
> workspace entries, written only on the user's action in the page. Checks: a machine's host, user and port are
> validated and passed to `ssh` as separate arguments (unit tests of the command); no remote content is written to disk (a test that a
> session's cache is in memory only); remote document links stay in their project (a component test).

## 10. Open questions

1. **Where machines are managed:** in the Workspaces screen under the workspaces (proposed, §6), or in Settings?
2. **Offline pages:** keep the last answer in memory, dimmed and read-only (proposed, §5.2), or show nothing until the
   machine is back?
3. **The CLI:** the `atm machine` group and `atm workspace add-project --machine` (proposed, §8): in the same sprint
   as the app's screens, or after them?
4. **The webapp:** remote entries listed as *open it in the app* (proposed, §8), or hidden?
5. **Addresses:** `/projects/<id>@<machine>/…` (proposed, §5.3)?

## 11. Implementation tasks

For the sprint ATM Remote Projects, after atm over corridor's client (ATM-859):

1. **Machines and remote workspace entries in atm-lib:** `machines.json`, the two entry kinds, their checks, the
   schema, ADR-003's note; an older atm skipping the new entries, checked.
2. **The app's machine commands** (§7), I27's row, and project commands answering for remote projects; the
   connection state as events.
3. **The Add machine dialog:** host, user and port; finding the route; the suggestions from the tailnet and
   `~/.ssh/config` within their time limit; the first connection's steps (host key, approval, setting up) and the
   failures (§3.2, §3.3). Waits on corridor's `Target::host` (in corridor's task list).
4. **Choosing a machine's projects,** *All projects*, and *From another machine…* and the machine list in *Add
   project…* (§3.1, §3.4).
5. **Remote projects in the shell:** the `@ machine` marks, the states and the offline page (§5.1, §5.2), *Copy path*.
6. **Addresses** `/projects/<id>@<machine>/…` in the page and atm-api's `pages.rs` (§5.3).
7. **Views across projects** merging local and remote answers, and the offline line (§5.4).
8. **The Workspaces screen's machines** (§6), and removing a machine (§4).
9. **The webapp** listing remote entries (§8).
10. **The CLI:** the `atm machine` group, `atm workspace add-project --machine`, remote entries in `atm workspace
    projects`, and `docs/agent/` saying they are the user's to run (§8).
11. **Security:** the entry in `docs/security-architecture.md` (§9) and its checks.
