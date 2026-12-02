# corridor: a Rust library for an app's link to its remote side over SSH

**Status:** draft, in review. §11 lists the open questions, §12 the implementation tasks. This document describes the
library on its own: it knows nothing of any app that uses it. How atm uses it is in
[atm over corridor](remote-bridge-design.md).

## 1. In short

corridor is a Rust library for an app that talks to something on another machine. The app declares the messages it
exchanges with its remote side, and corridor takes care of the rest:

- **connecting over SSH**, by one of two **routes** (§4.4): plain SSH with the user's own setup (keys, the agent,
  `~/.ssh/config`, known hosts), or **Tailscale**, where the tailnet already knows the machines, vouches for their
  host keys and approves the login, so there's nothing to set up;
- **a small host program** on the remote machine, built by the app from corridor's host half: corridor installs it,
  keeps it at the right version, and starts it;
- **one connection per machine** carrying many logical streams (calls, subscriptions, bytes), with flow control;
- **a dropped connection**: corridor notices, backs off, reconnects, and tells the app what was lost.

The app writes neither SSH nor installer code. Its whole contract with corridor is a protocol type and a handler.

```mermaid
flowchart LR
  subgraph local["The user's machine"]
    APP["The app"] --> CL["corridor::Client"]
    CL -- "stdin / stdout pipes" --> SSH["ssh child process<br/>(OpenSSH)"]
  end
  subgraph remote["Remote machine"]
    SSHD["sshd, or tailscaled<br/>(Tailscale SSH)"] -- "the channel's stdin / stdout" --> HOST
    subgraph HOST["host program: one process per connection, no listening socket"]
      SERVE["corridor::host::run<br/>(frames, streams, flow control)"] --> H["the app's Handler"]
    end
    H --> APPCODE["the app's own code:<br/>a library linked in, a daemon's socket, or a command"]
  end
  SSH == "one SSH exec channel: framed streams" ==> SSHD
```

The host side is **not a server**: no TCP or UDP port, no Unix socket, no daemon. It's a program that `sshd` starts
for the connection, talking frames on its standard input and output, and exiting when the connection ends (§3.4).

## 2. The model: herdr mobile

[herdr mobile](https://github.com/tuan3w/herdr-mobile) reaches [herdr](https://herdr.dev) on the user's machines from
a phone. Read from its published docs (`README.md`, `docs/HOST_PROTOCOL.md`, `rust/README.md`) on 2026-12-02:

| herdr mobile does | Lesson for corridor |
|---|---|
| **One SSH exec channel per machine**, running `herdr-host serve`. It used to open a channel per command, which ran into sshd's `MaxSessions` and needed `python3`. | One channel, our own multiplexing on it. |
| **The helper is installed per exact version** (`~/.herdr-mobile/bin/herdr-host-<version>`). The start command exits 65 when the file is missing, and that is the only reason to install. A lost link is never a reason to reinstall. The helper keeps the 3 newest versions. | Same rule: version in the file name, "missing" as its own exit code, old versions pruned. |
| **The remote downloads the helper** from the app version's GitHub release, checks it against `SHA256SUMS`, runs it for `--version`, and renames it into place. Without it (no build for the CPU, offline, GitHub blocked), the app falls back to slower paths and says so. | Install is the weak spot: it needs curl and internet on the remote. §6 proposes uploading from the client instead. |
| **A magic preamble** (`\xFFHERDR-HOST/1\n`) before the first frame. The client skips whatever a login shell prints first, up to 64 KiB. stdout is moved to a private descriptor so a stray print can't corrupt a frame. | Same. |
| **Frames:** `len · kind · stream · payload`, with kinds HELLO, OPEN, MSG, DATA, CREDIT, END and RESET. Odd stream IDs belong to the client. There is a 1 MiB credit window per stream direction, and interactive frames go before bulk ones. | Same shape (§5). |
| **A HELLO each way:** the protocol version, the host (OS, CPU, user, home), and each service's availability with a reason. | Same. The app's own protocol name and version ride in it. |
| **Pipelined start:** the client sends HELLO, OPEN and its first request in one burst, which saves two round trips. | Same. |
| **Security:** the helper runs as the SSH user, never root. It opens no port and lives only as long as its channel. Every client string is validated. Its only writes are inside its own folder. Host keys are pinned on first use, and a changed key is a hard stop. | corridor's own rules (§8). The app's handler decides what else the host program may do. |

herdr mobile is GPL-3.0 and corridor is to be Apache-2.0. **corridor takes the ideas from its docs, never its code.**

## 3. The API

> [!NOTE]
> **What corridor provides, and what is an example.** The code in this section is a sketch of the proposed API.
> Everything under `corridor::` is the **library's**: the `Protocol` and `Handle` traits, `Client`, `Target`,
> `HostProgram`, `host::run`, `Ctx`, `EventSink`, `ByteSink`, `RemoteError` and the connection states. Everything
> else is **an example of what an app writes**, for an imaginary notes app: `NotesLink`, the `Call`, `Reply`, `Watch`
> and `Change` enums, and `Handler`. The examples bind nothing.

### 3.1 The protocol: one type the client and the host share

corridor provides the `corridor::Protocol` trait. Each app implements it once, in a crate both halves depend on. For
example:

```rust
use serde::{Deserialize, Serialize};

pub struct NotesLink;

impl corridor::Protocol for NotesLink {
    /// Names the host program and its folder; checked in the HELLO
    const NAME: &'static str = "notes";
    /// The app's own protocol version; both sides of one release always match (§6.3)
    const VERSION: u32 = 1;

    type Call = Call;        // a request with one answer
    type Reply = Reply;
    type Subscribe = Watch;  // a request with a stream of events
    type Event = Change;
}

#[derive(Serialize, Deserialize)]
pub enum Call { Notebooks, Notes { notebook: String }, Attachment { note: String, name: String } }
#[derive(Serialize, Deserialize)]
pub enum Reply { Notebooks(Vec<Notebook>), Notes(Vec<Note>) }
#[derive(Serialize, Deserialize)]
pub enum Watch { Notebook { notebook: String } }
#[derive(Serialize, Deserialize)]
pub enum Change { NoteChanged { id: String }, NoteDeleted { id: String } }
```

There are three kinds of stream:

| Kind | Opened by | Shape | Example |
|---|---|---|---|
| **call** | client | one request, one reply, end | a notebook's notes; saving a note |
| **subscription** | client | one request, events until either side ends it | a notebook's changes, from a file watcher on the host |
| **bytes** | client | one request, then raw data with flow control, end | an attachment, a large file |

Host-initiated streams aren't needed: anything the host wants to say goes on a subscription the client opened.

### 3.2 The client

```rust
let remote = corridor::Client::<NotesLink>::builder(Target::ssh("me@build-box"))   // as `ssh` takes it: a ~/.ssh/config alias works
    // or Target::tailscale("build-box"): a machine in the user's tailnet (§4.4)
    .host_program(HostProgram::bundled(dir_with_one_binary_per_target))  // §6.1
    .connect()                              // returns at once; the connection comes up in the background
    .await?;

let mut state = remote.state();             // tokio::sync::watch: Connecting, Installing, AwaitingApproval, Connected, Reconnecting, Offline, Failed (§7)
let reply = remote.call(Call::Notes { notebook: id.clone() }).await?;   // Err(LinkLost) is retryable
let mut changes = remote.subscribe(Watch::Notebook { notebook: id }).await?;  // a Stream of Event | Resubscribed (§7.2)
let mut file = remote.bytes(Call::Attachment { .. }).await?;            // AsyncRead, with flow control
remote.close().await;
```

- **One `Client` per remote machine.** An app with five remote folders on two machines has two clients.
- **Async, on tokio.**
- **Errors** form a closed set: `LinkLost` (retryable), `HostKeyUnknown { fingerprint }`, `HostKeyChanged`,
  `AuthFailed`, `TailscaleUnavailable`, `UnsupportedPlatform { os, arch }`, `InstallFailed { reason }`,
  `ProtocolMismatch`, `Remote(code, message)` from the handler, `TooLarge` and `Canceled`.

### 3.3 The host

The app builds its host program from corridor's host half. `corridor::host::run` and the `Handle` trait are the
library's; `Handler` and its bodies are the app's:

```rust
fn main() -> std::process::ExitCode {
    corridor::host::run::<NotesLink, _>(Handler::new())   // reads frames on stdin, writes on a private fd, exits when stdin ends
}

impl corridor::host::Handle<NotesLink> for Handler {
    async fn call(&self, call: Call, ctx: &Ctx) -> Result<Reply, RemoteError> { … }
    async fn subscribe(&self, watch: Watch, sink: EventSink<Change>, ctx: &Ctx) -> Result<(), RemoteError> { … }
    async fn bytes(&self, call: Call, out: ByteSink, ctx: &Ctx) -> Result<(), RemoteError> { … }
}
```

`run` is the program's main loop on stdin and stdout, not a server: it handles the preamble, the HELLO, the streams,
flow control, the size limits, the exit codes, and pruning old versions, and returns when stdin ends. The handler sees
typed requests, never bytes.

### 3.4 How the host side runs: a stdio program

**The transport on the host is the SSH channel's standard input and output.** `sshd` starts the host program for the
exec channel (`<program> corridor`), and the program reads frames on stdin and writes them on stdout (moved to a private
descriptor, §5). It opens no port, listens on no socket, starts no daemon, and exits when stdin closes. One connection
is one process.

**Behind the handler, the app decides how its request is answered.** corridor's contract ends at the `Handle` trait:

| The handler… | Fits an app whose state… | Example |
|---|---|---|
| **calls the app's library, linked into the host program** | lives in files or a database the library reads | a notes app reading its notebooks folder |
| **relays to a daemon's local socket** | lives in a server that keeps running | herdr: `herdr-host serve` relays to `herdr server`'s Unix socket (`~/.config/herdr/herdr.sock`, newline-delimited JSON), because the terminals live in that server |
| **runs a command and returns its output** | is reached through a CLI | a wrapper around an existing tool's `--json` output |

Rejected for corridor itself: the host program as a network server (a TCP port on the remote, its own authentication,
a firewall's say), and one SSH command per request (a process per call, no subscriptions, sshd's `MaxSessions`, the
way herdr moved away from).

**What this means for the remote's operating system.** Nothing in corridor needs a socket API. The remote needs:

| Need | Linux | macOS | FreeBSD and others | Windows |
|---|---|---|---|---|
| An SSH server that runs exec commands with stdin and stdout | OpenSSH | OpenSSH (Remote Login) | OpenSSH | OpenSSH Server (a Windows feature) |
| A POSIX `sh` for the fixed start and install commands (§6.2) | yes | yes | yes | no: `cmd` or PowerShell, so a second set of commands |
| A build of the app's host program | musl, x86-64 and arm64 | the app's own targets, signed | possible | possible |
| A file watcher, if the app's subscriptions use one | inotify | FSEvents | kqueue | `ReadDirectoryChangesW` |

So the first version supports **Linux and macOS** remotes. A Windows remote needs only the second set of start and
install commands and a build, with no change to the wire or the API (Q5). The *local* machine can be any of the
three, since each ships `ssh`.

## 4. SSH: the system's `ssh`, behind a transport trait

**Proposed: run OpenSSH's `ssh`** as a child process, one per remote machine:

```text
ssh -T -o BatchMode=yes -o ServerAliveInterval=15 -o ServerAliveCountMax=3 -o StrictHostKeyChecking=yes \
    <target> 'exec "$HOME/.local/share/<app>/corridor/<app>-<version>" corridor || exit $?'
```

| | System `ssh` (proposed) | A Rust SSH crate (`russh`) |
|---|---|---|
| The user's `~/.ssh/config` (aliases, `ProxyJump`, `Include`, `Match`, ports, identity files) | all of it, for free | parsed again by corridor, partly; `ProxyJump` and `Match` are real work |
| The agent, hardware keys (FIDO, Secure Enclave, 1Password's agent) | as the user's terminal does | the agent protocol only; each key type corridor's to support |
| Known hosts | OpenSSH's files, and corridor's pinning on top (§4.2) | corridor's entirely |
| Platforms | macOS and Linux always have it; Windows 10 1809+ ships OpenSSH | everywhere, including a phone or a sandbox |
| Several channels, port forwarding | a new process each (or `ControlMaster`); corridor needs only one | native |
| Password and keyboard-interactive (2FA) | needs `SSH_ASKPASS` wired to the app (Q4) | native, with the app's own prompt |
| Dependencies | none | `russh` and its crypto crates |

A desktop app's users already have SSH set up for their terminal, and the app should reach every host their terminal
reaches. A phone app has no `ssh` binary, so it has to carry a library. **The `Transport` trait** keeps that door
open: corridor talks to a `Transport` that opens one duplex byte stream to a command on the remote. The first
implementations:

- `SystemSsh`, as above;
- `Local`, which runs the host program as a child process with no SSH, for tests and for the developer's own machine.

`russh` can be added later as a third, without touching the wire or the API. It's what a mobile client needs (no
`ssh` binary, keys in the platform's keychain), so the API keeps no assumption that `ssh` or `~/.ssh` exists (Q1).

### 4.1 Authentication

- **Keys and the agent only in the first version** (`BatchMode=yes`, so `ssh` never waits on a prompt the app can't
  show). A host that asks for a password fails with `AuthFailed`, and the app can say to set up a key and show the
  public key to copy.
- **corridor stores no credentials.** Keys stay in `~/.ssh` and the agent, passphrases in the agent or the OS keychain
  through `ssh-agent`. corridor holds no secret in memory, on disk, or in a log.

### 4.2 Known hosts: pinned on first use, a changed key is a hard stop

- `StrictHostKeyChecking=yes` always, so `ssh` never adds a key by itself.
- **An unknown host** fails with `HostKeyUnknown`. corridor then reads the key with `ssh-keyscan` and gives the app its
  SHA256 fingerprint to show. Once the user confirms, it writes the key to corridor's own known-hosts file (passed as
  a second `UserKnownHostsFile`), so the user's `~/.ssh/known_hosts` is never edited. A host already in the user's own
  file connects with no question.
- **A changed key** fails with `HostKeyChanged`. No reconnect, and no "accept anyway" in corridor. The app tells the
  user what to check, and the user removes the old key themselves.

### 4.3 One process, one channel

Everything goes over the one exec channel (§5), so there's no `ControlMaster` and no `MaxSessions` to run into. The
one exception is installing (§6.2), which runs `ssh` once more before the host program starts.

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
| **Trusting the host key** | pinned on first use, with the fingerprint confirmed by the user; a changed key is a hard stop | the keys the tailnet reports for that machine, written to a known-hosts file corridor makes for this connection. No question, because the tailnet vouches for them, and a key the tailnet changes is accepted |
| **Logging in** | keys and the agent (`BatchMode=yes`) | the tailnet's identity: no key, no prompt |
| **What `ssh` prints on stderr** | errors, mapped to `AuthFailed`, `HostKeyUnknown`, … | the same, plus the **approval** banner of a check-mode rule (below) |

How the `Tailscale` route builds its command:

```text
ssh -T -o BatchMode=yes -o StrictHostKeyChecking=yes -o UserKnownHostsFile=<the tailnet's keys for this machine> \
    [-o ProxyCommand='tailscale nc %h %p'] <user>@<machine's MagicDNS name> '<the fixed start command>'
```

This is what `tailscale ssh` itself does, so corridor doesn't depend on that command's own options. The
`ProxyCommand` is used only when `tailscaled` runs in userspace networking (no tunnel interface, so the machine's
tailnet address isn't reachable directly). `tailscale status` reports that mode. The `tailscale` CLI is found on
`PATH`, or in the macOS app's bundle (`/Applications/Tailscale.app/Contents/MacOS/Tailscale`). Without it, the route
reports `TailscaleUnavailable`, and plain SSH still works.

**Approval (check mode).** When a rule asks for a fresh sign-in, the server holds the login and prints a banner with
a URL. `ssh` waits, and `BatchMode` doesn't stop it, because nothing is prompted. The route reads the URL from
stderr, and the client enters a new state, **`AwaitingApproval { url }`** (§7.1), for the app to show with a button
that opens it. Once the user approves, the login goes on by itself, and for the policy's period later connections and
reconnects need nothing. If the user doesn't approve, it ends when the server gives up, as `AuthFailed` with the
reason.

- **Without the `tailscale` CLI** (a phone, where the Tailscale app gives the network but no CLI): the route has no
  machine list and no tailnet host keys. Machines are typed by their MagicDNS name, host keys are pinned on first use
  as with `OpenSsh`, and login and approval work the same, over an in-library transport (`russh`, §4).
- **A machine on the tailnet that runs its own `sshd`** (Tailscale SSH off) is reached by the `OpenSsh` route at its
  MagicDNS name: keys, pinning and all. The tailnet's list still offers it, marked that way.
- **Other networks later** (a ZeroTier, a cloud provider's own SSH such as `gcloud compute ssh`) would be more
  `Route`s: each finds machines, vouches for keys or not, and builds an `ssh` command. Neither the wire nor the app's
  code changes.
- **What corridor doesn't do:** it runs no Tailscale library inside the app (`tsnet` is Go), edits no tailnet policy,
  and asks for no Tailscale credentials. It uses the `tailscale` CLI and the daemon the user already runs.

> [!NOTE]
> The approval banner's text and the holding behavior are read from Tailscale's docs and from how headscale
> implements check mode. The Tailscale task (§12) checks them on a real tailnet before relying on them (§10).

## 5. The wire

The same shape as herdr's, written fresh:

- **Preamble:** the host writes `\xFFCORRIDOR/1\n` first. The client skips up to 64 KiB before it (a login shell's
  motd), then fails, showing the first 200 bytes. The host moves its stdout to a private descriptor and points fd 1 at
  `/dev/null`, so a print in the handler can't corrupt the wire.
- **Frame:** `len: u32le` (everything after it) · `kind: u8` · `stream: u32le` · payload.

  | kind | | payload |
  |---|---|---|
  | `HELLO` | both, stream 0, first | JSON: `corridor` (the wire version), `app` (the protocol's `NAME` and `VERSION`), and from the host its version, OS, CPU, user and home |
  | `OPEN` | client | `{ "kind": "call" \| "subscribe" \| "bytes", "body": … }`; odd stream IDs, increasing |
  | `MSG` | both | one serialized value (a reply, an event) |
  | `DATA` | both | raw bytes (the `bytes` kind) |
  | `CREDIT` | both | `u32le`: more flow-control credit |
  | `END` | both | `{}` or `{ "error": { "code", "message", "retryable" } }` |
  | `RESET` | both | aborts both directions |

- **Serialization:** JSON (`serde_json`), readable in a trace. Compression can come later, as a flag bit, if a
  measurement asks for it.
- **Limits:** 4 MiB per `MSG`, 32 KiB per `DATA` frame, 64 open streams, a 1 MiB credit window per stream direction.
  Interactive streams (calls) go before bulk ones (bytes), so a download can't hold up a call.
- **Pipelined start:** the client writes HELLO, OPEN and the first request together.
- **Golden vectors** in the crate's tests fix the encoding.

## 6. The host program: built, installed, versioned, started

### 6.1 Built

The app builds its host program for each remote platform it supports, as part of its own release, and corridor finds
the one for the remote's `uname -sm`:

| Remote | Target | Notes |
|---|---|---|
| Linux x86-64 | `x86_64-unknown-linux-musl` | static, so no glibc version to match |
| Linux arm64 | `aarch64-unknown-linux-musl` | static (a Raspberry Pi, Graviton) |
| macOS | `aarch64-apple-darwin`, `x86_64-apple-darwin` (or one universal binary) | signed with the app's identity |
| Windows | not in the first version | (Q5) |

`HostProgram` says where the binaries come from:

- `bundled(dir)`: in the app's own bundle, one per target. The simplest, but each binary adds a few MB to the app;
- `release { base_url, sums }`: downloaded once by the client from the app's release, checked against the release's
  `SHA256SUMS`, then cached;
- `existing { command }`: a program already installed on the remote (from a package manager, say), used when its
  `--corridor-version` matches. Nothing is installed.

### 6.2 Installed: uploaded by the client (proposed), not downloaded by the remote

```mermaid
sequenceDiagram
  participant C as Client
  participant R as Remote (ssh)
  C->>R: exec "$HOME/.local/share/notes/corridor/notes-1.4.0" corridor
  R-->>C: exit 65 (missing)
  C->>R: ssh: uname -sm
  R-->>C: Linux aarch64
  C->>R: ssh: umask 077, mkdir -p, cat > notes-1.4.0.part   (the binary on stdin)
  C->>R: ssh: check sha256, chmod 700, run --version, mv into place
  C->>R: exec … corridor
  R-->>C: \xFFCORRIDOR/1 + HELLO
```

| | Uploaded by the client (proposed) | Downloaded by the remote (herdr's way) |
|---|---|---|
| Remote needs | `sh`, `uname`, `cat`, and `sha256sum` or `shasum` | the same, plus `curl` or `wget`, and access to the release's host |
| Air-gapped or locked-down hosts | works | falls back, or fails |
| What gets checked | the client checks its copy against the release's sums, then the remote checks the sum of what arrived | the remote checks against the sums it downloaded |
| Cost | the binary crosses the user's link once per version (a few MB) | the remote's link |

- **The commands are fixed strings in corridor.** Only the version and the app's name go into them, and both must
  match `^[a-z0-9][a-z0-9.-]{0,63}$`. No path or string from the remote side is ever put into a command.
- **`.part`, then a rename**, so a cut upload leaves nothing half-installed. Running it once with `--version` before
  the rename catches a wrong architecture.
- **The install folder** is `$XDG_DATA_HOME/<app>/corridor/` (default `~/.local/share/<app>/corridor/`), mode 0700,
  files 0700. On macOS the same path, not `~/Library`: it's a CLI-style tool reached over SSH.

### 6.3 Versioned

- **One file per version** (`<app>-<version>`), so two copies of the app at different versions on one machine each
  find their own. `run` deletes all but the 3 most recently used at start.
- **Both sides of a release match:** the client starts exactly its own version. The HELLO still checks the wire
  version and the app's `NAME` and `VERSION`, so `existing` mode (and bugs) fail with `ProtocolMismatch`, never with a
  garbled message.

### 6.4 Started, and stopped

The host program lives exactly as long as its channel: when stdin ends, it exits. It opens no port, starts nothing that stays,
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
- `AwaitingApproval` carries the URL to open (§4.4). It never times out on corridor's side: the server decides how
  long it holds the login.
- `Connected` carries the host's HELLO (OS, CPU, user, host name, versions).
- `Reconnecting` carries the attempt number and when the next one is. Backoff is 1 s, doubling to 60 s, with jitter.
  A network change the OS reports retries at once.
- **`Failed` never retries on its own.** Each of its reasons needs the user (confirm a key, fix a key, install a
  build).

### 7.2 What a drop costs

- **Calls in flight** fail with `LinkLost` (retryable). corridor never resends a call itself, because it can't know
  which calls are safe to repeat. The app retries reads, and asks the user about a change whose result it doesn't
  know.
- **Subscriptions** are opened again by corridor after the reconnect. Each stream then yields `Resubscribed`, so the
  app knows it missed events and reloads what it shows.
- **Detecting a drop:** `ServerAliveInterval` covers the TCP side. A `PING` call every 30 s while idle covers a host
  program that hangs.

## 8. Security

**The threat model in one line:** the remote machine is trusted as far as the user's SSH login to it is, and no
further. Its answers are data.

| Rule | How |
|---|---|
| No credentials stored | keys and passphrases stay with `ssh` and the agent (§4.1) |
| Host keys pinned on first use; a changed key is a hard stop | §4.2 (the `OpenSsh` route) |
| Over Tailscale, the tailnet is the trust anchor | the host keys and the login come from the user's own `tailscaled`, which the tailnet's control server authenticates; corridor writes those keys only to a per-connection known-hosts file and never into the user's files (§4.4) |
| Output of `tailscale status` is data | a machine name goes into the `ssh` command only if it matches a host-name pattern (letters, digits, `-`, `.`), as one argument and never through a shell; the rest is handed to the app as data |
| The approval URL is only handed over | `https:` only; corridor never fetches it, and the app opens it on the user's click |
| No command built from untrusted strings | the install and start commands are fixed; only a version and a name that match a strict pattern go in (§6.2) |
| What's installed is what was released | checksums checked before upload and again on the remote; `--version` run before the rename; a `.part` file until then (§6.2) |
| The host program can do only what its handler does | corridor adds no generic exec, file or network service on the host |
| The host program runs as the SSH user, opens no port, stays only as long as its channel | §6.4 |
| The client treats every frame as untrusted | typed decoding, the size and stream limits (§5), errors from a closed set |
| No port forwarding through corridor | if an app ever needs one, it's SSH's own `-L`, so the server's `AllowTcpForwarding` still decides |

The crate's README carries these rules as its security section, with the tests that check each (§10).

## 9. Name and repository

**corridor**: a passage between two places, with many doors along it, as one connection carries many streams.
Checked on 2026-12-02: no crate named `corridor` on crates.io, and no `solo-swe/corridor` repository on GitHub. Other
names considered: `skybridge` (also free on crates.io, but the name of an Apple feature), `tether` and `gangway`
(both taken on crates.io).

| | In atm's workspace first (`crates/corridor`) | Its own repository (`solo-swe/corridor`) from the start |
|---|---|---|
| Iterating with atm's use of it | one PR changes both | a corridor change, then atm's dependency moves |
| Other apps using it | by path or git dependency only | a normal dependency once published |
| Rules (`cargo deny`, CI on three platforms) | atm's apply automatically | set up again, from atm's as a template |
| No dependency on any app | checked by a test (it depends on no `atm-*` crate) | true by construction |

**Proposed: its own repository from the start**, `solo-swe/corridor`, Apache-2.0, with CI on Linux, macOS and Windows
and `cargo deny` as atm has them. atm depends on it by git, pinned to a commit, until corridor 0.1.0 is published on
crates.io (once tasks 1 to 4 in §12 are in). Creating the repository and publishing the crate are the maintainer's.

## 10. Tests

- **The wire:** golden vectors, frame limits, flow control (a sender that exceeds its credit is reset), interactive
  before bulk, the preamble behind 64 KiB of noise and past it. All in memory, over duplex pipes.
- **Host and client together** over the `Local` transport (no SSH), with a test protocol: calls, subscriptions,
  bytes, a handler error, a host that exits mid-stream (`LinkLost`, then `Resubscribed`), a version mismatch.
- **Installing**, over `Local` with a temporary home: missing, uploaded, checked, a wrong checksum refused, a cut
  upload leaving only a `.part`, pruning to 3 versions.
- **Real SSH:** an OpenSSH server in a container (a pinned image, by digest), on Linux CI only. Covered: an unknown
  key gives a fingerprint, a confirmed key connects, a changed key stops, a password-only account fails with
  `AuthFailed`, the install over real `ssh`, a dropped connection (stopping the container) reconnects. macOS and
  Windows CI run everything but this.
- **The Tailscale route**, without a tailnet: a fake `tailscale` CLI that prints recorded `status --json` outputs
  (machines online and offline, with and without Tailscale SSH, userspace networking, no CLI at all), checking the
  machine list, the known-hosts file and the `ssh` command built for each. The approval banner is parsed from recorded
  stderr, including a URL that isn't `https:`, which is refused. The container's sshd, given the fake tailnet's host
  key, stands in for a Tailscale SSH server for the connection itself.
- **On a real tailnet, by hand, before the first release that has the route:** connect with an accept rule, then
  with a check rule (approve once, then reconnect with no prompt), and through userspace networking. A headscale
  container could automate this later.

## 11. Open questions

1. **SSH:** the system's `ssh` (proposed, §4), or a Rust SSH library from the start?
2. **Installing:** uploaded by the client (proposed, §6.2), or downloaded by the remote as herdr does?
3. **Name and repository:** `corridor`, in its own repository from the start (proposed, §9)?
4. **Password and 2FA hosts:** out of the first version (keys and the agent only), or wire `SSH_ASKPASS` to an app
   prompt now?
5. **Windows remotes:** out of the first version? (Windows as the *local* machine works, since it ships `ssh`.)
6. **The test sshd:** a container in Linux CI (proposed, §10), or an in-process Rust SSH server as a dev-dependency?
7. **Tailscale:** a second route in the first version, through the `tailscale` CLI and system `ssh` (proposed,
   §4.4), with check mode handed to the app as `AwaitingApproval`?

## 12. Implementation tasks

In `solo-swe/corridor`, tracked in atm's task list with the label `corridor` until the repository has its own:

1. **The repository:** Cargo project, license, README, CI on three platforms, `cargo deny`.
2. **The wire:** framing, HELLO, streams, flow control, limits, golden vectors; the `Local` transport.
3. **The host half:** `run`, the `Handle` trait, preamble and stdout handling, exit codes, pruning versions.
4. **The client half:** `Client`, calls, subscriptions, bytes, the connection states, reconnecting, `Resubscribed`.
5. **`SystemSsh` and the `Route` trait, with `OpenSsh`:** the `ssh` command, `BatchMode`, keep-alives, error
   mapping (auth, unknown and changed keys), the known-hosts file and fingerprint flow.
6. **The `Tailscale` route** (§4.4): finding the CLI, the machine list, the tailnet's host keys, the userspace
   `ProxyCommand`, the approval banner and `AwaitingApproval`; the fake-CLI tests, and the check by hand on a real
   tailnet.
7. **Installing:** platform detection, upload, checksums, `.part` and rename, `HostProgram` sources.
8. **The SSH test job:** the container and the real-SSH tests in Linux CI. CI work, so its own task.
9. **The README's security section** (§8) with the test behind each rule, and 0.1.0 published.
