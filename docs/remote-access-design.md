# Remote access, both ways (ATM-973)

**Status:** draft, for review with Hakan. Nothing remote is built before it is approved. The decisions it needs are
in [Open issues](#7-open-issues), the build tasks in [Implementation plan](#9-implementation-plan).

## 1. Introduction

atm shows its pages for projects whose files are on the machine it runs on. This design is about reaching a project
whose files are on **another** machine, in two directions:

- **Direction 1, a remote project in my app:** the atm app on my laptop shows a project that lives on a build box,
  through corridor, our SSH library (already published).
- **Direction 2, a remote atm in my browser:** `atm service` runs on one machine, and a browser on another machine
  (on the LAN, a tailnet or a VPN) opens it (ATM-IN-50).

It covers what each direction needs, how it stays safe, what it shares with the other, and the order to build it in.
Terms used throughout:

| Term | Meaning |
|---|---|
| **Machine A** | the machine where the project's files are and atm runs |
| **Machine B** | the machine the user sits at |
| **Loopback** | `127.0.0.1` and `[::1]`: reachable only from the same machine |
| **Tunnel** | something that already authenticates and encrypts, carrying B's connection to A's loopback: here `ssh -L` |
| **corridor** | our Rust library that runs an app's protocol over SSH to an endpoint on a remote machine (0.4.0 on crates.io) |
| **Endpoint** | where corridor's bridge, on machine A, hands over the connection: here, a Unix socket that `atm service` serves |

## 2. Executive summary

We propose two things:

1. **Secure remote access to the dashboard:** a browser on another machine opens `atm service` through an SSH tunnel,
   explained in the README, while the server stays on loopback.
2. **Remote projects through corridor:** users add a project from a development server to their local atm app, over
   their own SSH login.

Both reuse connections that already prove who is calling and encrypt the traffic, so atm opens no port to the
network, every change is still made by a known person, and atm builds no login or encryption of its own. A read-only
network listener and sign-in come later, as separate steps.

## 3. Problem statement

The user works across machines: a laptop, a build box, a Mac mini reached over the tailnet. Agents run where the
code is, but atm's pages are only on that machine:

- **From another machine there is no way to see a project's tasks, reviews or documents** without logging in to the
  machine and running a browser there.
- **Opening the server to the network isn't a fix:** its security rests on being unreachable (Appendix A.1). A reachable port
  exposes every registered project, and every write acts as the machine's user, decisions on reviews included.
- **Other people can't be given access** at all: atm has no notion of a person other than the machine's git user.

The goal: atm's pages for a remote project, from the app or a browser, **without weakening what keeps it safe
today**: only a person decides a review (I23), nothing outside the machine reaches the server unless the user says so,
and task and review text stay data.

## 4. Context

- **atm service is safe today only because it listens on this machine alone.** Its other defenses stop other
  websites, not a caller who can load the page, and every write acts as the machine's user (Appendix A.1).
- **corridor 0.4.0 is published**, and owns the program on the remote machine: an app writes only its protocol and
  what answers at its endpoint there. Remote machines are Linux and macOS for now (Appendix A.2).
- **Two earlier designs** ([atm over corridor](remote-bridge-design.md), [remote projects](remote-projects-design.md))
  change with this one (Appendix A.3).

## 5. Proposal

### 5.1 What we propose

1. **Secure remote access to the dashboard through SSH tunnels**, explained in the README (`ssh -L`; atm accepts the
   forwarded port).
2. **Remote projects through corridor.** The atm app on the laptop adds a project from a development server and shows
   it like a local one. corridor carries the app's REST requests over the user's SSH login to `atm service` on the
   server, which answers them with its own REST routes.

Neither opens a port to the network or adds a login of atm's own. The later steps (a read-only network listener,
then sign-in) are not proposed now: Appendix B keeps their design.

### 5.2 What is new

One lane per part of the proposal, from the **laptop**, where the user sits, to the **development server**, where the
project's files are and `atm service` runs; both end in the same REST routes. New pieces are green, changed ones
yellow; the rest exists today.

```mermaid
flowchart TB
  subgraph Corridor["2. Remote projects through corridor"]
    direction TB
    Page["atm app: dashboard page<br/>REST client for remote projects<br/>(laptop)"] -- "REST request" --> Command["atm app: command<br/>remote_request<br/>(laptop)"]
    Command --> Client["corridor client<br/>AtmProtocol, one per server<br/>(laptop)"]
    Client -- "SSH exec channel" --> Sshd2["sshd or Tailscale SSH<br/>(server)"]
    Sshd2 --> Bridge["corridor-bridge<br/>corridor installs it<br/>(server)"]
    Bridge -- "Unix socket" --> Socket["atm service: corridor.sock<br/>handler: call to request<br/>(server)"]
  end
  subgraph Tunnel["1. Dashboard through an SSH tunnel"]
    direction TB
    Browser["Browser<br/>(laptop)"] -- "http://localhost:8765" --> SshL["ssh -L<br/>(laptop, the user's own)"]
    SshL -- "SSH, forwarded port" --> Sshd1["sshd or Tailscale SSH<br/>(server)"]
    Sshd1 -- "127.0.0.1:port" --> Http["atm service: HTTP listener<br/>Host check: loopback on any port<br/>(server)"]
  end
  subgraph Shared["Shared by both, unchanged (server)"]
    direction LR
    Router["atm service: REST router<br/>the routes and their checks"] --> Lib["atm-lib"] --> Files["Project files, git"]
  end
  Tunnel -- "the request" --> Shared
  Corridor -- "the request, in-process" --> Shared
  classDef new fill:#d9f2d9,stroke:#2e7d32
  classDef changed fill:#fff4cc,stroke:#b38f00
  class Command,Client,Bridge,Socket new
  class Page,Http changed
```

| Piece | New or changed | What it does |
|---|---|---|
| HTTP listener's `Host` check | changed | accepts `localhost` and `127.0.0.1` on any port, so a tunnel's forwarded port works (I10) |
| `atm service status`, the README | changed | print the `ssh -L` line for the running port; the guide |
| `AtmProtocol` | new | corridor's protocol type: one call, an HTTP request in, its response out |
| `corridor.sock` and its handler | new, in `atm service` | receives each call from corridor's bridge and hands it to the REST router in-process |
| `corridor-bridge` | new on the server, corridor's own | corridor installs, versions and starts it over SSH; atm writes none of it |
| `corridor::Client`, the `remote_request` command | new: the clients in atm-lib (`remote`, ATM-1035), the command, the state events (`subscribe_machine`) and the pushed changes (`subscribe_remote`, ATM-1048) in the app | one connection per server, opened on first use and kept, where the app and the CLI both reach it; sends a remote project's REST requests through it. corridor's route through the system's `ssh` takes a port only in its destination (corridor 1.0), so a machine on another port is given to it as an ssh URI, `ssh://user@host:2222` (ATM-1069; before, atm refused the port rather than drop it) |
| Dashboard page | changed | for a remote project, its REST client (the one it uses with `atm serve`) sends through the app command instead of `fetch` |
| REST router, atm-lib | unchanged | answer every request, local, tunneled or carried by corridor, with the same code |

### 5.3 How remote projects work

What the user sees is [remote projects](remote-projects-design.md)' screens (§3 to §6): *Add project…* gains *From
another machine…*, a machine is added once, its projects are picked into a workspace, and they then work like local
ones, marked `ATM @ build-box`. Below is what happens underneath, for each step.

**What the laptop keeps, what the server keeps.** The laptop's atm keeps the list of machines (`machines.json`, no
credentials) and, in its workspaces, entries naming a machine and one of its projects. The server keeps everything
else: its projects, their tasks, reviews and inbox, and its own workspaces. Nothing from the server is written to the
laptop's disk; every page of a remote project is a REST request to the server, carried by corridor.

In the diagrams, *corridor* is the client in the app and the bridge on the server together, and *atm on the server*
is `atm service`'s socket and its handler (§5.4), which hands each request to the server's REST routes.

**1. Adding a machine.** The user types a host (and optionally a user and port) in the *Add a machine* dialog. The
first connection installs corridor's bridge and pins the host key; the machine is saved only once it answers.

```mermaid
sequenceDiagram
  actor User
  participant Page as Dashboard page (app)
  participant App as atm app (commands, atm-lib)
  participant Corridor as corridor
  participant Server as atm on the server
  User->>Page: Add project, From another machine, host build-box.lan
  Page->>App: add_machine(host, user, port)
  App->>App: check host, user and port (never a shell, never an option)
  App->>Corridor: connect(build-box.lan)
  alt a host key not seen before
    Corridor-->>Page: the fingerprint to confirm
    User->>Page: Trust and connect
  end
  opt first time on this machine
    Corridor-->>Page: Installing corridor-bridge, with progress
  end
  Corridor->>Server: HELLO, versions checked both ways
  Corridor->>Server: GET __atm/whoami
  Server-->>Corridor: atm 0.51.0, Linux arm64
  App->>App: write machines.json (id build-box, host, user, port, route)
  App-->>Page: added, connected
```

A failure stops the dialog with what to do: a changed host key, authentication failed, no corridor build for that
machine, atm not running there (5 below), or a version mismatch naming which side to update.

**2. Listing the machine's workspaces and projects.** The picker shows the server's projects grouped by the server's
own workspaces. Both are plain REST reads, the same ones the server's own page makes.

```mermaid
sequenceDiagram
  participant Page as Dashboard page (app)
  participant App as atm app
  participant Corridor as corridor
  participant Server as atm on the server
  participant Router as REST router (server)
  Page->>App: machine_projects(build-box)
  App->>Corridor: call Http GET api/v2/workspaces
  Corridor->>Server: the call
  Server->>Router: GET api/v2/workspaces
  Router-->>Page: the server's workspaces: default, Work, Lab
  loop each workspace
    App->>Corridor: call Http GET api/v2/workspaces/(w)/projects
    Corridor->>Router: via atm on the server
    Router-->>App: its projects with their summaries (key, name, path, counts)
  end
  App->>App: mark the ones already in the laptop's workspace
  App-->>Page: the picker: projects by the server's workspace
```

**3. Choosing and adding projects.** Adding is a change on the laptop only: a workspace entry naming the machine,
the server's workspace and the project. Nothing on the server changes.

```mermaid
sequenceDiagram
  actor User
  participant Page as Dashboard page (app)
  participant App as atm app (atm-lib)
  User->>Page: tick ATM and FIG (or All projects on build-box), Add 2 projects
  Page->>App: add_remote_projects(workspace Work, build-box, [ATM, FIG])
  App->>App: write Work's entries in the laptop's state folder
  Note over App: machine build-box, server workspace default, project id 1f3a9c2e, path ~/agentic-task-manager
  App-->>Page: Work's projects, now with ATM @ build-box and FIG @ build-box
```

An *All projects on build-box* entry stores the machine (and the server's workspace) only: each time the workspace
opens, the app lists that workspace's projects on the server again, as in 2.

**4. Working on a remote project's tasks.** The project's pages are at `/projects/1f3a9c2e@build-box/…`. The page
asks what it asks `atm serve`; the only difference is that its REST client sends through the app's
`remote_request` instead of `fetch`. It is told of each change as a local project's page is: the app's
`subscribe_remote` opens a corridor subscription to the project on the server, whose `atm service` sends an event per
change atm-lib reports (ATM-1048), and the page asks again with its `ETag`s. While the connection is down it polls,
and after a reconnect corridor opens the subscription again and the page reads once.

```mermaid
sequenceDiagram
  participant Page as Dashboard page (app)
  participant App as remote_request (app)
  participant Corridor as corridor
  participant Server as atm on the server
  participant Router as REST router (server)
  Page->>App: build-box: GET api/v2/workspaces/default/projects/1f3a9c2e/tasks
  App->>Corridor: call Http with If-None-Match "e1"
  Corridor->>Server: the call, over SSH
  Server->>Router: the request, as the server's user
  alt unchanged since "e1"
    Router-->>Page: 304 Not Modified (the page keeps what it shows)
  else changed
    Router-->>Page: 200, the tasks with what atm derives, ETag "e2"
  end
  Note over Page: a task's details, a document, a review: the same, each its own route
```

```mermaid
sequenceDiagram
  participant Page as Dashboard page (app)
  participant App as subscribe_remote (app)
  participant Corridor as corridor
  participant Server as atm service on the server
  participant Lib as atm-lib (server)
  Page->>App: build-box: watch project 1f3a9c2e of default
  App->>Corridor: subscribe Project default 1f3a9c2e
  Corridor->>Server: the subscription, over SSH
  Server->>Lib: subscribe to the project (only what its page shows)
  Lib-->>Server: a task changed
  Server-->>Corridor: Event Changed
  Corridor-->>Page: changed: read again
  Page->>App: remote_request GET …/tasks with If-None-Match "e2"
  Note over Corridor,Page: after a reconnect corridor subscribes again and says Resubscribed: the page reads once
```

**5. Approving a review on a remote project.** A write goes the same way, and the server's routes decide as they do
for its own page: who may decide, whether it is still open. The decision is the server's user's, recorded there.

```mermaid
sequenceDiagram
  participant Page as Dashboard page (app)
  participant Corridor as corridor (via remote_request)
  participant Server as atm on the server
  participant Router as REST router (server)
  participant Lib as atm-lib (server)
  Page->>Corridor: POST api/v2/workspaces/default/projects/1f3a9c2e/reviews/CR-12/decision approved
  Corridor->>Server: the call
  Server->>Router: the request, as from the server's own page
  Router->>Lib: decide CR-12 as the server's git user
  alt allowed (a person, not the review's author, still open)
    Lib->>Lib: record the decision, move the task to done
    Router-->>Page: 200
  else refused
    Router-->>Page: 403 or 409, the same body as over HTTP
  end
  Note over Page: if the link drops mid-call, the page says it may not have been made, and reloads before offering it again
```

**6. When atm isn't running on the server.** corridor's bridge finds nothing at the endpoint; the app says so in
plain words, keeps the last answer (dimmed, read-only), and corridor retries on its own.

```mermaid
sequenceDiagram
  participant Page as Dashboard page (app)
  participant Corridor as corridor
  participant Server as atm on the server
  Corridor->>Server: reach the endpoint: nothing answers
  Corridor-->>Page: EndpointUnavailable
  Page->>Page: build-box: atm isn't running there, run atm service start
  loop backing off
    Corridor->>Server: try again
  end
  Corridor-->>Page: Connected, and the page loads again
```

### 5.4 Remote projects: the details

**Why the REST routes, not a protocol of atm's own.** corridor's endpoint must speak corridor's wire (the bridge
refuses anything else as `NotCorridor`), so the bridge can't be pointed at the HTTP port itself. But a corridor *call*
carries whatever request the protocol defines, so `AtmProtocol` has one: `Call::Http { method, path, headers, body }`
and `Reply::Http { status, headers, body }`. The routes stay the only implementation, with their checks, size limits
and `ETag`s, and a new route works remotely with no change. Live updates are pushed (ATM-1048): `AtmProtocol`'s
`Subscription` names a workspace on the server, a project in one or that project's working copy, by the server's IDs,
and `atm service` hands it to atm-lib's own subscription (`Workspace::subscribe`, `Member::subscribe`, its working
copy's), so it is told only what the page shows (a lease renewed alone tells nothing, ATM-767). Its `Event` is only
`Changed`, carrying none of the data: the page asks the routes again, so the routes stay the one way data is read,
with their checks. Changes told while an event waits to be sent are sent as one. Something the server doesn't list is
refused with atm's error kind (`not_found`, `invalid`, `refused`). The page polls only while the connection is down.

**Why a socket in `atm service`.** The app can't call atm-lib directly (the files are on the server), and corridor's
bridge can't either (it is corridor's generic program, which only hands the stream to the endpoint the protocol
names). So the choice is which process on the server receives the stream:

| Endpoint | The process answering |
|---|---|
| **A Unix socket** (proposed) | `atm service`, already running per user, with its REST router |
| A command | a new `atm` process for each stream |
| A shared library | the bridge itself, loading atm-lib |

The socket, `~/.local/share/atm/corridor.sock`, is owner-only (0600, in a 0700 folder of its own). The path is fixed
on Linux and macOS because corridor sends it before it knows the server's platform, so it can't follow atm's state
folder, which differs by platform and can be moved (`ATM_STATE_DIR`, `state.dir`): the `atm service` of the default
state folder serves it, and one with `ATM_STATE_DIR` or `ATM_HOME` set, as in the tests, serves none (their tests
open it in a home folder of their own, [ATM-1033](#task=ATM-1033)), as agreed in
[ATM-1032](#task=ATM-1032), whose crate `atm-protocol` holds `AtmProtocol`). Only `atm service`
holds the router to hand calls to; its path doesn't depend on the SSH shell's `PATH`, and a call costs no process
start. The other two are compared in §8.

**One service, nothing new to start.** The socket is part of `atm service`, as its HTTP listener is: the same
process opens both when it starts and closes both when it stops. On the server there is still exactly one thing to
run, `atm service`, as today, and `atm service install` has it start at login ([ATM-1046](#task=ATM-1046)). On Linux
that is any login, an SSH one too (the user's systemd starts with it, and its unit with it; `loginctl enable-linger`
starts it at boot, before anyone logs in); on macOS, a login to the desktop (a LaunchAgent). If it isn't running anyway (stopped, or never installed at login), the app says so with the
command to run there, `atm service start` (§5.3, 6).

**Its shortcoming: Windows servers.** A Unix socket is the one endpoint that is Unix-only. corridor hasn't tested a
Windows machine as the remote yet, but nothing stops a command or a loopback TCP endpoint from working there; a socket
won't. So with this proposal a Windows machine can't be the server, even once corridor supports it, until atm adds a
second endpoint for Windows (a loopback TCP port served by `atm service`, or a command). That is a new `ENDPOINT`
for that platform, not a new design: the handler and the REST routes behind it stay as they are. Windows laptops
are not affected: the app reaches a Linux or macOS server from any client corridor supports.

**What a remote caller may do.** The caller is the SSH user, who could run `atm` in a shell there anyway:
- changes act as that machine's user (its git identity), as from its own page, never as an agent;
- the socket is the SSH user's alone (B10);
- replies are data (B9): the page reads them as it reads `atm serve`'s, rendered under B4's rules, and a path in a
  reply never opens a local file.

### 5.5 The threat model it adds

| Actor | Trusted? | Reaches atm through |
|---|---|---|
| **The development server, for the app** | as far as the user's SSH login to it is; its answers are data | corridor's connection |
| **Another local user on the server** | no | nothing new: the socket is the SSH user's alone, as the loopback port is reachable today |

| # | Boundary | Untrusted input |
|---|---|---|
| B9 | development server → the app | every corridor reply: task data (rendered under B4's rules), paths, sizes |
| B10 | corridor's bridge → atm's socket on the server | every call reaching the socket: from the bridge as the SSH user, or from a local process that can open it |

A tunnel adds no boundary: its caller is the machine's user, through their own login, as on the machine.

### 5.6 The entries for `docs/security-architecture.md`

Each added by the build task that ships it, with its checks:
- **I10, changed:** loopback `Host` and `Origin` on any port. *Checks:* `serve.test.mjs` (a forwarded port accepted, a
  rebinding name refused).
- **I39: remote projects over corridor**, replacing atm over corridor §5's entry: the socket hands each call to the
  REST router and nothing else, as the machine's user; the socket is owner-only. *Checks:* the handler's tests (a
  request reaches the router with its method, path and body, and a refused request is refused the same way as over
  HTTP), the socket's mode, the integration tests over corridor's `Local` transport.
- **§1's tables:** the actor and boundaries B9 and B10 of §5.5.

## 6. Risks

### 6.1 Risks of the proposal

The two things proposed: remote access to the dashboard through a tunnel, and remote projects through corridor.

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| **`atm service` isn't running on the development server** | high, at first | the remote project shows nothing | a clear *atm isn't running there* message with what to run; `atm service` starts at login ([ATM-1046](#task=ATM-1046)) |
| **Version skew** between the app and the server's atm | high over time | the page asks for a route the server's atm doesn't have, or reads an older reply | corridor's `VERSION`/`COMPATIBLE` handshake refuses an incompatible pair with a message, `VERSION` moving with the REST API; the page already handles an older `atm serve` |
| **Updates over SSH are slow** for a large project | medium | the remote project updates late | changes are pushed by a corridor subscription (ATM-1048), so nothing polls while connected; the reread after an event uses `ETag`s, so an unchanged route costs a few bytes |
| **corridor is young** (0.4, our own; a Windows remote not tested yet) | medium | bugs on the connection path | we own it and fix it there; `cargo deny` covers its dependencies |
| **A Windows machine can't be the server**: the Unix socket is Unix-only (§5.4) | certain, by design | a project on a Windows machine can't be added to the app | a second endpoint for Windows (a loopback TCP port, or a command) when someone needs it; the handler and routes behind it stay the same |

### 6.2 Risks of the later steps

These come with the read-only network listener and sign-in (Appendix B), which are not proposed now. They
are listed so those steps are judged with them.

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| **The user opens a listener on a network they don't control** (a café's Wi-Fi) | medium | every project readable by strangers | public addresses and `0.0.0.0` refused; the flag is named *dangerously*, never saved and never passed by an agent; the start line and a page banner say it plainly |
| **Every registered project is exposed** when one is meant to be shared | high, without a limit | confidentiality of unrelated projects | serve only one workspace remotely (B.5 question 2) |
| **Plain HTTP on a LAN is read on the wire** | medium | task text, documents and diffs seen by the network | read-only and anonymous only there: no password or cookie crosses it; the start line says *no encryption*; TLS later (B.5 question 3) |
| **`tailscale serve` lets the whole tailnet in**: every device the tailnet's policy allows reaches the server | medium | without identities, each would act as the machine's user and could decide reviews as Hakan | offered only with layer 1, so each caller is a person on the allowlist or anonymous (read-only); `--allow-host` names its tailnet name on each start |
| **An identity is forged** | low | a stranger writes as someone allowed to | only `tailscaled`'s answer is trusted for a tailnet peer, and `tailscale serve`'s headers only on loopback; no header from the network is trusted |
| **The scope grows into a hosted service** | medium | a large attack surface for a local tool | the plan stops at passwords unless someone asks for OAuth (B.5 question 4); no public listener at any step |

## 7. Open issues

None left for the proposal; decided in review:

- **`atm service` starts at login** on the server ([ATM-1046](#task=ATM-1046)), so it answers after a reboot without anyone logging in.
- **The older designs are updated** in [ATM-1031](#task=ATM-1031): [atm over corridor](remote-bridge-design.md)
  §3 and §5 marked as replaced, [remote projects](remote-projects-design.md) §2.2, §3.2, §3.3 and §11 updated.

The later steps' questions are in Appendix B.5.

## 8. Alternatives considered

| Alternative | Compared with the proposal | Why it isn't chosen |
|---|---|---|
| **A network listener instead of tunnels** (`--dangerously-accept-remote-connections`, as ATM-IN-50 asks) | a LAN browser reaches atm with no `ssh` command | it opens a port before atm can tell who is calling; an SSH tunnel gives the same to the user's own devices with no port opened. Its design is kept in Appendix B, for when other people need access |
| **Serve browsers through corridor**, with a local relay on machine B | one transport for both directions | a browser can't speak corridor's wire, so the relay would serve HTTP on B's loopback and forward it: that is the SSH tunnel rebuilt, with more code to keep. And for someone with the app, direction 1 already is a remote atm in their UI |
| **Keep the uploaded host program** (atm over corridor §3) | atm controls what runs on the remote | corridor 0.4 owns the bridge (its ADR 0002), installed and versioned by corridor itself; a second program of ours would duplicate that and need its own updates. atm must be installed on the remote, which users with remote machines already do |
| **A command endpoint** (`["atm", "corridor"]`) instead of the socket | nothing runs between connections | `atm` must be on a non-interactive SSH shell's `PATH` (Homebrew's isn't on a Mac), each call starts a process that builds atm's runtime again; the socket has none of these, at the cost of `atm service` running and of Windows servers (§5.4). A command (or a loopback TCP port) stays the way to add Windows servers later |
| **A typed message per use case** (atm over corridor §6: `Call`, `Reply`, `Watch`, `Change`), answered by atm-lib | typed, checked replies, and pushed changes from the start | a second implementation beside the REST routes, kept in step with them: every route needs its message and its handler, with the same checks written twice. Carrying the routes themselves needs neither |
| **A loopback TCP endpoint** to `atm service`'s HTTP port | reuses the HTTP server with no handler | corridor's endpoint must speak corridor's wire, not HTTP (the bridge refuses it as `NotCorridor`), and a loopback port is open to every local user, where a socket is the owner's alone |
| **A shared-library endpoint** (atm-lib as a `cdylib` the bridge loads) | no daemon, state per connection | an artifact corridor doesn't install, a C ABI around atm-lib, and `unsafe` code in the bridge's process |
| **`tailscale serve` as the first step**, beside or instead of `ssh -L` | an HTTPS address with a real certificate, no `ssh` command to run | until atm reads Tailscale's identity, every device the tailnet allows acts as the machine's user, writes included; `ssh -L` gives the same for the user's own devices with only their own login, and works over Tailscale SSH too. It comes with layer 1 (step 3) |
| **Do nothing; log in and use the remote's browser** | no new code or risk | doesn't meet the need: no access from the app, from a tablet, or for other people |

## 9. Implementation plan

The tasks, in the sprint *Remote Projects*; each security entry goes with the task that ships it (§5.6). They replace
the earlier remote tasks (ATM-857 to ATM-877, skipped).

**Dashboard through an SSH tunnel:**

| Task | What | Waits on |
|---|---|---|
| [ATM-1030](#task=ATM-1030) | the README section with an example `ssh -L` command; `atm service status` printing it; any forwarded port accepted (today the laptop must use the server's port number); I10's entry | — |

**Remote projects:**

| Task | What | Waits on |
|---|---|---|
| [ATM-1031](#task=ATM-1031) | the older designs updated (atm over corridor §3, §5 and §6 replaced; remote projects §2.2, §3.2, §3.3, §11) | — |
| [ATM-1032](#task=ATM-1032) | `AtmProtocol`: corridor 0.4, the one HTTP call, `cargo deny` | — |
| [ATM-1033](#task=ATM-1033) | `atm service` serves `corridor.sock`, handing each call to its REST router; I39 | [ATM-1032](#task=ATM-1032) |
| [ATM-1034](#task=ATM-1034) | machines (`machines.json`) and remote workspace entries in atm-lib, naming the server's workspace | — |
| [ATM-1035](#task=ATM-1035) | a corridor client per machine, the app's `remote_request`, the connection's states | [ATM-1032](#task=ATM-1032), [ATM-1034](#task=ATM-1034) |
| [ATM-1036](#task=ATM-1036) | the app's machine commands: add, list, rename, remove, a machine's workspaces and projects, adding them | [ATM-1034](#task=ATM-1034), [ATM-1035](#task=ATM-1035) |
| [ATM-1037](#task=ATM-1037) | the Add machine dialog | [ATM-1036](#task=ATM-1036) |
| [ATM-1038](#task=ATM-1038) | choosing a machine's projects, by its workspaces, and *From another machine…* | [ATM-1036](#task=ATM-1036) |
| [ATM-1039](#task=ATM-1039) | remote projects in the shell: pages through `remote_request`, the `@ machine` marks, states, the offline page | [ATM-1035](#task=ATM-1035) |
| [ATM-1040](#task=ATM-1040) | addresses `/projects/<id>@<machine>/…` | [ATM-1039](#task=ATM-1039) |
| [ATM-1041](#task=ATM-1041) | views across projects include remote ones | [ATM-1039](#task=ATM-1039) |
| [ATM-1042](#task=ATM-1042) | the Workspaces screen's machines, and removing a machine | [ATM-1036](#task=ATM-1036) |
| [ATM-1043](#task=ATM-1043) | the webapp lists remote entries as *open it in the app* | [ATM-1034](#task=ATM-1034) |
| [ATM-1044](#task=ATM-1044) | the `atm machine` commands and `atm workspace add-project --machine` | [ATM-1035](#task=ATM-1035), [ATM-1036](#task=ATM-1036) |
| [ATM-1045](#task=ATM-1045) | security: machines and remote projects | [ATM-1036](#task=ATM-1036), [ATM-1039](#task=ATM-1039) |
| [ATM-1046](#task=ATM-1046) | `atm service` starts at login: `atm service install` and `uninstall` | — |
| [ATM-1048](#task=ATM-1048) | `AtmProtocol` subscriptions: a remote project's changes pushed to the app, not polled (Hakan, CR-384) | [ATM-1033](#task=ATM-1033), [ATM-1035](#task=ATM-1035) |

**First:** [ATM-1030](#task=ATM-1030), [ATM-1031](#task=ATM-1031), [ATM-1032](#task=ATM-1032), [ATM-1034](#task=ATM-1034) and [ATM-1046](#task=ATM-1046) can start at once.

## Appendix A. Background

### A.1 What keeps `atm service` safe today

One server per user, for every registered project, on the first free port from its base, on `127.0.0.1` and
`[::1]` (`docs/multi-project-api.md`).

| Defense | Invariant | Against a caller on another machine |
|---|---|---|
| Listens on loopback only | I10 | **the whole defense**: nothing else is reachable |
| Refuses a `Host` other than `localhost:<port>` or `127.0.0.1:<port>` | I10 | stops DNS rebinding; a network caller sends the address it used, so it is refused too |
| Refuses a read from another site (`Sec-Fetch-Site`, `Origin`) | I11 | a browser's check; a script sends what it likes |
| A write needs the session token, the server's `Origin` and a JSON body | I11 | **none**: `GET /` answers the page, and the token is in it |
| A write acts as the user at the machine (their git name), never as an agent | I11, I23 | a network caller would act as Hakan |

What a reachable port would expose:

| Kind | Routes | Harm from an unknown caller |
|---|---|---|
| Reads | every project's tasks, archive, claims, worktrees, logo; working-copy documents and files (never ignored, hidden or `.env` files); reviews and diffs; the inbox; search; workspaces; customization | **confidentiality:** the code and plans of every project, not just the one meant to be shared |
| Review writes | create, close, tasks, **decisions**, comments, replies, pokes, drafts | **integrity, the worst:** an approval moves an agent's work to done and starts the tasks behind it |
| Inbox writes | add, edit, discard, restore, reply | steers what becomes tasks |
| Workspaces, customization | create, rename, delete, add and remove projects, views | a nuisance, and a project added to a workspace is then served |

### A.2 corridor today (0.4.0, crates.io, 2026-12-07)

- **The bridge is corridor's** (its ADR 0002): one generic program corridor installs, versions and starts on the
  remote, shared by every app, running on the SSH channel's stdin and stdout (no port, no daemon). It carries each
  stream to **the app's endpoint**, which the app's protocol names: a Unix socket, a loopback TCP port, a command run
  per stream, or a shared library.
- **An app writes** its protocol type (`NAME`, `VERSION`, `COMPATIBLE`, `ENDPOINT`, its request, reply and event
  types) and the remote side that answers at the endpoint (for Rust, a `Handle` served by
  `corridor::remote::serve`).
- **Clients:** the system's `ssh` on Linux, macOS and Windows; an in-process SSH client for phones.
- **Remotes:** Linux and macOS, with `sshd` or Tailscale SSH; **not Windows yet**.
- **Tailscale:** a Tailscale SSH machine is a host like any other, at its MagicDNS name; check mode's approval reaches
  the app as `AwaitingApproval`.
- **Security:** the remote is trusted as far as the SSH login is, and its answers are data. The bridge reaches only
  the endpoint the protocol names (a TCP endpoint only on loopback).

### A.3 Earlier designs this one changes

- [atm over corridor](remote-bridge-design.md): its host program (§3, `atm corridor`, uploaded by the app) and its
  security entry (§5) are replaced by corridor 0.4's endpoint, and its typed messages for every use case (§6) by the
  REST routes themselves, carried over corridor (§5.4).
- [Remote projects in the app](remote-projects-design.md): *Setting up atm on build-box* (§3.3) becomes corridor's
  *Installing* (the bridge, about 2 MiB) plus a new failure, *atm isn't running on build-box*. Route finding (§3.2)
  is simpler: a tailnet machine is a host like any other. A workspace entry (§2.2) also names the server's workspace
  the project is in (`default` when not given), so its requests use that workspace's routes, and its picker (§3.4)
  groups the server's projects by the server's workspaces.

## Appendix B. The later steps (not proposed now)

For a browser without SSH (a LAN, a VPN) and for other people. Kept so those steps are judged with their risks
(§6.2) when they are proposed.

### B.1 The threat model they add

New actors:

| Actor | Trusted? | Reaches atm through |
|---|---|---|
| **A machine on the network** (a LAN neighbor, a café's Wi-Fi, a compromised tailnet node, anyone on the VPN) | no | a non-loopback listener (direction 2) |
| **A remote person**, authenticated (B.3) | as far as their allowlist entry says: read, or read and write | the same listener, with a session |
| **The remote machine, for the app** (direction 1) | as far as the user's SSH login to it is; its answers are data | corridor's connection |
| **Another local user on the remote** (direction 1) | no | the endpoint, if it isn't the SSH user's alone |

New trust boundaries:

| # | Boundary | Untrusted input |
|---|---|---|
| B8 | network → dashboard server (direction 2) | every request from another machine: its `Host`, its claimed identity, its body; plain HTTP can be read on the wire |
| B9 | remote machine → the app (direction 1) | every corridor reply and event: task data (rendered under B4's rules), paths, sizes |
| B10 | corridor's bridge → atm's endpoint on the remote (direction 1) | every request reaching the socket: from the bridge as the SSH user, or from any local process that can open it |

### B.2 A read-only network listener, then sign-in

**A read-only listener, `--dangerously-accept-remote-connections <address>`** (step 2 of the browser path, after tunnels). For a network without SSH or Tailscale (a LAN, a
VPN), the server also listens on one address:

| Question | Proposal |
|---|---|
| Which address? | **one the user names**, beside loopback: a tailnet (`100.64.0.0/10`, `fd7a:115c:a1e0::/48`), private (RFC 1918, `fc00::/7`) or link-local address. **`0.0.0.0`, `::` and public addresses are refused.** A name is resolved once and must be one of the machine's own addresses |
| Writes? | **refused for every caller not on loopback** (403, *read-only remote access*), until step 3 gives them an identity allowed to write. The page hides its write controls when `whoami` says read-only |
| `Host` and `Origin` checks? | kept: the listened address joins loopback in I10's list |
| The session token? | kept, as CSRF protection, not authentication |
| Saved? | **never**: given on each start, never in a config file, never passed by a skill; refused from an agent |
| Shown? | the start line and `atm service status` say *listening on 192.168.1.20, read-only, no authentication*; the page shows remote callers a banner |
| Encryption? | the network's on a tailnet or VPN; none on a LAN, which the start line says |
| Which projects? | every registered one, or one workspace's (B.5 question 2) |

**Sign-in, in layers** (step 3). A remote request is authenticated by the first layer that knows it, otherwise it
is anonymous: read-only under step 2, refused once `--require-auth` is given.

| Layer | Who it is | How | Needs |
|---|---|---|---|
| 0. This machine | the machine's user, as today | the connection comes from loopback | nothing |
| 1. The tailnet | a tailnet login (`hakan@github`) | `tailscaled`'s local API says who the peer address is (`tailscale whois`); or `tailscale serve`'s identity headers, on loopback | Tailscale on A; nothing stored |
| 2. A password store | a person atm's server knows | `atm service user add <email> [--write]` keeps an Argon2id hash in the state folder (0600); a sign-in page gives an `HttpOnly`, `SameSite=Strict` cookie | TLS, a tailnet or a VPN: refused on a plain-LAN listener |
| 3. OAuth / OIDC | an account at a provider (GitHub, Google) | the code flow with PKCE | TLS, a callback address, a client registration: **last, and only if asked** |

Each layer is off unless configured, and gives only an identity; what that person may do is the allowlist's (B.3).
Layer 1 comes first: no secret to keep, unforgeable from another machine (Tailscale vouches for the peer address),
and the user is already on a tailnet. It is also when `tailscale serve` becomes usable: `--allow-host <name>` accepts
its tailnet name as a `Host` (an exact name, never a pattern, given on each start), and its callers are people, not
the machine's user.

**Transport.** atm adds no encryption of its own:

| Path | Encryption | Enough? |
|---|---|---|
| SSH forward | SSH | yes |
| `tailscale serve` (step 3), or a tailnet address | WireGuard | yes |
| A VPN | the VPN's | yes, on the user's word |
| A plain LAN | none | for anonymous reading only: no password or cookie crosses it |

### B.3 Who a remote caller is

One rule for both directions, extending I23:

| Caller | Acts as | May |
|---|---|---|
| This machine's page (loopback) | the machine's user, as today | everything the page does today |
| A tunnel (SSH forward) | the machine's user (their own login) | the same |
| Direction 1 (corridor) | the remote machine's user (the SSH login) | what the REST routes allow that user |
| An authenticated remote person (layers 1 to 3) | **that person**: their name and email, recorded on what they write, never the machine's git user | what their allowlist entry says: `read` or `write` |
| An anonymous remote caller | nobody | read, under step 2 only; nothing under `--require-auth` |

- **A remote person is never an agent:** their identity can't take an agent's form (`claude:…`), so I23 holds: a
  review's author can't decide it, and only a person decides a review.
- **The allowlist** is the server's, in the state folder, keyed by email or tailnet login:
  `atm service user allow <identity> --read|--write`, the user's to run (no skill pre-approves it). A layer-1
  identity not on it is anonymous.
- **Reviewers match by email** (ADR-012 §4): a review asked of `ana@example.com` can be decided by Ana signed in
  remotely, not by Hakan's machine on her behalf.
- **This is ADR-014's person from a new source:** the session instead of the working copy's git user, with the same
  recorded fields (`{name, email}`).

### B.4 Their entries for `docs/security-architecture.md`

- **I37: a non-loopback listener only on the user's word, read-only for remote callers** (step 2). *Checks:* atm-api
  unit tests of the address and peer rules; `serve.test.mjs` on a second loopback address standing in for a remote one.
- **I38: a remote caller is a person or nobody** (B.3). *Checks:* identity tests per layer (a fake `tailscaled`, a
  password store in a test folder); `serve.test.mjs` for each refusal.
- **I10, step 3:** `--allow-host` names, exact only. *Checks:* `serve.test.mjs` (an allowed name accepted, a pattern
  refused).

### B.5 Their open questions

1. **Remote writes before authentication:** none (proposed: step 2 is read-only), or allowed behind the flag with a
   warning?
2. **What a remote listener serves:** every registered project (simplest), or one workspace's (`--workspace W`,
   proposed as part of step 2)?
3. **TLS:** none of atm's own until a password layer needs it off a tailnet (proposed); then user-provided
   certificates (`--tls-cert`, `--tls-key`)?
4. **OAuth:** keep it in the plan, or drop it until someone asks?

### B.6 Their alternatives

| Alternative | Compared with the proposal | Why it isn't chosen |
|---|---|---|
| **Allow remote writes behind the flag**, with a warning | lets a LAN browser change tasks and reviews at once | an anonymous write acts as the machine's user: anyone on the network could approve a review as Hakan, against I23. Writes wait for an identity (step 3) |
| **atm's own TLS with a self-signed certificate** | encrypts a plain LAN | it trains the user to click through certificate warnings, which is worse than plain HTTP stated plainly; SSH, WireGuard and VPNs already encrypt every recommended path. User-provided certificates stay possible later (B.5 question 3) |
| **Passwords or OAuth before the tailnet's identity** | works off a tailnet | both need secrets, sessions and TLS; the tailnet layer needs none of them, can't be forged from another machine, and is where the user already works |

### B.7 Their tasks, once proposed

1. **`--dangerously-accept-remote-connections <address>` (step 2):** the address rules, the second listener, remote
   writes refused, `whoami` saying read-only, the page's banner and hidden write controls, refused from an agent,
   `--workspace` if B.5 question 2 says so; I37, B8 and the actors.
2. **Identity and allowlist, layer 1:** `tailscaled`'s whois for a tailnet peer, `tailscale serve` with
   `--allow-host` and its identity headers on loopback, its guide, `atm service user allow`, writes recorded as the
   person, `--require-auth`; I38.
3. **Layer 2, passwords and sessions:** Argon2id, the sign-in page, the cookie, refused over plain HTTP; TLS from
   user-provided certificates if B.5 question 3 says so.
4. **Layer 3, OAuth:** only if B.5 question 4 keeps it.
