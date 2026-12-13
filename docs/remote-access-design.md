# Remote access, both ways (ATM-973)

**Status:** draft, for review with Hakan. §9 lists the questions to decide, §10 the build tasks proposed. Nothing
remote is built before this is approved.

Two directions, one need: **atm's pages for a project whose files are on another machine.**

1. **A project on another machine, in my local atm** (the app): corridor, a library of our own, already published.
2. **A remotely served atm, in my browser:** `atm service` on one machine, opened from another on the LAN, a tailnet
   or a VPN (ATM-IN-50).

## 1. In short

- **Today's server is safe because no other machine can reach it.** It binds `127.0.0.1` and refuses any other
  `Host` (I10). Its session token stops *other sites* from writing (I11), but it is in the page, so it is no
  defense against a caller who can load the page. And every write acts as the machine's git user. A port open to
  the network would let anyone who reaches it decide code reviews as Hakan.
- **Direction 2 comes in three steps:**
  1. **A tunnel**, with the server still on loopback: `ssh -L`, or `tailscale serve`. It needs one small change (the
     loopback `Host` on any port) and a guide.
  2. **`--dangerously-accept-remote-connections`**, read-only for every caller that isn't on this machine.
  3. **Authentication in layers:** the tailnet's identity first, then a password store, then OAuth. A remote caller
     becomes a **person** for atm's rules, never an agent and never the machine's own user.
- **Direction 1 is corridor 0.4.0 as it is now.** corridor owns the bridge (its ADR 0002), so atm writes only a
  protocol and the remote side that answers at an endpoint. Our older design, a host program that links atm-lib
  ([atm over corridor](remote-bridge-design.md) §3), is replaced. Proposed endpoint: a Unix socket that `atm service`
  serves.
- **Shared by the two directions:** one mapping from atm's operations to atm-lib behind both (the REST routes and
  the corridor handler), one rule for who a remote caller is (§6), read-only first, and encryption left to SSH or
  WireGuard rather than our own TLS.
- **corridor doesn't cover direction 2 for a browser** (a browser can't speak corridor's wire). But for someone who
  has the app, direction 1 *is* direction 2. Direction 2 is left for a browser on a machine without the app (§7).

## 2. Where things stand

### 2.1 `atm service` today

One server per user, for every project (multi-project-api.md), started by `atm service start` or `/atm-serve`, on
the first free port from its base on `127.0.0.1` (and `[::1]`).

| What keeps it safe | Invariant | Against a caller on another machine |
|---|---|---|
| Binds loopback only | I10 | **the whole defense**: nothing else is reachable |
| Refuses a `Host` that isn't `localhost:<port>` or `127.0.0.1:<port>` | I10 | stops DNS rebinding; a network caller would send the address it used, so it would also be refused |
| A read from another site refused (`Sec-Fetch-Site`, `Origin`) | I11 | a browser's check; a script sends what it likes |
| A write needs the session token, the server's own `Origin`, and a JSON body | I11 | **no defense**: `GET /` answers the page, the token in it |
| A write acts as the user at the machine (their git name), never as an agent | I11, I23 | a network caller would act as Hakan |

**What a reachable port would expose**, route by route (I11's list):

| Kind | Routes | Harm from an unknown caller |
|---|---|---|
| Reads | every registered project's tasks, archive, claims, worktrees, logo; documents and files of the working copies (never ignored, hidden-key or `.env` files); reviews and rounds' diffs; the inbox; search; workspaces; customization | **confidentiality**: code and plans of every project, not only the one meant to be shared. Reads also run git and write `recent.json` |
| Review writes | create, close, tasks, **decisions**, comments, replies, pokes, drafts | **integrity, the worst**: an approval moves an agent's work to done and lets the tasks behind it start (I23's guard is who decides, and this caller would be Hakan) |
| Inbox writes | add, edit, discard, restore, reply | steers what becomes tasks |
| Workspaces, customization | create, rename, delete, add and remove projects, views | nuisance, and a project added to a workspace is then served |

### 2.2 corridor today (0.4.0, on crates.io, 2026-12-07)

- **The bridge is corridor's own** (corridor ADR 0002): one generic program that corridor installs, versions and
  starts. It is shared by every app on a machine and runs on the SSH channel's stdin and stdout (no port, no
  daemon). It carries the streams to **the app's endpoint**, named by the protocol as a constant: a Unix socket, a
  loopback TCP port, a command run once per stream, or a shared library.
- **What an app writes:** the protocol type (`NAME`, `VERSION`, `COMPATIBLE`, `ENDPOINT`, and its request, reply and
  event types), and the remote side that answers at the endpoint: for a Rust app, a `Handle` served by
  `corridor::remote::serve`.
- **Clients:** the system's `ssh` on Linux, macOS and Windows; `Target::direct` (an SSH client in the app's process,
  the feature `direct-ssh`) for phones.
- **Remotes:** Linux and macOS, with `sshd` or with Tailscale SSH (no `sshd`); **not Windows yet**.
- **Tailscale:** no route of its own. A Tailscale SSH machine is reached at its MagicDNS name, and check mode's
  approval comes to the app as `AwaitingApproval`.
- **Security:** the remote is trusted as far as the SSH login is, and its answers are data. The bridge reaches only
  the endpoint the protocol names, a TCP endpoint on loopback only.

**What this changes in our two remote designs:**

- [atm over corridor](remote-bridge-design.md): §3's host program (`atm corridor`, uploaded by the app) goes. atm
  installs nothing on the remote but corridor's bridge, which corridor installs itself. **atm must already be
  installed there** (Homebrew or a release) and serve the endpoint. §6's mapping of every use case to a call, a
  subscription or bytes still holds, as the protocol's messages.
- [Remote projects in the app](remote-projects-design.md): §3.3's *Setting up atm on build-box* becomes corridor's
  *Installing* (the bridge, about 2 MiB), plus a new failure: *atm isn't running on build-box* (§5.2).
  §3.2's route finding is simpler: corridor has no Tailscale route, a tailnet machine is a host like any other.

## 3. The threat model

### 3.1 New actors

| Actor | Trusted? | Reaches atm through |
|---|---|---|
| **A machine on the network** (a LAN neighbor, a café's Wi-Fi, a compromised tailnet node, anyone on the VPN) | no | a non-loopback listener (direction 2) |
| **A remote person**, authenticated (§6) | as far as their allowlist entry says: read, or read and write | the same listener, with a session |
| **The remote machine, for the app** (direction 1) | as far as the user's SSH login to it is; its answers are data | corridor's connection |
| **Another local user on the remote** (direction 1) | no | the endpoint, if it isn't the SSH user's alone |

### 3.2 New trust boundaries

| # | Boundary | Untrusted input |
|---|---|---|
| B8 | network → dashboard server (direction 2) | every request from another machine: its `Host`, its claimed identity, its body; plain HTTP on a LAN can also be read on the wire |
| B9 | remote machine → the app (direction 1) | every corridor reply and event: task data (rendered under B4's rules), paths, sizes |
| B10 | corridor's bridge → atm's endpoint on the remote (direction 1) | every request reaching the socket: from the bridge, so as the SSH user, or from any local process that can open the socket |

## 4. Direction 2: atm in a browser on another machine

### 4.1 Step 1: a tunnel, the server still on loopback (no listener added)

The server stays on loopback, and the other machine reaches it through something that already authenticates and
encrypts:

| Tunnel | How | Who can reach it | Encryption |
|---|---|---|---|
| **SSH local forward** | `ssh -L 8765:127.0.0.1:<port> machine-a`, then `http://localhost:8765` on machine B | whoever can SSH to machine A as the user | SSH |
| **`tailscale serve`** | `tailscale serve --bg <port>` on machine A, then `https://machine-a.<tailnet>.ts.net` | the tailnet, as its policy says | WireGuard, and a real certificate from Tailscale |

What atm needs for them:

- **The loopback `Host` and `Origin` on any port** (a change to I10): through `-L`, the browser says
  `localhost:8765`, not the server's port, and is refused today. Accepting `localhost` and `127.0.0.1` on any port
  keeps what I10 is for: DNS rebinding gives an attacker a *name*, never `localhost`. A write still needs the token,
  which another origin can't read.
- **A `Host` allowlist for `tailscale serve`:** it forwards the tailnet name as the `Host`. `atm service start
  --allow-host machine-a.<tailnet>.ts.net` adds a name to the `Host` and `Origin` checks. A name only, never a
  pattern. It is shown in `atm service status` and asked for each start.
- **Who acts:** through a tunnel, the caller is the machine's user, as today (the forward is their own login).
  `tailscale serve` also tells who called (§6.2). Until atm reads that, the guide says a served atm is for the
  user's own devices.
- **A guide** in `docs/` and the README, and `atm service status` printing the `ssh -L` line for the running port.

This is enough for *my own atm from my other laptop*: no new listener, nothing new to authenticate.

### 4.2 Step 2: `--dangerously-accept-remote-connections`

For a network without SSH or Tailscale (a LAN, a VPN), `atm service start --dangerously-accept-remote-connections
<address>` also listens on one address. What it protects, even as a first step:

| Question | Proposal |
|---|---|
| Which interfaces? | **one address the user names**, beside loopback: a tailnet address (`100.64.0.0/10`, `fd7a:115c:a1e0::/48`), a private one (RFC 1918, `fc00::/7`), or a link-local one. **`0.0.0.0`, `::` and public addresses are refused.** A name is resolved once and must be one of the machine's own addresses |
| Read-only by default? | **yes, for every caller not on loopback**: their writes are refused with 403, *read-only remote access*, until §4.3 gives them an identity allowed to write. The page hides its write controls when the server says so (`whoami`) |
| `Host` and `Origin` checks? | **kept**: the address it listens on (and `--allow-host` names) join loopback in I10's list, so DNS rebinding is still refused. The `Origin` check for writes is unchanged; it matters again once remote writes exist |
| The session token? | kept, as CSRF protection; not authentication (§2.1) |
| Saved? | **never**: given on each start, never in a config file, and the skills never pass it. `atm service start` from an agent refuses it |
| Shown? | `atm service status` and the start line say it plainly, *listening on 192.168.1.20, read-only, no authentication*, and the page shows a banner to remote callers |
| Encryption? | none of its own (§4.4): on a tailnet or a VPN, the network's; on a LAN, plain HTTP, which the start line says |
| Which projects? | still every registered one. A per-workspace limit (`--workspace W`: only that workspace's projects served remotely) is proposed as Q4 |

### 4.3 Step 3: authentication, in layers

A remote request is authenticated by the first layer that knows it, else it is anonymous: read-only under step 2,
refused once authentication is required (`--require-auth`).

| Layer | Who it is | How | Needs |
|---|---|---|---|
| **0. This machine** | the machine's user, as today | the connection comes from loopback | nothing (today's behavior) |
| **1. The tailnet** | a tailnet login (`hakan@github`) | the server asks `tailscaled`'s local API who the peer address is (`tailscale whois`), for a connection on a tailnet address; or reads `tailscale serve`'s identity headers, on loopback | Tailscale on machine A; nothing to store |
| **2. A password store** | a person atm's server knows | `atm service user add <email> [--write]` keeps an Argon2id hash in the state folder (0600); a sign-in page gives an `HttpOnly`, `SameSite=Strict` session cookie, `Secure` under TLS | TLS, or a tailnet or VPN: a password never crosses plain HTTP (refused on a plain-LAN listener) |
| **3. OAuth / OIDC** | an account at a provider (GitHub, Google) | the code flow with PKCE, back to the server's address | TLS, a callback address the provider accepts, a client registration: **last, and only if asked** |

Each layer is **off unless configured**, and is only an identity: what that person may do is §6's allowlist. Layer 1
is the natural next step: no secret to keep, unforgeable from another machine (Tailscale vouches for the peer
address), and it is where the user already is (msa2 is reached over the tailnet today).

### 4.4 Transport: whose encryption

| Path | Encryption | Proposal |
|---|---|---|
| SSH forward | SSH | enough |
| `tailscale serve`, or listening on a tailnet address | WireGuard (and Tailscale's certificate for `serve`) | enough |
| A VPN | the VPN's | enough, by the user's word |
| A plain LAN | **none** | read-only and anonymous only: no password and no session cookie over it. TLS would need a certificate (a user-provided one, `--tls-cert`/`--tls-key`), proposed for later (Q5), not built in step 2 |

atm doesn't make certificates of its own. A self-signed certificate trains the user to click through warnings,
which is worse than plain HTTP stated plainly.

## 5. Direction 1: a project on another machine, in my app

### 5.1 What atm writes with corridor 0.4

- **`atm-corridor-protocol`** (a crate): `AtmProtocol` with `NAME = "atm"`, `VERSION`/`COMPATIBLE`, `ENDPOINT`, and
  the `Call`, `Reply`, `Watch` and `Change` of [atm over corridor](remote-bridge-design.md) §6 (they stand; the
  replies are the REST routes' JSON views).
- **The remote side:** a `corridor::remote::Handle` over atm-lib, answering each call with **the same atm-lib
  function as the matching REST route and app command**. The checks stay in one place, with the same refusals
  (documents' paths, review rules, an agent's inbox limits).
- **The client in the app:** one `corridor::Client<AtmProtocol>` per machine, and the app's commands answered through
  it for a remote project (ATM-822's screens, [remote projects](remote-projects-design.md)).

### 5.2 The endpoint

| Endpoint | How atm would answer | For | Against |
|---|---|---|---|
| **Unix socket**, `~/.local/share/atm/corridor.sock`, served by `atm service` (proposed) | `atm service` also serves the socket, owner-only (0600 in the 0700 state folder), with the handler | the server already runs per user and holds the file watchers; its path is fixed, whatever `PATH` a non-interactive SSH shell has; calls cost no process start; the handler sits beside the REST routes it mirrors | `atm service` must be running on the remote: the app shows `EndpointUnavailable` as *atm isn't running on build-box*, with what to run there, and retries (corridor retries it by itself) |
| Command, `["atm", "corridor"]` | a process per stream; a subscription is a process with its own watcher, printing JSON lines | nothing runs between connections | `atm` must be on the non-interactive SSH `PATH` (Homebrew's isn't, on a Mac); a process per call; a watcher per subscription |
| Loopback TCP to `atm service` | — | — | the endpoint must speak corridor's wire, not HTTP; a loopback port is open to every local user, a socket isn't |
| Library | atm-lib as a `cdylib` the bridge loads | no daemon, state per connection | an artifact corridor doesn't install, a C ABI around atm-lib, `unsafe` in the bridge's process |

**Proposed: the Unix socket in `atm service`.** It is also where direction 2's server lives, so one process per
machine answers both directions with one mapping. Starting the service at login (a login item, a systemd user unit)
is proposed as a later task, so a remote machine answers without anyone running `atm service start` (Q2).

### 5.3 What a remote caller can do

The caller is the SSH user, through their own login: they could run `atm` in a shell there anyway. So:

- **Changes act as that machine's user** (its git identity), as the REST routes act as the user at the machine. Never
  as an agent: the handler refuses an agent identity, as the routes do.
- **The socket is the SSH user's alone** (B10): another local user on the remote can't reach it. corridor's examples
  do the same.
- **Replies are data** (B9): decoded strictly into `atm-common`'s types, rendered under B4's rules, a path in a reply
  never opens a local file (remote projects §9).

## 6. Who a remote caller is, for atm's rules

One rule for both directions, extending I23:

| Caller | Acts as | May |
|---|---|---|
| This machine's page (loopback) | the machine's user, as today | everything the page does today |
| A tunnel (SSH forward) | the machine's user (their own login) | the same |
| Direction 1 (corridor) | the remote machine's user (the SSH login) | what the REST routes allow that user |
| An authenticated remote person (layers 1 to 3) | **that person**: their name and email, recorded on what they write (a comment's author, a decision's reviewer, an inbox reply), never the machine's git user | what their allowlist entry says: `read` or `write` |
| An anonymous remote caller | nobody | read, under step 2 only; nothing under `--require-auth` |

- **A remote person is a person, never an agent.** Their identity can't take an agent's form (`claude:…`), so I23's
  rules hold: a review's author can't decide it, and only a person decides a review.
- **The allowlist** is the server's, in the state folder: `atm service user allow <identity> --read|--write`, the
  user's to run (no skill pre-approves it). It is keyed by email or tailnet login. A layer-1 identity not on it is
  anonymous.
- **Reviewers match by email** (ADR-012 §4's direction): a review asked of `ana@example.com` can be decided by Ana
  signed in remotely, not by Hakan's machine on her behalf.
- **This is ADR-014's person, from a new source.** ADR-014 takes the person from the working copy's git user. A
  remote write takes it from the session. The recorded fields are the same (`{name, email}`).

## 7. Does corridor already cover direction 2?

**For someone with the app: yes.** Direction 1 shows a remote machine's projects in the local app, through the
user's SSH login, with no port open anywhere. That is *a remotely served atm in my UI*.

**For a browser: no.** A browser can't speak corridor's wire, and corridor's bridge reaches endpoints on the remote,
not a browser on the client. A local relay (the app or `atm` serving HTTP on the client's loopback and forwarding to
corridor) would work, but it is the `ssh -L` of §4.1 rebuilt. So direction 2 is for:

- a browser on a machine where the app isn't installed (a work laptop, a tablet, another person's machine);
- other people (layers 1 to 3), which direction 1 never serves: it is always the user's own SSH login.

**Where they share and where they differ:**

| | Direction 1 (corridor) | Direction 2 (browser) |
|---|---|---|
| Transport and encryption | SSH (system `ssh` or Tailscale SSH) | a tunnel (SSH, `tailscale serve`), a tailnet or VPN address, or plain HTTP on a LAN (read-only) |
| Authentication | SSH's | none (step 2), then the tailnet's, a password, OAuth |
| Who acts | the remote machine's user | the machine's user (tunnel), or a remote person (§6) |
| The operations | atm-lib, behind the corridor handler | atm-lib, behind the REST routes: **the same functions** |
| Where it runs on the remote | `atm service`, its socket (§5.2) | `atm service`, its HTTP listener |
| Listens on the network | never | only in step 2, on one named address |

## 8. Security: the entries for `docs/security-architecture.md`

Added by the build tasks that ship them, each with its checks:

- **I10, changed (step 1):** loopback `Host` and `Origin` on any port; names added with `--allow-host`, exact
  matches only. *Checks:* `serve.test.mjs` (a forwarded port accepted; a rebinding name still refused; an allowed name
  accepted; a pattern refused).
- **I37: a non-loopback listener only on the user's word, read-only for remote callers.** One named address, never
  `0.0.0.0`, `::` or a public one, given on each start and never saved or passed by a skill. Every write from a
  non-loopback peer is refused unless the caller is a person allowed to write (§6); the page says so. *Checks:*
  atm-api unit tests of the address and peer rules; `serve.test.mjs` on a second loopback address standing in for a
  remote one.
- **I38: a remote caller is a person or nobody** (§6): the identity from the first configured layer, the allowlist
  deciding read or write, the person recorded on what they write, an agent's form refused. *Checks:* atm-api's
  identity tests per layer (a fake `tailscaled`, a password store in a test folder); `serve.test.mjs` for each refusal.
- **I39: remote projects over corridor** (direction 1): the handler maps each call to the REST route's atm-lib
  function with its checks, acts as the SSH user, never as an agent; the socket is owner-only; replies are decoded
  strictly. This replaces atm over corridor §5's entry. *Checks:* the handler's tests against a fake atm-lib; the
  socket's mode; the `Local` transport's integration tests.
- **§1's tables:** the new actors (§3.1) and boundaries B8 to B10 (§3.2).

## 9. Questions to decide

1. **Direction 2's order:** step 1 (tunnels) first, then step 2's flag, then layer 1 (proposed)? Or the flag first,
   as ATM-IN-50 says?
2. **Direction 1's endpoint:** the Unix socket in `atm service` (proposed, §5.2), or a command endpoint (nothing
   running between connections, but `PATH` and a process per call)? And a login item for `atm service` later?
3. **Remote writes before authentication:** none (proposed: step 2 is read-only), or allowed behind the flag with a
   warning?
4. **What a remote listener serves:** every registered project (simplest), or one workspace's (`--workspace W`,
   proposed as part of step 2: sharing one workspace shouldn't share every project)?
5. **TLS:** none of atm's own until a password layer needs it off a tailnet (proposed); then user-provided
   certificates?
6. **OAuth:** keep it in the plan, or drop it until someone asks?
7. **The two older designs:** mark [atm over corridor](remote-bridge-design.md) §3 and §5 as replaced, and update
   [remote projects](remote-projects-design.md) §3.2, §3.3 and §11 in the first build task (proposed)?

## 10. Build tasks proposed, in order

Each a task through `/atm-create-tasks`, once this design is approved. Security entries go with the task that ships
them (§8).

**Direction 2:**

1. **Tunnels (step 1):** I10's loopback on any port; `--allow-host`; `atm service status` printing the `ssh -L`
   line; the guide (SSH forward, `tailscale serve`); I10's entry. *Small.*
2. **`--dangerously-accept-remote-connections <address>` (step 2):** the address rules, the second listener, remote
   writes refused, `whoami` saying read-only, the page's banner and hidden write controls, refused from an agent,
   `--workspace` if Q4 says so; I37, B8, the actors.
3. **Identity and allowlist, layer 1 (the tailnet):** `tailscaled`'s whois for a tailnet peer, `tailscale serve`'s
   headers on loopback, `atm service user allow`, writes recorded as the person, `--require-auth`; I38.
4. **Layer 2, a password store and sessions:** Argon2id, the sign-in page, the cookie, refused over plain HTTP; with
   TLS from user-provided certificates if Q5 says so.
5. **Layer 3, OAuth:** only if Q6 keeps it.

**Direction 1** (then [remote projects](remote-projects-design.md) §11's tasks, updated):

6. **The older designs updated** (Q7): atm over corridor's host program replaced by corridor 0.4's endpoint; remote
   projects' install step and route finding.
7. **`atm-corridor-protocol`:** the crate on corridor 0.4, `AtmProtocol` and its messages (atm over corridor §6),
   `cargo deny` for corridor and its dependencies.
8. **The remote side:** the handler over atm-lib for every call, sharing the REST routes' functions; `atm service`
   serving the socket (owner-only); subscriptions from its watcher; tests against a fake atm-lib; I39.
9. **The app's client:** one `corridor::Client` per machine, the app's commands answered for remote projects, the
   connection state as events, `EndpointUnavailable` shown as *atm isn't running there*; the `Local` transport's
   integration tests.
10. **Remote projects' screens and CLI:** [remote projects](remote-projects-design.md) §11's tasks 1 to 11, as
    updated by task 6.
11. **`atm service` at login** (if Q2 says so): a login item on macOS, a systemd user unit on Linux, `atm service
    install`/`uninstall`, the user's to run.

Tasks 1 and 7 can start at once. Task 2 waits on 1, task 3 on 2, and tasks 8 and 9 on 7.
