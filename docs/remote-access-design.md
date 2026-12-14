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

### 5.1 The threat model it adds

New actors:

| Actor | Trusted? | Reaches atm through |
|---|---|---|
| **A machine on the network** (a LAN neighbor, a café's Wi-Fi, a compromised tailnet node, anyone on the VPN) | no | a non-loopback listener (direction 2) |
| **A remote person**, authenticated (§5.4) | as far as their allowlist entry says: read, or read and write | the same listener, with a session |
| **The remote machine, for the app** (direction 1) | as far as the user's SSH login to it is; its answers are data | corridor's connection |
| **Another local user on the remote** (direction 1) | no | the endpoint, if it isn't the SSH user's alone |

New trust boundaries:

| # | Boundary | Untrusted input |
|---|---|---|
| B8 | network → dashboard server (direction 2) | every request from another machine: its `Host`, its claimed identity, its body; plain HTTP can be read on the wire |
| B9 | remote machine → the app (direction 1) | every corridor reply and event: task data (rendered under B4's rules), paths, sizes |
| B10 | corridor's bridge → atm's endpoint on the remote (direction 1) | every request reaching the socket: from the bridge as the SSH user, or from any local process that can open it |

### 5.2 Direction 2: atm in a browser on another machine

**Step 1, an SSH tunnel, with the server still on loopback (the proposal).** No listener is added: machine B reaches
A's loopback through the user's own SSH login, `ssh -L 8765:127.0.0.1:<port> machine-a`, then opens
`http://localhost:8765`. Only whoever can SSH to A as the user reaches it, and SSH encrypts it. A tailnet machine is
reached the same way, through Tailscale SSH or `sshd`.

What atm changes for it:
- **Loopback `Host` and `Origin` on any port** (I10 changed): through `-L` the browser says `localhost:8765`, which is
  refused today. DNS rebinding gives an attacker a *name*, never `localhost`, so I10 still does its job, and a write
  still needs the token, which another origin can't read.
- **Who acts:** the machine's user, as today: the tunnel is their own login.
- **A guide** in the README, and `atm service status` printing the `ssh -L` line for its port.

That is enough for *my own atm from my other laptop*. **`tailscale serve` is not part of it:** it hands the server to
every device the tailnet's policy allows, each acting as the machine's user, and needs its tailnet name accepted as a
`Host` (`--allow-host`). It comes with step 3, once atm reads who called (§8).

**Step 2, `--dangerously-accept-remote-connections <address>`.** For a network without SSH or Tailscale (a LAN, a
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
| Which projects? | every registered one, or one workspace's (open issue 4) |

**Step 3, authentication in layers.** A remote request is authenticated by the first layer that knows it, otherwise it
is anonymous: read-only under step 2, refused once `--require-auth` is given.

| Layer | Who it is | How | Needs |
|---|---|---|---|
| 0. This machine | the machine's user, as today | the connection comes from loopback | nothing |
| 1. The tailnet | a tailnet login (`hakan@github`) | `tailscaled`'s local API says who the peer address is (`tailscale whois`); or `tailscale serve`'s identity headers, on loopback | Tailscale on A; nothing stored |
| 2. A password store | a person atm's server knows | `atm service user add <email> [--write]` keeps an Argon2id hash in the state folder (0600); a sign-in page gives an `HttpOnly`, `SameSite=Strict` cookie | TLS, a tailnet or a VPN: refused on a plain-LAN listener |
| 3. OAuth / OIDC | an account at a provider (GitHub, Google) | the code flow with PKCE | TLS, a callback address, a client registration: **last, and only if asked** |

Each layer is off unless configured, and gives only an identity; what that person may do is the allowlist's (§5.4).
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

### 5.3 Direction 1: a remote project in my app

**The REST routes are the only implementation; corridor carries them.** corridor's endpoint must speak corridor's
wire (the bridge refuses anything else as `NotCorridor`), so the bridge can't be pointed at the HTTP port itself. But
a corridor *call* carries whatever request the protocol defines, so the protocol has one: an HTTP request in, its
response out. What atm writes:
- **`AtmProtocol`** (`NAME = "atm"`, `VERSION`, `COMPATIBLE`, `ENDPOINT`), with one call, `Call::Http { method, path,
  headers, body }`, and its reply, `Reply::Http { status, headers, body }`. No message per use case: a new route works
  remotely with no change here.
- **The remote side:** a `corridor::remote::Handle` in `atm service` that hands each call to **the same REST router**
  in-process, as a request from the machine's own user. The routes' checks, refusals, size limits and `ETag`s apply
  unchanged, and nothing else answers.
- **The app's side:** one `corridor::Client<AtmProtocol>` per machine. For a remote project, the page uses the REST
  client it already has for `atm serve`, its requests sent through an app command to that machine's client instead of
  `fetch` ([remote projects](remote-projects-design.md)' screens). Live updates come as they do in a browser, by
  polling with `ETag`s; a corridor subscription that pushes changes can come later, if polling turns out too slow.

**The endpoint: which process answers on the server.** The app can't call atm-lib directly, because the project's
files are on the other machine, and corridor's bridge can't either, because it is corridor's own generic program,
shared by every app, that only hands the stream to the endpoint the protocol names. So the choice is which process on
the server receives that stream:

| Endpoint | The process answering |
|---|---|
| **A Unix socket** (proposed) | `atm service`, already running per user, with its REST router |
| A command | a new `atm` process for each stream |
| A shared library | the bridge itself, loading atm-lib |

**Proposed: a Unix socket that `atm service` serves**, `~/.local/share/atm/corridor.sock`, owner-only (0600, in the
0700 state folder). Only `atm service` holds the REST router to hand calls to; its path doesn't depend on the SSH
shell's `PATH`, and a call costs no process start. The other two are compared in §8. When `atm service` isn't running,
corridor reports `EndpointUnavailable`, which the app shows as *atm isn't running on build-box*, with what to run
there; corridor retries by itself.

**What a remote caller may do:** the caller is the SSH user, who could run `atm` in a shell there anyway, so:
- changes act as that machine's user (its git identity), as a request from its own page does, and never as an agent:
  the routes' rules decide, as for any request;
- the socket is the SSH user's alone (B10);
- replies are data (B9): the page reads them as it reads `atm serve`'s, rendered under B4's rules, and a path in a
  reply never opens a local file.

### 5.4 Who a remote caller is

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

### 5.5 What the two directions share

| | Direction 1 (corridor) | Direction 2 (browser) |
|---|---|---|
| Transport and encryption | SSH (the system's `ssh` or Tailscale SSH) | a tunnel, a tailnet or VPN address, or plain HTTP on a LAN (read-only) |
| Authentication | SSH's | none (step 2), then the tailnet's, a password, OAuth |
| Who acts | the remote machine's user | the machine's user (tunnel), or a remote person |
| The operations | the REST routes, carried by a corridor call | the REST routes: **the same code** |
| On machine A | `atm service`, its socket | `atm service`, its HTTP listener |
| Listens on the network | never | only in step 2, on one named address |

### 5.6 The entries for `docs/security-architecture.md`

Each added by the build task that ships it, with its checks:
- **I10, changed (step 1):** loopback `Host` and `Origin` on any port. *Checks:* `serve.test.mjs` (a forwarded port
  accepted, a rebinding name refused). Step 3 adds `--allow-host` names, exact only (an allowed name accepted, a
  pattern refused).
- **I37: a non-loopback listener only on the user's word, read-only for remote callers** (step 2). *Checks:* atm-api
  unit tests of the address and peer rules; `serve.test.mjs` on a second loopback address standing in for a remote one.
- **I38: a remote caller is a person or nobody** (§5.4). *Checks:* identity tests per layer (a fake `tailscaled`, a
  password store in a test folder); `serve.test.mjs` for each refusal.
- **I39: remote projects over corridor** (direction 1), replacing atm over corridor §5's entry: the socket hands
  each call to the REST router and nothing else, as the machine's user; the socket is owner-only. *Checks:* the
  handler's tests (a request reaches the router with its method, path and body, and a refused request is refused
  the same way as over HTTP), the socket's mode, the integration tests over corridor's `Local` transport.
- **§1's tables:** the actors and boundaries B8 to B10 of §5.1.

## 6. Risks

### 6.1 Risks of the proposal

The two things proposed: remote access to the dashboard through a tunnel, and remote projects through corridor.

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| **`atm service` isn't running on the development server** | high, at first | the remote project shows nothing | a clear *atm isn't running there* message with what to run; `atm service` at login later (task 11) |
| **Version skew** between the app and the server's atm | high over time | the page asks for a route the server's atm doesn't have, or reads an older reply | corridor's `VERSION`/`COMPATIBLE` handshake refuses an incompatible pair with a message, `VERSION` moving with the REST API; the page already handles an older `atm serve` |
| **Polling over SSH is slow** for a large project | medium | the remote project updates late | `ETag`s make an unchanged poll cheap; a corridor subscription that pushes changes can be added later without changing the routes |
| **corridor is young** (0.4, our own; no Windows remote) | medium | bugs on the connection path; a Windows machine can't be the server | we own it and fix it there; Windows servers wait on corridor; `cargo deny` covers its dependencies |

### 6.2 Risks of the later steps

These come with the read-only network listener and sign-in (§5.2, steps 2 and 3), which are not proposed now. They
are listed so those steps are judged with them.

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| **The user opens a listener on a network they don't control** (a café's Wi-Fi) | medium | every project readable by strangers | public addresses and `0.0.0.0` refused; the flag is named *dangerously*, never saved and never passed by an agent; the start line and a page banner say it plainly |
| **Every registered project is exposed** when one is meant to be shared | high, without a limit | confidentiality of unrelated projects | serve only one workspace remotely (open issue 4) |
| **Plain HTTP on a LAN is read on the wire** | medium | task text, documents and diffs seen by the network | read-only and anonymous only there: no password or cookie crosses it; the start line says *no encryption*; TLS later (open issue 5) |
| **`tailscale serve` lets the whole tailnet in**: every device the tailnet's policy allows reaches the server | medium | without identities, each would act as the machine's user and could decide reviews as Hakan | offered only with layer 1, so each caller is a person on the allowlist or anonymous (read-only); `--allow-host` names its tailnet name on each start |
| **An identity is forged** | low | a stranger writes as someone allowed to | only `tailscaled`'s answer is trusted for a tailnet peer, and `tailscale serve`'s headers only on loopback; no header from the network is trusted |
| **The scope grows into a hosted service** | medium | a large attack surface for a local tool | the plan stops at passwords unless someone asks for OAuth (open issue 6); no public listener at any step |

## 7. Open issues

1. **Direction 2's order:** tunnels first, then the flag, then layer 1 (proposed)? Or the flag first, as ATM-IN-50
   asks?
2. **Direction 1's endpoint:** the Unix socket in `atm service` (proposed), or a command endpoint (nothing running
   between connections, but `PATH` and a process per call)? And `atm service` at login, later?
3. **Remote writes before authentication:** none (proposed: step 2 is read-only), or allowed behind the flag with a
   warning?
4. **What a remote listener serves:** every registered project (simplest), or one workspace's (`--workspace W`,
   proposed as part of step 2)?
5. **TLS:** none of atm's own until a password layer needs it off a tailnet (proposed); then user-provided
   certificates (`--tls-cert`, `--tls-key`)?
6. **OAuth:** keep it in the plan, or drop it until someone asks?
7. **The older designs:** mark [atm over corridor](remote-bridge-design.md) §3 and §5 as replaced, and update
   [remote projects](remote-projects-design.md) §3.2, §3.3 and §11, in the first direction-1 task (proposed)?

## 8. Alternatives considered

| Alternative | Compared with the proposal | Why it isn't chosen |
|---|---|---|
| **Open the listener first** (the flag before tunnels, as ATM-IN-50 asks) | gives a LAN browser access in one step, but opens a port before atm can tell who is calling | tunnels give the same result for the user's own devices with no port opened and no new attack surface; the flag follows right after, still read-only (open issue 1 lets Hakan choose otherwise) |
| **Allow remote writes behind the flag**, with a warning | lets a LAN browser change tasks and reviews at once | an anonymous write acts as the machine's user: anyone on the network could approve a review as Hakan, against I23. Writes wait for an identity (step 3) |
| **atm's own TLS with a self-signed certificate** | encrypts a plain LAN | it trains the user to click through certificate warnings, which is worse than plain HTTP stated plainly; SSH, WireGuard and VPNs already encrypt every recommended path. User-provided certificates stay possible later (open issue 5) |
| **Passwords or OAuth before the tailnet's identity** | works off a tailnet | both need secrets, sessions and TLS; the tailnet layer needs none of them, can't be forged from another machine, and is where the user already works |
| **Serve browsers through corridor**, with a local relay on machine B | one transport for both directions | a browser can't speak corridor's wire, so the relay would serve HTTP on B's loopback and forward it: that is `ssh -L` (step 1) rebuilt, with more code to keep. And for someone with the app, direction 1 already is a remote atm in their UI |
| **Keep the uploaded host program** (atm over corridor §3) | atm controls what runs on the remote | corridor 0.4 owns the bridge (its ADR 0002), installed and versioned by corridor itself; a second program of ours would duplicate that and need its own updates. atm must be installed on the remote, which users with remote machines already do |
| **A command endpoint** (`["atm", "corridor"]`) instead of the socket | nothing runs between connections | `atm` must be on a non-interactive SSH shell's `PATH` (Homebrew's isn't on a Mac), each call starts a process that builds atm's runtime again; the socket has none of these, at the cost of `atm service` running (open issue 2) |
| **A typed message per use case** (atm over corridor §6: `Call`, `Reply`, `Watch`, `Change`), answered by atm-lib | typed, checked replies, and pushed changes from the start | a second implementation beside the REST routes, kept in step with them: every route needs its message and its handler, with the same checks written twice. Carrying the routes themselves needs neither |
| **A loopback TCP endpoint** to `atm service`'s HTTP port | reuses the HTTP server with no handler | corridor's endpoint must speak corridor's wire, not HTTP (the bridge refuses it as `NotCorridor`), and a loopback port is open to every local user, where a socket is the owner's alone |
| **A shared-library endpoint** (atm-lib as a `cdylib` the bridge loads) | no daemon, state per connection | an artifact corridor doesn't install, a C ABI around atm-lib, and `unsafe` code in the bridge's process |
| **`tailscale serve` as the first step**, beside or instead of `ssh -L` | an HTTPS address with a real certificate, no `ssh` command to run | until atm reads Tailscale's identity, every device the tailnet allows acts as the machine's user, writes included; `ssh -L` gives the same for the user's own devices with only their own login, and works over Tailscale SSH too. It comes with layer 1 (step 3) |
| **Do nothing; log in and use the remote's browser** | no new code or risk | doesn't meet the need: no access from the app, from a tablet, or for other people |

## 9. Implementation plan

Each a task through `/atm-create-tasks` once this design is approved; each security entry goes with the task that
ships it (§5.6).

**Direction 2:**
1. **SSH tunnels (step 1):** I10's loopback on any port; `atm service status` printing the `ssh -L` line; the README's
   guide; I10's entry. *Small.*
2. **`--dangerously-accept-remote-connections <address>` (step 2):** the address rules, the second listener, remote
   writes refused, `whoami` saying read-only, the page's banner and hidden write controls, refused from an agent,
   `--workspace` if open issue 4 says so; I37, B8 and the actors.
3. **Identity and allowlist, layer 1:** `tailscaled`'s whois for a tailnet peer, `tailscale serve` with
   `--allow-host` and its identity headers on loopback, its guide, `atm service user allow`, writes recorded as the
   person, `--require-auth`; I38.
4. **Layer 2, passwords and sessions:** Argon2id, the sign-in page, the cookie, refused over plain HTTP; TLS from
   user-provided certificates if open issue 5 says so.
5. **Layer 3, OAuth:** only if open issue 6 keeps it.

**Direction 1** (then [remote projects](remote-projects-design.md) §11's tasks, updated):

6. **The older designs updated** (open issue 7).
7. **`AtmProtocol`:** corridor 0.4 as a dependency, the protocol with its one HTTP call, `cargo deny` for corridor and
   its dependencies. *Small.*
8. **The remote side:** `atm service` serving the socket (owner-only), its handler passing each call to the REST
   router in-process; its tests; I39.
9. **The app's side:** one `corridor::Client` per machine, an app command sending a remote project's REST requests
   through it, the page's REST client used for remote projects, the connection state as events,
   `EndpointUnavailable` shown as *atm isn't running there*; integration tests over corridor's `Local` transport.
10. **Remote projects' screens and CLI:** [remote projects](remote-projects-design.md) §11's tasks 1 to 11, as updated
    by task 6.
11. **`atm service` at login** (if open issue 2 says so): a login item on macOS, a systemd user unit on Linux,
    `atm service install` and `uninstall`, the user's to run.

**Order:** tasks 1 and 7 can start at once. Task 2 waits on 1, task 3 on 2, task 4 on 3; tasks 8 and 9 wait on 7, and
10 on 8 and 9.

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
  REST routes themselves, carried over corridor (§5.3).
- [Remote projects in the app](remote-projects-design.md): *Setting up atm on build-box* (§3.3) becomes corridor's
  *Installing* (the bridge, about 2 MiB) plus a new failure, *atm isn't running on build-box*. Route finding (§3.2)
  is simpler: a tailnet machine is a host like any other.
