# A remote bridge over SSH, as a library crate (ATM-821)

**Status:** draft, in review. §11 lists the questions to settle; §12 the tasks it would
become. [Remote projects in the app](remote-projects-design.md) (ATM-822) builds on it.

## 1. In short

A Rust library for an app that talks to something on another machine. The app declares the messages it exchanges
with its remote side, and the library takes care of the rest:

- **connecting over SSH**, by one of two **routes** (§4.4): plain SSH with the user's own setup (keys, the agent,
  `~/.ssh/config`, known hosts), or **Tailscale**, where the tailnet already knows the machines, vouches for their
  host keys and approves the login, so there's nothing to set up;
- **a small host program** on the remote machine, built by the app from the library's host half: the library
  installs it, keeps it at the right version, and starts it;
- **one connection per machine** carrying many logical streams (calls, subscriptions, bytes), with flow control;
- **a dropped connection**: the library notices, backs off, reconnects, and tells the app what was lost.

The app writes neither SSH nor installer code. Its whole contract with the library is a protocol type and a handler.

```mermaid
flowchart LR
  subgraph local["The user's machine"]
    APP["App (atm's Tauri app)"] --> CL["bridge client<br/>(the library)"]
    CL -- "stdin / stdout pipes" --> SSH["ssh child process<br/>(OpenSSH)"]
  end
  subgraph remote["Remote machine"]
    SSHD["sshd, or tailscaled<br/>(Tailscale SSH)"] -- "the channel's stdin / stdout" --> HOST
    subgraph HOST["host program: one process per connection, no listening socket"]
      SERVE["bridge::host::serve<br/>(frames, streams, flow control)"] --> H["the app's Handler"]
      H --> LIB["atm-lib, linked in"]
    end
    LIB --> FILES[(".agentic-task-manager/<br/>and git, on disk")]
  end
  SSH == "one SSH exec channel: framed streams" ==> SSHD
```

The host side is **not a server**: no TCP or UDP port, no Unix socket, no daemon. It's a program that `sshd` starts
for the connection, talking frames on its standard input and output, and exiting when the connection ends (§3.4).

## 2. The model: herdr mobile

[herdr mobile](https://github.com/tuan3w/herdr-mobile) reaches [herdr](https://herdr.dev) on the user's machines from
a phone. Read from its published docs (`README.md`, `docs/HOST_PROTOCOL.md`, `rust/README.md`) on 2026-12-02:

| herdr mobile does | Lesson for the library |
|---|---|
| **One SSH exec channel per machine**, running `herdr-host serve`. It used to open a channel per command, which ran into sshd's `MaxSessions` and needed `python3`. | One channel, our own multiplexing on it. |
| **The helper is installed per exact version** (`~/.herdr-mobile/bin/herdr-host-<version>`). The start command exits 65 when the file is missing, and that is the only reason to install. A lost link is never a reason to reinstall. The helper keeps the 3 newest versions. | Same rule: version in the file name, "missing" as its own exit code, old versions pruned. |
| **The remote downloads the helper** from the app version's GitHub release, checks it against `SHA256SUMS`, runs it for `--version`, and renames it into place. Without it (no build for the CPU, offline, GitHub blocked), the app falls back to slower paths and says so. | Install is the weak spot: it needs curl and internet on the remote. §6 proposes uploading from the client instead. |
| **A magic preamble** (`\xFFHERDR-HOST/1\n`) before the first frame. The client skips whatever a login shell prints first, up to 64 KiB. stdout is moved to a private descriptor so a stray print can't corrupt a frame. | Same. |
| **Frames:** `len · kind · stream · payload`, with kinds HELLO, OPEN, MSG, DATA, CREDIT, END and RESET. Odd stream IDs belong to the client. There is a 1 MiB credit window per stream direction, and interactive frames go before bulk ones. | Same shape (§5). |
| **A HELLO each way:** the protocol version, the host (OS, CPU, user, home), and each service's availability with a reason. | Same. The app's own protocol name and version ride in it. |
| **Pipelined start:** the client sends HELLO, OPEN and its first request in one burst, which saves two round trips. | Same. |
| **Security:** the helper runs as the SSH user, never root. It opens no port and lives only as long as its channel. Every client string is validated. Its only writes are inside its own folder. Host keys are pinned on first use, and a changed key is a hard stop. | The library's own rules (§8). The app's handler decides what else the host program may do. |

herdr mobile is GPL-3.0 and atm is Apache-2.0. **We take the ideas from its docs, never its code.**

## 3. The crate's API

> [!NOTE]
> **What the library provides, and what is an example.** The code in this section is a sketch of the
> proposed API. Everything under `bridge::` is the **library's**: the `Protocol` and `Handle` traits, `Client`,
> `Target`, `HostProgram`, `host::serve`, `Ctx`, `EventSink`, `ByteSink`, `RemoteError` and the connection states.
> Everything else is **an example of what an app writes**, shown here for atm: `AtmBridge`, the `Call`, `Reply`,
> `Watch` and `Change` enums, and `Handler`. atm's real messages are designed in ATM-822, not here.

### 3.1 The protocol: one type the client and the host share

The library provides the `bridge::Protocol` trait. Each app implements it once, in a crate both halves depend on.
For example, atm's (an illustration, its real messages are ATM-822's):

```rust
use serde::{Deserialize, Serialize};

pub struct AtmBridge;

impl bridge::Protocol for AtmBridge {
    /// Names the host program and its folder; checked in the HELLO
    const NAME: &'static str = "atm";
    /// The app's own protocol version; both sides of one release always match (§6.3)
    const VERSION: u32 = 1;

    type Call = Call;        // a request with one answer
    type Reply = Reply;
    type Subscribe = Watch;  // a request with a stream of events
    type Event = Change;
}

#[derive(Serialize, Deserialize)]
pub enum Call { Projects, Tasks { project: String }, Document { project: String, path: String } }
#[derive(Serialize, Deserialize)]
pub enum Reply { Projects(Vec<ProjectSummary>), Tasks(TaskViews), Document(DocumentText) }
#[derive(Serialize, Deserialize)]
pub enum Watch { Project { project: String } }
#[derive(Serialize, Deserialize)]
pub enum Change { Tasks { etag: String }, Reviews, Inbox }
```

There are three kinds of stream, and they cover what atm and herdr need:

| Kind | Opened by | Shape | atm's example |
|---|---|---|---|
| **call** | client | one request, one reply, end | a project's tasks, a review, `atm task state` |
| **subscription** | client | one request, events until either side ends it | a project's changes (the `notify` watcher's events) |
| **bytes** | client | one request, then raw data with flow control, end | a large document or an image, a review's diff |

Host-initiated streams aren't needed: anything the host wants to say goes on a subscription the client opened.
[Appendix A](#appendix-a-atms-use-cases-over-the-bridge) runs every atm use case through these three kinds.

### 3.2 The client

`bridge::Client` is the library's. The app calls it with its own protocol type, here atm's example from §3.1:

```rust
let remote = bridge::Client::<AtmBridge>::builder(Target::ssh("hakan@build-box"))   // as `ssh` takes it: a ~/.ssh/config alias works
    // or Target::tailscale("build-box"): a machine in the user's tailnet (§4.4)
    .host_program(HostProgram::bundled(dir_with_one_binary_per_target))  // §6.1
    .connect()                              // returns at once; the connection comes up in the background
    .await?;

let mut state = remote.state();             // tokio::sync::watch: Connecting, Installing, Connected, Reconnecting, Offline, Failed (§7)
let reply = remote.call(Call::Tasks { project: id.clone() }).await?;   // Err(LinkLost) is retryable
let mut changes = remote.subscribe(Watch::Project { project: id }).await?;  // a Stream of Event | Resubscribed (§7.2)
let mut file = remote.bytes(Call::Document { .. }).await?;            // AsyncRead, with flow control
remote.close().await;
```

- **One `Client` per remote machine.** An app with five remote projects on two machines has two clients.
- **Async, on tokio**, which atm already uses (`atm service`, the app).
- **Errors** form a closed set: `LinkLost` (retryable), `HostKeyUnknown { fingerprint }`, `HostKeyChanged`,
  `AuthFailed`, `UnsupportedPlatform { os, arch }`, `InstallFailed { reason }`, `ProtocolMismatch`, `Remote(code,
  message)` from the handler, `TooLarge` and `Canceled`.

### 3.3 The host

The app builds its host program from the library's host half. `bridge::host::serve` and the `Handle` trait are the
library's. `Handler` and its bodies are the app's, here sketched for atm:

```rust
fn main() -> std::process::ExitCode {
    bridge::host::serve::<AtmBridge, _>(Handler::new())   // reads frames on stdin, writes on a private fd, exits when stdin ends
}

impl bridge::host::Handle<AtmBridge> for Handler {
    async fn call(&self, call: Call, ctx: &Ctx) -> Result<Reply, RemoteError> { … }
    async fn subscribe(&self, watch: Watch, sink: EventSink<Change>, ctx: &Ctx) -> Result<(), RemoteError> { … }
    async fn bytes(&self, call: Call, out: ByteSink, ctx: &Ctx) -> Result<(), RemoteError> { … }
}
```

`serve` handles the preamble, the HELLO, the streams, flow control, the size limits, the exit codes, and pruning old
versions. The handler sees typed requests, never bytes.

### 3.4 How the host side runs: a stdio program with the app's library linked in

**The transport on the host is the SSH channel's standard input and output.** `sshd` starts the host program for the
exec channel (`… serve`), and the program reads frames on stdin and writes them on stdout (moved to a private
descriptor, §5). It opens no port, listens on no socket, starts no daemon, and exits when stdin closes. One connection
is one process.

**Behind the handler, the app's own code runs in that process.** For atm, `Handler` calls **atm-lib directly**, the
same functions that answer the REST routes and the app's commands today (Appendix A). There is no second atm on the
remote to talk to. Watching a project for changes uses atm-lib's file watcher (`notify`) inside the same process.

**The options, and why this one:**

| Host-side API | How a request reaches atm | Remote needs | Verdict |
|---|---|---|---|
| **A stdio program linking atm-lib** (proposed) | frames on the SSH channel → `Handler` → atm-lib, in one process | a build of the host program for its OS and CPU | nothing running between connections, nothing listening, one code path for every route |
| A daemon on a Unix socket, the host program relaying to it (herdr's way) | frames → host program → the daemon's socket → the daemon | a daemon kept running, a socket path, `AF_UNIX` (named pipes on older Windows) | right for herdr, whose server already runs and owns the terminals. atm has no such daemon on a project's machine, and adding one buys nothing here |
| `atm service` (HTTP on `127.0.0.1`), reached through the host program or `ssh -L` | frames or a forwarded port → HTTP → atm-api → atm-lib | `atm service` installed and running, its session token, `AllowTcpForwarding` for `-L` | two protocols for one request, the browser's Origin and token checks to work around, and a port open on the remote |
| The `atm` CLI, one `ssh` command per call (`atm task list --json`) | a new exec channel and process for each request | atm installed on the remote | no subscriptions, a process start per call, and sshd's `MaxSessions`: what herdr moved away from |

herdr, read from its docs and those of the projects around it: `herdr server` owns its sessions and answers on a Unix
socket (`~/.config/herdr/herdr.sock`, newline-delimited JSON). herdr mobile's `herdr-host serve` is the same kind of
stdio program as proposed here, but it relays to that socket because herdr's state lives in that running server. atm's
state lives in files that atm-lib reads, so the host program can be atm itself.

**What this means for the remote's operating system.** Nothing in the design needs a socket API. The remote needs:

| Need | Linux | macOS | FreeBSD and others | Windows |
|---|---|---|---|---|
| An SSH server that runs exec commands with stdin and stdout | OpenSSH | OpenSSH (Remote Login) | OpenSSH | OpenSSH Server (a Windows feature) |
| A POSIX `sh` for the fixed start and install commands (§6.2) | yes | yes | yes | no: `cmd` or PowerShell, so a second set of commands |
| A build of the host program | musl, x86-64 and arm64 | the app's own targets, signed | possible, not built at first | possible |
| A file watcher for subscriptions | inotify | FSEvents | kqueue | `ReadDirectoryChangesW` |

So the first version supports **Linux and macOS** remotes. Windows remotes need only the second set of start and
install commands and a build, with no change to the wire or the handler (Q5). The *local* machine can be any of the
three, since each ships `ssh`.

**For a library user other than atm**, the same holds: the handler can link the app's library (as atm does), relay
to a local daemon's socket (as herdr would), or run a command. The bridge doesn't care, because its contract ends at
the `Handle` trait.

## 4. SSH: the system's `ssh`, behind a transport trait

**Proposed: run OpenSSH's `ssh`** as a child process, one per remote machine:

```text
ssh -T -o BatchMode=yes -o ServerAliveInterval=15 -o ServerAliveCountMax=3 -o StrictHostKeyChecking=yes \
    <target> 'exec "$HOME/.local/share/atm/bridge/atm-0.47.0" serve || exit $?'
```

| | System `ssh` (proposed) | A Rust SSH crate (`russh`) |
|---|---|---|
| The user's `~/.ssh/config` (aliases, `ProxyJump`, `Include`, `Match`, ports, identity files) | all of it, for free | parsed again by us, partly; `ProxyJump` and `Match` are real work |
| The agent, hardware keys (FIDO, Secure Enclave, 1Password's agent) | as the user's terminal does | the agent protocol only; each key type ours to support |
| Known hosts | OpenSSH's files, and our pinning on top (§4.2) | ours entirely |
| Platforms | macOS and Linux always have it; Windows 10 1809+ ships OpenSSH | everywhere, including a phone or a sandbox |
| Several channels, port forwarding | a new process each (or `ControlMaster`); we need only one | native |
| Password and keyboard-interactive (2FA) | needs `SSH_ASKPASS` wired to the app (§11, Q4) | native, with our own prompt |
| Dependencies | none | `russh` and its crypto crates: an approval and a `cargo deny` review |

A desktop app's users already have SSH set up for their terminal, and the app should reach every host their terminal
reaches. A phone app (herdr mobile) has no `ssh` binary, so it has to carry a library. **The `Transport` trait** keeps
that door open: the library talks to a `Transport` that opens one duplex byte stream to a command on the remote. The
first implementations:

- `SystemSsh`, as above;
- `Local`, which runs the host program as a child process with no SSH, for the tests and for the developer's own
  machine.

`russh` can be added later as a third, without touching the wire or the API.

### 4.1 Authentication

- **Keys and the agent only in the first version** (`BatchMode=yes`, so `ssh` never waits on a prompt the app can't
  show). A host that asks for a password fails with `AuthFailed`, and the app says to set up a key. It can show the
  public key to copy, as herdr mobile does.
- **atm stores no credentials.** Keys stay in `~/.ssh` and the agent, passphrases in the agent or the OS keychain
  through `ssh-agent`. The library holds no secret in memory, on disk, or in a log.

### 4.2 Known hosts: pinned on first use, a changed key is a hard stop

- `StrictHostKeyChecking=yes` always, so `ssh` never adds a key by itself.
- **An unknown host** fails with `HostKeyUnknown`. The library then reads the key with `ssh-keyscan` and gives the app
  its SHA256 fingerprint to show. Once the user confirms, it writes the key to the library's own known-hosts file
  (passed as a second `UserKnownHostsFile`), so the user's `~/.ssh/known_hosts` is never edited. A host already in the
  user's own file connects with no question.
- **A changed key** fails with `HostKeyChanged`. No reconnect, no "accept anyway" in the library. The app tells the
  user what to check, and the user removes the old key themselves.

### 4.3 One process, one channel

Everything goes over the one exec channel (§5), so there's no `ControlMaster` and no `MaxSessions` to run into. The
one exception is installing (§6.2), which runs `ssh` once more before `serve`.

### 4.4 Routes: plain SSH and Tailscale

[Tailscale SSH](https://tailscale.com/docs/features/tailscale-ssh) lets `tailscaled` on a machine answer SSH from
the tailnet itself. The tailnet's policy decides who may log in as whom. No key is copied, and no password is asked.
A rule in *check* mode also asks the user to sign in again in a browser, and then remembers that for a period (12
hours by default). The tailnet also knows each machine's name and its SSH host keys. So everything §4.1 and §4.2 ask
the user for, the tailnet already has.

**The abstraction: a route says how a machine is reached; the transport carries the bytes.** Both routes run the
same `SystemSsh` process and the same wire, so a Tailscale connection is an ordinary SSH exec channel. What differs
is four things, and a `Route` trait supplies them:

| | `OpenSsh` (§4.1, §4.2) | `Tailscale` |
|---|---|---|
| **Finding machines** | none: the user types a destination or a `~/.ssh/config` alias | `tailscale status --json`: the tailnet's machines, each marked online or not and with Tailscale SSH or not, for the app to offer in a list |
| **Trusting the host key** | pinned on first use, with the fingerprint confirmed by the user; a changed key is a hard stop | the keys the tailnet reports for that machine, written to a known-hosts file the library makes for this connection. No question, because the tailnet vouches for them, and a key the tailnet changes is accepted |
| **Logging in** | keys and the agent (`BatchMode=yes`) | the tailnet's identity: no key, no prompt |
| **What `ssh` prints on stderr** | errors, mapped to `AuthFailed`, `HostKeyUnknown`, … | the same, plus the **approval** banner of a check-mode rule (below) |

How the `Tailscale` route builds its command:

```text
ssh -T -o BatchMode=yes -o StrictHostKeyChecking=yes -o UserKnownHostsFile=<the tailnet's keys for this machine> \
    [-o ProxyCommand='tailscale nc %h %p'] <user>@<machine's MagicDNS name> '<the fixed start command>'
```

This is what `tailscale ssh` itself does, so the library doesn't depend on that command's own options. The
`ProxyCommand` is used only when `tailscaled` runs in userspace networking (no tunnel interface, so the machine's
tailnet address isn't reachable directly). `tailscale status` reports that mode. The `tailscale` CLI is found on
`PATH`, or in the macOS app's bundle (`/Applications/Tailscale.app/Contents/MacOS/Tailscale`). Without it, the
route reports `TailscaleUnavailable`, and plain SSH still works.

**Approval (check mode).** When a rule asks for a fresh sign-in, the server holds the login and prints a banner with
a URL. `ssh` waits, and `BatchMode` doesn't stop it, because nothing is prompted. The route reads the URL from
stderr, and the client enters a new state, **`AwaitingApproval { url }`** (§7.1). The app shows it ("Approve the
connection to build-box in your browser") with a button that opens it. Once the user approves, the login goes on by
itself, and for the policy's period later connections and reconnects need nothing. If the user doesn't approve, it
ends when the server gives up, as `AuthFailed` with the reason.

- **A machine on the tailnet that runs its own `sshd`** (Tailscale SSH off) is reached by the `OpenSsh` route at its
  MagicDNS name: keys, pinning and all. The tailnet's list still offers it, marked that way.
- **Other networks later** (a ZeroTier, a cloud provider's own SSH such as `gcloud compute ssh`) would be more
  `Route`s: each finds machines, vouches for keys or not, and builds an `ssh` command. Neither the wire nor the app's
  code changes.
- **What atm doesn't do:** it runs no Tailscale library inside the app (`tsnet` is Go), edits no tailnet policy, and
  asks for no Tailscale credentials. It uses the `tailscale` CLI and the daemon the user already runs.

> [!NOTE]
> The approval banner's text and the holding behavior are read from Tailscale's docs and from how headscale
> implements check mode. The Tailscale task (§12) checks them on a real tailnet before relying on them (§10).

## 5. The wire

The same shape as herdr's, written fresh:

- **Preamble:** the host writes `\xFFBRIDGE/1\n` first. The client skips up to 64 KiB before it (a login shell's
  motd), then fails, showing the first 200 bytes. The host moves its stdout to a private descriptor and points fd 1 at
  `/dev/null`, so a print in the handler can't corrupt the wire.
- **Frame:** `len: u32le` (everything after it) · `kind: u8` · `stream: u32le` · payload.

  | kind | | payload |
  |---|---|---|
  | `HELLO` | both, stream 0, first | JSON: `bridge` (the wire version), `app` (the protocol's `NAME` and `VERSION`), and from the host its version, OS, CPU, user and home |
  | `OPEN` | client | `{ "kind": "call" \| "subscribe" \| "bytes", "body": … }`; odd stream IDs, increasing |
  | `MSG` | both | one serialized value (a reply, an event) |
  | `DATA` | both | raw bytes (the `bytes` kind) |
  | `CREDIT` | both | `u32le`: more flow-control credit |
  | `END` | both | `{}` or `{ "error": { "code", "message", "retryable" } }` |
  | `RESET` | both | aborts both directions |

- **Serialization:** JSON (`serde_json`). It's readable in a trace, and it's what atm's views already are. Compression
  can come later, as a flag bit, if a measurement asks for it: over a desktop link the payloads are small.
- **Limits:** 4 MiB per `MSG`, 32 KiB per `DATA` frame, 64 open streams, a 1 MiB credit window per stream direction.
  Interactive streams (calls) go before bulk ones (bytes), so a download can't hold up `atm task state`.
- **Pipelined start:** the client writes HELLO, OPEN and the first request together.
- **Golden vectors** in the crate's tests fix the encoding.

## 6. The host program: built, installed, versioned, started

### 6.1 Built

The app builds its host program for each remote platform it supports, as part of its own release, and the library
finds the one for the remote's `uname -sm`:

| Remote | Target | Notes |
|---|---|---|
| Linux x86-64 | `x86_64-unknown-linux-musl` | static, so no glibc version to match |
| Linux arm64 | `aarch64-unknown-linux-musl` | static (a Raspberry Pi, Graviton) |
| macOS | `aarch64-apple-darwin`, `x86_64-apple-darwin` (or one universal binary) | signed with the app's identity, as the CLI is |
| Windows | not in the first version | (§11, Q5) |

`HostProgram` says where the binaries come from:

- `bundled(dir)`: in the app's own bundle, one per target. This is the simplest, but each binary adds a few MB to the
  app;
- `release { base_url, sums }`: downloaded once by the client from the app's release, checked against the release's
  `SHA256SUMS`, then cached;
- `existing { command }`: a program already installed on the remote (atm from Homebrew, say), used when its
  `--bridge-version` matches. Nothing is installed (§11, Q7).

### 6.2 Installed: uploaded by the client (proposed), not downloaded by the remote

```mermaid
sequenceDiagram
  participant C as Client
  participant R as Remote (ssh)
  C->>R: exec "$HOME/.local/share/atm/bridge/atm-0.47.0" serve
  R-->>C: exit 65 (missing)
  C->>R: ssh: uname -sm
  R-->>C: Linux aarch64
  C->>R: ssh: umask 077, mkdir -p, cat > atm-0.47.0.part   (the binary on stdin)
  C->>R: ssh: check sha256, chmod 700, run --version, mv into place
  C->>R: exec … serve
  R-->>C: \xFFBRIDGE/1 + HELLO
```

| | Uploaded by the client (proposed) | Downloaded by the remote (herdr's way) |
|---|---|---|
| Remote needs | `sh`, `uname`, `cat`, and `sha256sum` or `shasum` | the same, plus `curl` or `wget`, and access to GitHub |
| Air-gapped or locked-down hosts, GitHub blocked | works | falls back, or fails |
| What gets checked | the client checks its copy against the release's sums, then the remote checks the sum of what arrived | the remote checks against the sums it downloaded |
| Cost | the binary crosses the user's link once per version (a few MB) | the remote's link |

- **The commands are fixed strings in the library.** Only the version and the app's name go into them, and both must
  match `^[a-z0-9][a-z0-9.-]{0,63}$`. No path or string from the remote side is ever put into a command.
- **`.part`, then a rename**, so a cut upload leaves nothing half-installed. Running it once with `--version` before
  the rename catches a wrong architecture.
- **The install folder** is `$XDG_DATA_HOME/<app>/bridge/` (default `~/.local/share/<app>/bridge/`), mode 0700, files
  0700. On macOS the same path, not `~/Library`: it's a CLI-style tool reached over SSH.

### 6.3 Versioned

- **One file per version** (`<name>-<version>`), so two copies of the app at different versions on one machine each
  find their own. `serve` deletes all but the 3 most recently used at start.
- **Both sides of a release match:** the client starts exactly its own version. The HELLO still checks the wire
  version and the app's `NAME` and `VERSION`, so `existing` mode (and bugs) fail with `ProtocolMismatch`, never with a
  garbled message.

### 6.4 Started, and stopped

`serve` lives exactly as long as its channel: when stdin ends, it exits. It opens no port, starts nothing that stays,
and never asks for root. Exit codes: 0 when the client ends, 64 for bad usage, 65 when missing (the start command's
own), 70 for a protocol failure (the reason on stderr, which the client logs).

## 7. Connection states, dropping and reconnecting

### 7.1 States

```mermaid
stateDiagram-v2
  [*] --> Connecting
  Connecting --> Installing: exit 65
  Installing --> Connecting: installed
  Connecting --> Connected: HELLO
  Connecting --> AwaitingApproval: Tailscale check mode
  AwaitingApproval --> Connecting: approved
  AwaitingApproval --> Failed: not approved
  Connected --> Reconnecting: link lost
  Reconnecting --> Connecting: after a backoff
  Connecting --> Reconnecting: network error
  Connecting --> Failed: host key unknown or changed, auth failed, unsupported platform, install failed
  Reconnecting --> Offline: the app says stop, or no network
  Offline --> Connecting: the app says retry, or the network is back
  Failed --> Connecting: the app retries (after the user acted)
```

- `Installing` carries its progress (bytes uploaded), so the app can show it.
- `AwaitingApproval` carries the URL to open (Tailscale's check mode, §4.4). It never times out on the library's
  side: the server decides how long it holds the login.
- `Connected` carries the host's HELLO (OS, CPU, user, host name, versions).
- `Reconnecting` carries the attempt number and when the next one is. Backoff is 1 s, doubling to 60 s, with jitter.
  A network change the OS reports retries at once.
- **`Failed` never retries on its own.** Each of its reasons needs the user (confirm a key, fix a key, install a
  build).

### 7.2 What a drop costs

- **Calls in flight** fail with `LinkLost` (retryable). The library never resends a call itself, because it can't
  know which calls are safe to repeat. The app retries reads, and asks the user about a change whose result it
  doesn't know.
- **Subscriptions** are opened again by the library after the reconnect. Each stream then yields `Resubscribed`, so
  the app knows it missed events and reloads what it shows. atm's tasks have ETags, so a reload is cheap.
- **Detecting a drop:** `ServerAliveInterval` covers the TCP side. A `PING` call every 30 s while idle covers a host
  program that hangs.

## 8. Security

**The threat model in one line:** the remote machine is trusted as far as the user's SSH login to it is, and no
further. Its answers are data.

| Rule | How |
|---|---|
| No credentials stored | keys and passphrases stay with `ssh` and the agent (§4.1) |
| Host keys pinned on first use; a changed key is a hard stop | §4.2 (the `OpenSsh` route) |
| Over Tailscale, the tailnet is the trust anchor | the host keys and the login come from the user's own `tailscaled`, which the tailnet's control server authenticates; the library writes those keys only to a per-connection known-hosts file and never into the user's files (§4.4) |
| Output of `tailscale status` is data | a machine name goes into the `ssh` command only if it matches a host-name pattern (letters, digits, `-`, `.`), as one argument and never through a shell; the rest is shown, never acted on |
| The approval URL is only shown | `https:` only, with its host on screen. It opens in the user's browser on their click, and atm never fetches it |
| No command built from untrusted strings | the install and start commands are fixed; only a version and a name that match a strict pattern go in (§6.2) |
| What's installed is what was released | checksums checked before upload and again on the remote; `--version` run before the rename; a `.part` file until then (§6.2) |
| The host program can do only what its handler does | the library adds no generic exec, file or network service on the host. atm's handler, designed in ATM-822, is where atm decides (atm-lib's own operations, the same checks as the REST API) |
| The host program runs as the SSH user, opens no port, stays only as long as its channel | §6.4 |
| The client treats every frame as untrusted | typed decoding, the size and stream limits (§5), errors from a closed set; a reply never becomes a command, a path outside the project, or HTML without the dashboard's usual sanitizing |
| No port forwarding through the bridge | if an app ever needs one, it's SSH's own `-L`, so the server's `AllowTcpForwarding` still decides |

**The entry for `docs/security-architecture.md`**, added by the implementation task that ships the crate:

> **I-new: the SSH bridge.** A new entry point: the app runs `ssh` to remote hosts the user added, and a host program
> answers on one exec channel. Checks: host keys pinned, a changed key stops (test with a fake known-hosts file);
> install and start commands fixed (a unit test of the command strings and the version pattern); checksum before
> upload and on the remote (an install test against the `Local` transport); size and stream limits (wire tests); no
> credentials written (a test that the library writes nothing but its known-hosts files). Over Tailscale: host keys
> only from the tailnet, machine names checked against a pattern, the approval URL `https:` only and opened only on
> the user's click (the fake-CLI tests).

## 9. Where it lives

| | In this workspace (`crates/ssh-bridge`) | Its own repository (`solo-swe/ssh-bridge`), on crates.io |
|---|---|---|
| Iterating with ATM-822 | one PR changes both | two releases for each change |
| Other apps using it | by path or git dependency only | a normal dependency |
| atm's rules (layers, `cargo deny`, CI on three platforms) | apply automatically | set up again |

**Proposed: start in this workspace** as a crate with no atm dependency. A test checks it depends on no `atm-*` crate,
as the layer rule is checked. Move it to its own repository once the API holds, the way the skills went to
`solo-swe/skills` (ADR-002). The name is open (§11, Q3).

## 10. Tests

- **The wire:** golden vectors, frame limits, flow control (a sender that exceeds its credit is reset), interactive
  before bulk, the preamble behind 64 KiB of noise and past it. All in memory, over duplex pipes.
- **Host and client together** over the `Local` transport (no SSH): calls, subscriptions, bytes, a handler error, a
  host that exits mid-stream (`LinkLost`, then `Resubscribed`), a version mismatch.
- **Installing**, over `Local` with a temporary home: missing, uploaded, checked, a wrong checksum refused, a cut
  upload leaving only a `.part`, pruning to 3 versions.
- **Real SSH:** an OpenSSH server in a container (the pinned `linuxserver/openssh-server` image, by digest, or a
  Debian image with `openssh-server`), on Linux CI only. Covered: an unknown key gives a fingerprint, a confirmed key
  connects, a changed key stops, a password-only account fails with `AuthFailed`, the install over real `ssh`, a
  dropped connection (stopping the container) reconnects. macOS and Windows CI run everything but this.
- **The Tailscale route**, without a tailnet: a fake `tailscale` CLI that prints recorded `status --json` outputs
  (machines online and offline, with and without Tailscale SSH, userspace networking, no CLI at all), checking the
  machine list, the known-hosts file and the `ssh` command built for each. The approval banner is parsed from recorded
  stderr, including a URL that isn't `https:`, which is refused. The container's sshd, given the fake tailnet's host
  key, stands in for a Tailscale SSH server for the connection itself.
- **On a real tailnet, by hand, before the release that ships it:** connect with an accept rule, then with a check
  rule (approve once, then reconnect with no prompt), and through userspace networking. The result is written into
  the task. A headscale container could automate this later.

## 11. Open questions

1. **SSH:** the system's `ssh` (proposed, §4), or a Rust SSH library from the start?
2. **Installing:** uploaded by the client (proposed, §6.2), or downloaded by the remote as herdr does? And where the
   client gets the host binaries: bundled in the app, or downloaded from the release on first need?
3. **Where it lives and its name:** `crates/ssh-bridge` here first, then its own repository (proposed, §9)? And under
   which name?
4. **Password and 2FA hosts:** out of the first version (keys and the agent only), or wire `SSH_ASKPASS` to an app
   prompt now?
5. **Windows remotes:** out of the first version? (Windows as the *local* machine works, since it ships `ssh`.)
6. **The test sshd:** a container in Linux CI (proposed, §10). A new pinned image, or an in-process Rust
   SSH server as a dev-dependency?
7. **For atm (feeds ATM-822):** is the host program atm itself (`atm bridge serve`, a few MB larger, and `existing`
   mode can use a Homebrew atm) or a small `atm-host` built from atm-lib alone?
8. **Tailscale:** a second route in the first version, through the `tailscale` CLI and
   system `ssh` (proposed, §4.4)? Should a machine whose rule is in check mode show the approval in the app (proposed),
   or just fail with "approve it in a terminal"?

## 12. Implementation tasks (once the questions are settled)

1. **The crate and the wire:** framing, HELLO, streams, flow control, limits, golden vectors; the `Local` transport.
2. **The host half:** `serve`, the `Handle` trait, preamble and stdout handling, exit codes, pruning versions.
3. **The client half:** `Client`, calls, subscriptions, bytes, the connection states, reconnecting, `Resubscribed`.
4. **`SystemSsh` and the `Route` trait, with `OpenSsh`:** the `ssh` command, `BatchMode`, keep-alives, error
   mapping (auth, unknown and changed keys), the known-hosts file and fingerprint flow.
5. **The `Tailscale` route** (§4.4): finding the CLI, the machine list from `tailscale status --json`, the tailnet's
   host keys, the userspace `ProxyCommand`, the approval banner and `AwaitingApproval`; the fake-CLI tests, and the
   check by hand on a real tailnet.
6. **Installing:** platform detection, upload, checksums, `.part` and rename, `HostProgram` sources.
7. **The SSH test job:** the container, the real-SSH tests, Linux CI. This is CI work, so it's its own task.
8. **Security:** the entry in `docs/security-architecture.md` (§8) and its checks, the Tailscale rows included;
   `cargo deny` approval for any new crate.
9. **atm's protocol and handler**, and the app's side (the add-a-machine dialog with the tailnet's list, the approval
   prompt): from ATM-822's design.

## Appendix A. atm's use cases over the bridge

Every place the dashboard or the app reads or changes a project today, from the routes in
[multi-project-api.md](multi-project-api.md) §2 and the app's commands, mapped to the bridge stream that would carry it
for a project on another machine. The message names are illustrative (`Call::…`, `Watch::…`); ATM-822 designs the
real ones. On the host, each is answered by the same atm-lib function that answers the route and the app's command
today, so the rules (who may decide a review, which files may be read) stay in one place.

### A.1 Projects, search, stats and the timeline

| Use case | Today (route · app command) | Stream | Message (illustrative) |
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

### A.2 Documents and files

| Use case | Today | Stream | Message (illustrative) |
|---|---|---|---|
| The Documents page's list | `GET …/documents` (no path) · `project_documents` | call | `Call::Documents { project, q }` |
| A document in the viewer (Markdown, code, text; at most 1 MB) | `GET …/documents?path=` · `document` | call (fits one `MSG`) | `Call::Document { project, path }` |
| A file as a commit or tree has it (a review round's side) | `…/documents?path=&at=` · `document` | call; at a full object ID the client caches it for good, as the browser does | `Call::Document { project, path, at }` |
| An image (at most 5 MB) | `GET …/files?path=` · `file` | bytes | `Call::File { project, path, at }` |

### A.3 Code reviews

| Use case | Today | Stream | Message (illustrative) |
|---|---|---|---|
| The Reviews list | `GET …/reviews?q=&status=…` · `project_reviews` | call | `Call::Reviews { project, query }` |
| A review's page, one round or the change between two | `GET …/reviews/<CR>?round=&against=` · `project_review` | call; a page over 4 MiB (a huge diff) needs its file patches as bytes, which ATM-822 decides | `Call::Review { project, review, round, against }` |
| The user's drafts on a review | `GET …/reviews/<CR>/drafts` · `list_review_drafts` | call | `Call::ReviewDrafts { project, review }` |
| Opening, closing, the tasks it reviews, a decision, a comment, an edit or resolve, a reply, a poke, a draft added, changed or removed | `POST`/`PATCH`/`PUT`/`DELETE …/reviews/…` · `create_review`, `close_review`, `set_review_tasks`, `submit_review_decision`, `add_review_comment`, `update_review_comment`, `reply_to_review_comment`, `poke_review`, `add_review_draft`, `update_review_draft`, `remove_review_draft` | call each, **never resent by the library** after a drop (§7.2) | `Call::ReviewChange { project, review, change }` |
| A live review's page following the working copy | `subscribe_working_copy` | subscription | `Watch::WorkingCopy { project }` → `Change::WorkingCopy` |

### A.4 The inbox

| Use case | Today | Stream | Message (illustrative) |
|---|---|---|---|
| A project's inbox, by state, of the archive | `GET …/inbox?state=&archived=` · `project_inbox` | call, with the ETag | `Call::Inbox { project, state, archived }` |
| *Asked of you* | `GET …/inbox/asked` · `inbox_asked` | call | `Call::InboxAsked { project }` |
| An item added, edited, discarded or restored, a reply | `POST`/`PATCH …/inbox…` · `add_inbox_item`, `edit_inbox_item`, `decide_inbox_item`, `reply_inbox_item` | call each, never resent | `Call::InboxChange { project, change }` |

### A.5 Live changes

| Use case | Today | Stream | Message (illustrative) |
|---|---|---|---|
| A project's tasks, reviews, inbox or claims changed (the page refreshes what it shows) | the app's `subscribe_project`; the browser polls with ETags | subscription | `Watch::Project { project }` → `Change::Tasks { etag }`, `Change::Reviews`, `Change::Inbox`, `Change::Claims` |
| The machine's list of projects changed (one added, one gone missing) | the app's `subscribe_workspace` | subscription | `Watch::Projects` → `Change::Projects` |
| After a reconnect | — | the library resubscribes; each stream yields `Resubscribed`, and the page reloads with its ETags (cheap when nothing changed) | — |

### A.6 What stays on the user's machine

| Use case | Why it isn't a bridge call |
|---|---|
| Workspaces: which projects, local or remote, a workspace lists, and its look | the workspace file is the user's, on their machine (ADR-003). A remote project is an entry in it naming its machine and route; ATM-822 decides the entry's shape |
| The app's tabs, windows, settings, the last workspace opened | the app's own state |
| The dashboard page itself, Help, What's new, About | in the app's bundle |
| The Projects overview, board and agents across machines | the app merges the answers of each machine's client with the local projects; there is no cross-machine call |
| Show in Finder, open in an editor | a local action; for a remote project the app offers to copy the path, or opens the editor's remote mode if one is set up (ATM-822) |
| The server's identity check (`/__atm/whoami`) and the page's version check | replaced by the HELLO, which carries the host program's version (§5, §6.3) |

### A.7 What this shows

- **Every use case is a call, a subscription or a byte stream.** None needs the host to open a stream, and none needs
  anything beyond what atm-lib already answers.
- **Changes are calls**, and the library never resends one. After a drop the app reloads, and asks the user about a
  change whose result it didn't see.
- **Size:** everything fits the 4 MiB message limit but images (bytes) and an extreme review page, which ATM-822
  splits.
- **Agents aren't in this list.** They run on the remote machine with that machine's atm, as they do today. The
  bridge is how the app shows and acts on their projects, not how they work.
