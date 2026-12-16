# Remote projects in the app (ATM-822)

**Status:** accepted; updated for [remote access](remote-access-design.md) (ATM-973, ATM-1031). §10 records the decisions, §11 the
implementation tasks. The connection itself is settled in [remote access](remote-access-design.md): corridor carries the page's REST requests to
`atm service` on the machine, through a Unix socket it serves (its §5.3 shows adding a machine, listing and choosing
projects and working on them, step by step), on corridor's own
[design](https://github.com/solo-swe/corridor/blob/main/docs/design.md). [atm over corridor](remote-bridge-design.md)
is replaced in part by it. This document is what the user sees and
what atm keeps: machines, remote projects in workspaces, the screens, the states, and the security entry.

## 1. In short

- **A machine** is another computer the app reaches over corridor, given by its host, user and port: plain SSH or a
  Tailscale SSH machine alike. atm runs there (`atm service`) for its projects to be reached. The app keeps a list of them.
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
    { "id": "home-server", "name": "Home server", "host": "home-server", "user": "me", "route": "ssh", "added_at": "…" }
  ]
}
```

- `id` is the machine's name in atm (letters, digits, `-`, at most 32), unique, chosen when it's added (from the host
  name) and never reused while the machine is listed. It appears in addresses (§5.3).
- `host`, `user` and `port` are what the user typed (§3.2): `user` and `port` only when given, else `ssh`'s own
  defaults and `~/.ssh/config` apply.
- `route` is how the machine is reached: `ssh`, corridor's only one today (a tailnet machine is reached by its name
  like any host, §3.2). It is kept so a later route (a phone's in-process SSH client) can be told apart.
- **No credentials and no host keys here.** Keys stay with `ssh` and the agent; pinned host keys are in corridor's
  known-hosts file, in the same state folder (`corridor/known_hosts`).

### 2.2 Remote projects in a workspace

A workspace's file ([ADR-003](adr/ADR-003-workspaces.md), the format in multi-project-api.md §5.1) gains a key of its
own beside `projects`, `machines`: a group per machine, in the order the workspace shows them, each listing that
machine's projects in the workspace (Hakan, ATM-1034: kept by machine, so the sidebar and the Workspaces screen can
show them grouped, §3.1). An entry is one of two kinds:

```json
{
  "version": 1,
  "projects": [ { "id": "c0ffee12", "name": "CompMD", "path": "/Users/me/workplace/compmd", "added_at": "…" } ],
  "machines": [
    { "machine": "build-box", "projects": [
      { "workspace": "default", "id": "1f3a9c2e", "name": "Agentic Task Manager", "path": "/home/me/agentic-task-manager", "added_at": "…" },
      { "workspace": "work", "all": true, "added_at": "…" }
    ] }
  ]
}
```

- **Why a key of its own, not entries of `projects`:** atm 0.49 and older refuse a workspace file whose `projects`
  has an entry without a `path` (its next change sets the file aside and empties the workspace), and prune a `path`
  that isn't a folder on this machine. A key they don't know they keep as it is, so the file stays one they can use.
- **The order:** local projects first, in theirs, then each machine's group, in the groups' order; no order across
  local and remote projects is kept. The sidebar shows each machine's projects under a header with its name and its
  system's icon (small and muted, as herdr's: macOS an apple, Windows four panes, Linux a terminal, a server until it
  said; the system is the one corridor's host information gave when it last connected, kept on the machine as `os`),
  and a project moves only within its group: a remote one among the projects of its machine's workspace, the entries
  kept in order here; the projects of an *all* entry follow the machine's own order and don't move (ATM-1092).
- **The server's workspace** (`workspace`, `default` when not given; [remote access](remote-access-design.md) Appendix A.3): the machine's own
  workspace the project is listed in, so its requests go to that workspace's routes
  (`api/v2/workspaces/<workspace>/projects/<id>/…`). *All* follows that one workspace of the machine.
- **One project** is keyed by its machine and its `path` there, as a local one is by its path. `id` and `name` are
  copied from the remote's answer and kept up to date, as for local projects.
- **All of a machine's projects** is one entry: the workspace shows whatever that machine lists, now and later. A
  project the user also added by itself is listed once.
- **Read leniently:** a group without a machine ID, or an entry that is neither kind (a newer atm's), isn't shown and
  stays in the file as it was until its list changes. Removing a machine takes its group out of every workspace
  first (§4). The schema is `crates/atm-common/schema/machines.schema.json`; ADR-003 has a note.

### 2.3 The same project in two places

A project cloned on the laptop and on the build box has the same `meta.id` in both. They are **two projects** in atm:
different working copies, different claims, different agents. A remote project's identity is its machine plus its
ID, so both can be in one workspace, each marked with where it is (§5.1).

## 3. Adding a machine and its projects

### 3.1 Where it starts

Machines live on the **Workspaces screen** ([workspaces design](workspaces-sidebar-design.md) §5.1), in the app only:
a *Machines* section under the workspaces in its left column lists each machine with its state, and its *Add a
machine* button opens the Add machine dialog (§3.2). Selecting a machine shows its details (§6). A workspace's
*Projects* list shows its remote projects grouped by machine, after its local ones:

```wireframe {alt="The Workspaces screen with the Machines section under the workspaces, and a workspace whose projects are grouped by machine"}
window "Workspaces" device=desktop:
  row:
    col 240:
      section "Workspaces":
        list:
          item "💼 Work · 5 projects · active" chevron
          item "🏠 Home · 2 projects" chevron
        button "New workspace" icon="plus"
      section "Machines" id=machines:
        list:
          item "build-box · connected" chevron
          item "home-server · offline" chevron
        button "Add a machine" icon="plus" id=addmachine
    col fill:
      header:
        row justify=between:
          text "💼 Work" bold size=large
          button "Make active" disabled
      section "Projects" badge="5":
        list:
          item "ATM · Agentic Task Manager · ~/workplace/agentic-task-manager"
          item "CMD · CompMD · ~/workplace/compmd"
        section "On build-box" id=group:
          list:
            item "ATM · Agentic Task Manager · /home/me/agentic-task-manager"
            item "LAB · Lab · /home/me/lab"
        section "On home-server · offline":
          list:
            item "All projects of its default workspace"
        row:
          button "Add project…" primary id=add
          button "Remove missing projects"
annotation "Each machine you added, with its state; select one for its details (§6)" target="machines" position=right
annotation "Opens the Add machine dialog (§3.2)" target="addmachine" position=right
annotation "A machine's projects in this workspace, together: the workspace file keeps them by machine (§2.2)" target="group" position=left
annotation "A project atm knows, a folder, or from another machine (below)" target="add" position=right
```

The workspace's *Add project…* popover (workspaces design §5.1) gets a third way in, for adding a machine's projects
from where they will be shown:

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

Machines already added are listed under it: picking one goes straight to choosing its projects (§3.4). *From another
machine…* opens the same Add machine dialog as the Workspaces screen's *Add a machine*, and once the machine answers,
goes on to choosing its projects for this workspace.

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
- **One route.** corridor reaches every machine through the system's `ssh`: a tailnet machine (Tailscale SSH, or
  its own `sshd`) is a host like any other, at its MagicDNS name, and check mode's approval reaches the app as
  corridor's `AwaitingApproval` ([remote access](remote-access-design.md) Appendix A.2). Nothing to choose.
- **Suggestions are a convenience, not a step.** Under the host field: the tailnet's online machines (one local call to
  `tailscaled`, `tailscale status --json`) and the `Host` aliases in `~/.ssh/config` (a file read). Each source is
  asked once when the dialog opens, with a short time limit (about 300 ms); a source that's missing, slow or fails is
  left out without a word, and the field works the same. **As built (ATM-1037):** the `~/.ssh/config` aliases only
  (the app's `machine_suggestions`: `Host` lines, patterns left out, hosts already added left out). The tailnet's
  machines would need atm to run `tailscale`, outside what I24 lets atm start, so they wait on that decision; a
  tailnet machine is typed by its MagicDNS name meanwhile.
- **The machine's name in atm** defaults to the host's short name, editable after it connects.
- **The machine must run atm**: `atm service`, which starts at login there (ATM-1046). The first connection asks it
  `__atm/whoami` through corridor, and nothing is saved until it answers.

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
  section "Installing corridor on build-box":
    progress value=1 max=2 label="Uploading corridor's bridge (1 of 2 MB)"
    text "Once per corridor version. It runs only while the app is connected, and reaches atm there." muted size=small
annotation "Shown only for the SSH route; a host already in ~/.ssh/known_hosts connects with no question" target="fp" position=right
annotation "Opens the URL in the browser; the dialog goes on by itself once approved" target="approve" position=right
```

Each failure stops here with what to do: *a changed host key* (what to check, and that atm won't connect until the old
key is removed), *authentication failed* (set up a key; the public key to copy), *no build for this machine*
(its OS and CPU: corridor's bridge is for Linux and macOS), *atm isn't running on build-box* (corridor's
`EndpointUnavailable`: run `atm service start` there, or install it at login), *atm on build-box is too old or too new*
(corridor's version check, naming the side to update), *couldn't reach it* (retry). atm-lib names each of these as a
connection state of its own (`host_key_changed`, `auth_failed`, `unsupported_platform`, `install_failed`,
`endpoint_unavailable`, `version_mismatch`), with words saying what to do (ATM-1037). Until ATM-1042 lists the
machines there, the Workspaces screen has a *Machines* heading with only *Add a machine* under it.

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
    text "Don't see your project? Run atm db migrate once in its folder on build-box." muted size=small id=hint
  footer:
    row justify=end:
      button "Cancel"
      button "Add 1 project" primary
annotation "One workspace entry that follows the machine: a project registered there later appears by itself" target="all" position=right
annotation "Always shown, with a tooltip saying why: atm lists only the projects it has met on that machine" target="hint" position=right
```

- The list is the machine's workspaces (`api/v2/workspaces`), each with its projects and their summaries
  (`api/v2/workspaces/<w>/projects`), asked through corridor; a project in several of them is listed under each.
- **A project that isn't listed** (Hakan, CR-382): atm on the machine lists only the projects it has met there, in a
  workspace of its own. One it never ran in (a clone nobody ran atm in yet) is missing until `atm db migrate` runs once
  in its folder there (`atm db init` for a folder with no tasks yet). So the dialog always ends with that line,
  *Don't see your project? Run `atm db migrate` once in its folder on build-box.*, with a tooltip saying why, and a
  machine with no atm projects says the same in place of the list. The app doesn't create projects on another machine.
- **The same words in the README and Help:** the README's remote projects section and the Help page's say it in the
  same terms ([ATM-1038](#task=ATM-1038), which builds this dialog).
- **As built (ATM-1038):** the step is the Add machine dialog's last (`machines/MachineProjects.svelte`, its rules in
  `machine-projects.ts`), from the app's `machine_projects` and `add_remote_projects`. *All* is a checkbox per
  workspace of the machine rather than one radio, since a machine may have several: checked, it checks that
  workspace's projects with it and adds the workspace whole (one entry that follows it); a workspace already listed
  whole here shows checked and disabled. With one workspace there, its name isn't shown and the checkbox reads *All
  projects on build-box, now and later*. *From another machine…* opens the Add machine dialog for the workspace
  (`machines/target.svelte.ts`), which goes on to this step once the machine is added; a machine added before opens
  the dialog at this step. Adding reloads the workspaces and closes the dialog.

## 4. Removing

- **A remote project** is removed from a workspace as a local one is (workspaces design §5.1): it leaves this
  workspace only. Nothing on the machine changes.
- **A machine** is removed in the Workspaces screen's *Machines* list (§6), at once, with no warning to confirm
  (Hakan, CR-382): its entries leave this app's workspaces, its pinned host key is forgotten, and its connection
  closes. Nothing on the machine changes (atm, its projects and corridor's bridge there stay as they were), so adding
  it back is the same one step as before. The Help page says where corridor's bridge is on a machine, for whoever
  wants it gone.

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
- **Everything works as for a local project** ([remote access](remote-access-design.md) §5.3): tasks, documents, reviews and their decisions, the
  inbox, each through the same REST route as on the machine itself; its changes pushed by atm there as a local
  project's are (ATM-1048), and read again with `ETag`s. It polls only while the machine can't be reached.
- **What doesn't:** *Show in Finder* and *Open in editor* become *Copy path on build-box*. A document link to a file
  outside the project doesn't open.
- **As built (ATM-1039):** in the app, the workspace's remote entries become projects of the page
  (`lib/remote-projects.ts`), after its own: each machine's workspace read once through `remote_request`
  (`api/v2/workspaces/<w>/projects`, with its `ETag`; a machine that doesn't answer within 3 s, or can't be read,
  shows its last answer, else the projects the workspace names), only the ones it names (all of a workspace's for an
  `all` entry), one the machine no longer lists shown as missing. Each is `<id>@<machine>` in the page, named
  `<name> @ <machine>` (a tab's scope keeps the mark whole, cutting the name before it), with no logo. The page's
  transport (`api/http.ts`'s `browserFetch`) sends a remote project's routes, v1, v2 and `p/<id>/…`, to its machine
  (`api/remote.ts`) on its own workspace's v2 routes; its changes come through `subscribe_remote`, its live reviews'
  working copy too. The browser's server reaches no machine: there they stay a list (ATM-1043). The dashboard has no
  *Show in Finder* or *Open in editor*: a remote project's right-click offers *Copy path on build-box* in place of the
  workspace items (adding, moving and removing a remote entry are ATM-1042's).

### 5.2 States

| corridor's state | What the user sees |
|---|---|
| Connecting, Installing | the project's pages show a quiet *Connecting to build-box…* line; the first connection's dialog shows progress (§3.3) |
| AwaitingApproval | a banner: *Approve the connection to home-server in your browser*, with the button |
| Connected | nothing extra |
| Reconnecting | *build-box offline · retrying in 30 s* in the page's header; the page keeps its last answer, dimmed and read-only; *Retry now* |
| Offline (the app stopped trying: no network) | the same, *waiting for the network* |
| EndpointUnavailable (atm isn't running there) | *atm isn't running on build-box: run atm service start there (atm service install starts it at every login)*, with *Retry* |
| VersionMismatch | *atm on build-box is older (or newer) than this app's*, naming the side to update |
| Failed (a changed key, authentication) | the page says what happened and what to do, with *Retry*; it doesn't retry by itself |

- **Changes are pushed while Connected** (ATM-1048): the page's subscription to the project on the machine tells it
  of each change, and it reads again. In any other state it polls, and once Connected again corridor subscribes again
  and the page reads once (changes made meanwhile may not have been told).
- **The last answer is kept in memory only**, for the session: nothing from a remote machine is written to the local
  disk beyond the workspace entries.
- **A change in flight when the link drops** (a review decision, an inbox reply) reports that it may not have been
  made, and reloads before offering it again (corridor never resends a call after a drop).
- **As built (ATM-1039):** the page watches the connection of each machine the workspace's remote entries are on
  (`subscribe_machine`, `machines/links.svelte.ts`) and shows atm-lib's words for its state over a remote project's
  page (`machines/RemoteStatus.svelte`, the rules in `lib/machine-link.ts`): a quiet line while connecting or
  installing; the approval banner with *Open approval page*; while reconnecting or offline, the words, *Showing what
  it last answered, at 10:42, read-only*, and *Retry now*; any stopped state (not running there, the versions, a host
  key, the login, unsupported, a failure), its words and *Retry*. Not connected, the page under it is dimmed and reads
  again on the auto-refresh interval. *Retry now* is the app's `retry_machine` (atm-lib's `Machines::retry`: the
  connection dropped and opened again), after which the page watches the new one and reads once. A write while the
  machine isn't connected is refused before it leaves (*nothing was changed*); one whose connection dropped before
  its answer says it may not have been made and reloads the page. The list kept for the app's next start keeps the
  workspace's remote entries with it, so an unchanged answer still lists them; nothing read from the machine is kept
  on disk. The all-projects strip draws the projects that answered, one that can't be read now left out.

### 5.3 Addresses

A remote project's pages are under `/projects/<id>@<machine>/…` (`/projects/1f3a9c2e@build-box/kanban`), so two
copies of one project stay apart and a link names where it is. The `@` and the machine's ID are the page's to read, as
the rest of the address (multi-project-api.md §2.7); `PAGE_PATH` and atm-api's `pages.rs` take the form. A link to a
machine that isn't listed opens a page saying so, with *Add a machine*.

**As built (ATM-1040):** the `@` is written as it is, and `%40` is read too. The server's pages, the page's
`PAGE_PATH` and the app's `atm://` links take `@` only in this form, the machine's ID as atm takes one. The app's link
check, used by `open_window` and the saved tabs, refused any `@` before, so a remote project's page couldn't open in a
new window or come back with its tab. A project the workspace doesn't list (`UnknownProjectNote`) gets one of three
pages: on a machine the app doesn't list, *No machine “…”* with *Add a machine…*; on one it lists, *No project “…” on
<machine>* with *Configure Workspaces…*; in the browser, that projects on other machines open in the app.

### 5.4 Views across projects

The Projects overview, the Board, Agents, Progress, the timeline and search cover the workspace's local and remote
projects together: the app asks each machine's client and merges the answers. A machine that's offline leaves its
projects out of these views, with a line saying so (*home-server's 2 projects aren't shown: offline*).

**As built (ATM-1041):** the views across projects take the page's projects but those on a machine whose connection
isn't up (`dashboard.present`; `absentMachines` in `remote-projects.ts`, the rule a remote page dims by). A machine
still connecting is *connecting*, one retrying or offline *offline*, one stopped (atm not running there, a changed host
key, a failure) *not connected*. A machine the page hasn't been told about yet counts as up. Each one left out has its
line on the Projects overview, and the page doesn't ask it for its projects' tasks. Once it connects again, the
overview reads the project list and their tasks again, as a poll would. The Overview, the Omniboard, the Task List,
Agents and Progress are made from those projects' own routes, which already reach the machine. Search and All
projects' timeline are answered by this server for its own projects only, so `remote-views.ts` also asks each
machine's workspace (`api/v2/workspaces/<w>/search`, `…/timeline`) through its connection. It keeps the projects the
page lists, under their page IDs, and names the timeline's lanes with the machine. A machine that doesn't answer adds
nothing. The timeline is then read whole each time, as the machines' answers share no tag with this server's.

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
          item "home-server · ssh · offline" chevron
        button "Add a machine" icon="plus"
    col fill:
      header:
        text "build-box" bold size=large
      section "Connection":
        text "SSH · me@build-box.lan · atm 0.48.0 · Linux arm64"
        row:
          button "Reconnect"
          button "Rename"
          button "Remove machine" id=remove
      section "In workspaces":
        list:
          item "Work: ATM, LAB"
          item "Home: all projects"
annotation "Removes it and its projects from this app's workspaces at once; nothing on build-box changes, and adding it back is one step" target="remove" position=right
```

- **As built (ATM-1042):** a machine is selected at `/workspaces?machine=<id>`, in place of a workspace. The screen
  watches each listed machine's connection while it shows (`subscribe_machine`), so a row says its state; `list_machines`
  also answers the workspaces using each (atm-lib's `Machines::uses`, from the workspaces' files), and the version and
  platform are asked of a connected machine's whoami through `remote_request` (whoami now says `os` and `arch`).
  *Reconnect* is *Retry now*'s `retry_machine`. *Remove machine* removes it at once and says what it did on the
  screen. Its pinned host key is not forgotten yet: corridor 0.4 keeps its known hosts only added to (its design
  §4.2), with no call to remove one.

## 7. The app underneath

- **atm-lib** reads and writes `machines.json` and the new workspace entries, with the checks of §2 (a machine's ID
  pattern, a host, user and port that `ssh` takes as separate arguments, never through a shell).
- **The app's commands** (I27, each on the user's action in the page): `list_machines`, `add_machine`, `rename_machine`,
  `remove_machine`, `machine_projects` (its project list), `add_remote_projects`; and `remote_request`, through which the
  page's REST client sends a remote project's requests to its machine (ATM-1035). The connection's state reaches the page as an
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
  | `atm workspace add-project --machine <machine> (<project id> \| --all) [--server-workspace W] [<workspace>]` | a remote project, or all of the machine's (in its workspace `W`, `default` when not given), in a workspace |

  `atm workspace projects` lists remote entries with their machine. Like `atm workspace create`, these are the
  user's to run: the skills don't pre-approve them, and an agent runs one only on the user's word. A check-mode
  approval prints its URL for the user to open.
- **As built (ATM-1044):** as the table, on SSH only (corridor's route; the Tailscale route is CR-391's question). The
  connection's states are printed on stderr as they change, each once, so stdout holds only the result (`--json`
  prints no states). The host key question is asked on stderr and read from the terminal: atm's input not a terminal,
  the answer is no and nothing is added. `atm machine projects` marks what the workspace given with `--workspace`
  (`default` when not given) lists already, and a project whose folder is gone there. `add-project --machine M --all`
  needs no connection; one project is read through it, for its name and folder. `atm machine list` shows each
  machine's address (`me@host:port`) and, per workspace, which of its projects are listed. `atm workspace projects
  --json` gains `remote`, the workspace's remote entries as the app's `list_machines` gives them.

## 9. Security

Corridor's rules (host keys, no stored credentials, fixed commands, checksums, frame limits) and [remote access](remote-access-design.md)'s
(I39: the socket's handler passes each call to the REST router and nothing else, as the machine's user; replies are
data) hold. What this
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

**As built (ATM-1045):** the entry is `docs/security-architecture.md`'s I40 (I37 and I38 are [remote access](remote-access-design.md)'s).
It says what the workspace entries hold (a project's ID, name and folder there, as the machine answered them when the
user chose it), that the one destination `ssh` is given is `user@host` with no port and no option, and that what the
page keeps of the user's own choices (filters, files ticked as viewed, tabs) is kept as for a local project. Its
checks are unit tests: the in-memory rule is `state.test.ts`'s (what is kept for the next start holds none of a
machine's answer), and a link staying in its project is `api-remote.test.ts`'s and `documents.test.ts`'s.

## 10. Decisions

1. **Machines are managed** in the Workspaces screen, under the workspaces (§6).
2. **Offline pages** keep their last answer in memory, dimmed and read-only (§5.2).
3. **The CLI** gets the `atm machine` group and `atm workspace add-project --machine`, in the same sprint as the
   app's screens (§8).
4. **The webapp** lists remote entries as *open it in the app* (§8).
5. **Addresses** are `/projects/<id>@<machine>/…` (§5.3).

## 11. Implementation tasks

Replaced by [remote access](remote-access-design.md) §9 (the earlier ATM-867 to ATM-877 were skipped). This design's parts are:

| Task | What | Here |
|---|---|---|
| [ATM-1034](#task=ATM-1034) | machines and remote workspace entries in atm-lib | §2, §7 |
| [ATM-1036](#task=ATM-1036) | the app's machine commands | §7 |
| [ATM-1037](#task=ATM-1037) | the Add machine dialog | §3.2, §3.3 |
| [ATM-1038](#task=ATM-1038) | choosing a machine's projects, by its workspaces | §3.1, §3.4 |
| [ATM-1039](#task=ATM-1039) | remote projects in the shell: marks, states, the offline page | §5.1, §5.2 |
| [ATM-1040](#task=ATM-1040) | addresses `/projects/<id>@<machine>/…` | §5.3 |
| [ATM-1041](#task=ATM-1041) | views across projects with remote ones | §5.4 |
| [ATM-1042](#task=ATM-1042) | the Workspaces screen's machines, and removing one | §4, §6 |
| [ATM-1043](#task=ATM-1043) | the webapp lists remote entries | §8 |
| [ATM-1044](#task=ATM-1044) | the `atm machine` commands | §8 |
| [ATM-1045](#task=ATM-1045) | security: machines and remote projects | §9 |
