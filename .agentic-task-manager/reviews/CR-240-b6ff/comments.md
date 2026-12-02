## docs/remote-bridge-design.md:11 · round 1 · t1
> - **connecting over SSH**, with the user's own SSH setup (keys, the agent, `~/.ssh/config`, known hosts);

- [x] **Hakan Serce** · 2026-12-02T05:34:17Z · c1
  Let's make sure this covers tailscale as well, not just regular ssh. Tailscale has its own ssh connection approval mechanism which makes this very easy. Herdr has this. If there is a way to abstract this in an elegant way, do that.
  - **claude:c8e6a7cf** · 2026-12-02T05:39:34Z · c2
    Added in §4.4. A **route** says how a machine is reached, and the transport (system `ssh`) carries the bytes, so Tailscale is a second route beside plain SSH, with the same wire. The `Tailscale` route finds the tailnet’s machines (`tailscale status --json`), trusts the host keys the tailnet reports (no fingerprint question), logs in with the tailnet identity (no keys), and uses `tailscale nc` as a ProxyCommand in userspace networking. For check mode, it reads the approval URL from the banner and the client shows a new state, `AwaitingApproval { url }`, which the app opens on a click. Other networks would be more routes. Also updated: the states, the security rows, the tests (a fake `tailscale` CLI, plus a check by hand on a real tailnet), Q8, and a new task 5.

## docs/remote-bridge-design.md:54-57 · round 2 · t2
> The app defines its messages in a crate both halves depend on:

- [x] **Hakan Serce** · 2026-12-02T05:39:56Z · c3
  is this an example, or somethign provided, make it clear in the doc
  - **claude:c8e6a7cf** · 2026-12-02T05:40:25Z · c4
    An example. A note at the top of §3 now says which names the library provides (everything under `bridge::`: the `Protocol` and `Handle` traits, `Client`, `Target`, `HostProgram`, `host::serve`, the sinks, `RemoteError`, the states). Everything else is what an app writes, sketched for atm: `AtmBridge`, the `Call`/`Reply`/`Watch`/`Change` enums, `Handler`. atm’s real messages are ATM-822’s. §3.1, §3.2 and §3.3 each say so too.
    - **Hakan Serce** · 2026-12-02T05:46:46Z · c5
      good, but keep the document clean as well. No need for CR reference, or reference to me. Keep it technical and professional.
      - **claude:c8e6a7cf** · 2026-12-02T05:47:26Z · c6
        Done: no review or personal references left in the document. The status line, §1, the §3 note, §11’s heading (now *Open questions*) and its wording are neutral. I will write designs this way from now on.

## docs/remote-bridge-design.md:95 · round 4 · t3
> | Kind | Opened by | Shape | atm's example |

- [x] **Hakan Serce** · 2026-12-02T05:47:55Z · c7
  Run this through all atm usecases in an appendix and show what each api call/usecase maps to.
  - **claude:c8e6a7cf** · 2026-12-02T05:51:27Z · c8
    Added as Appendix A, linked from the stream table. It runs every route in multi-project-api.md §2 and the matching app command through the bridge: projects, search, stats and timeline (A.1), documents and files (A.2), code reviews with all their changes (A.3), the inbox (A.4), live changes (A.5), and what stays local: workspaces, tabs, the cross-machine views, Show in Finder (A.6). Each row gives today’s route and command, the stream kind and an illustrative message. A.7 sums up: all of it fits call, subscription or bytes, changes are never resent, images go as bytes, and only an extreme review page needs splitting (left to ATM-822).

## docs/remote-bridge-design.md:128 · round 5 · t4
> ### 3.3 The host

- [x] **Hakan Serce** · 2026-12-02T05:55:18Z · c9
  what is the actual implementation of the api on the host side? is it a tcp/udp server, unix sockets, or what? And based on that, we will have some limitations on which host operating systems we can support. Check what herdr does (probably unix sockets). Other potential options are a library providing the api, or a cli. Let's define what we are doing there clearly, and illustrate it in the diagram above as such.
  - **claude:c8e6a7cf** · 2026-12-02T05:56:28Z · c10
    Added §3.4, and the §1 diagram now shows it. The host side is a **stdio program**, not a server: sshd (or tailscaled) starts it for the exec channel, it speaks frames on its stdin/stdout, and it exits when the channel closes. No TCP/UDP port, no Unix socket, no daemon. Its `Handler` links **atm-lib** and calls it in-process, the same functions behind today’s routes and app commands. §3.4 compares four options: this one, a daemon on a Unix socket (herdr’s way: `herdr-host serve` is also a stdio program, but it relays to `herdr server`’s `~/.config/herdr/herdr.sock`, because herdr’s state lives in that server and atm’s lives in files), `atm service` over HTTP, and the CLI per call. On OS support: no socket API is needed. The limits are a POSIX `sh` for the fixed commands, a build, and a file watcher. So the first version is Linux and macOS, and Windows needs only a second command set plus a build (Q5).

## docs/remote-bridge-design.md:532 · round 6 · t5
> ## Appendix A. atm's use cases over the bridge

- [x] **Hakan Serce** · 2026-12-02T06:20:36Z · c11
  Actually, let's split this into two design documents. One of them should be the library crate (completely unaware of atm, can you some examples, but non binding), the second document should focus on how atm uses it.

  Also, I think we need to find a name to the crate, we will need to create the github repo and rust crate under that name. I am thinking corridor as the name? Thoughts? Any other ideas?
  - **claude:c8e6a7cf** · 2026-12-02T06:24:21Z · c12
    Split in two. **docs/corridor-design.md** is the library, unaware of atm: API, routes (SSH, Tailscale), wire, host program, states, security, tests, questions and tasks, with a non-binding example for an imaginary notes app. **docs/remote-bridge-design.md** is now *atm over corridor*: atm’s protocol crate, the host program (atm-lib linked in, and atm itself vs atm-host), builds, routes in atm, atm’s security rules and entry, the use-case mapping (now §6), tests, and its own questions and tasks. On the name: **corridor** works well. It’s a passage with many doors, as one connection carries many streams. I checked on 2026-12-02: `corridor` is free on crates.io and `solo-swe/corridor` doesn’t exist. Alternatives: `skybridge` is free, but it’s the name of an Apple feature; `tether` and `gangway` are taken. The doc now proposes its own repository from the start, with atm pinned to it by git until 0.1.0 is published. Creating the repository and publishing are yours. The wire preamble and folders now say corridor.

## docs/remote-bridge-design.md:1 · round 7 · t6
> # atm over corridor: the app's link to projects on other machines (ATM-821)

- [x] **Hakan Serce** · 2026-12-02T06:29:08Z · c13
  we should talk about how atm is planning to use it from a user perspective: this is going to be for adding one/more/all projects from another machine to a workspace, basically. And the client can be a desktop or mobile platform.
  - **claude:c8e6a7cf** · 2026-12-02T06:30:06Z · c14
    Added §1, *What it’s for*. **1.1** covers the user’s side: from the Workspaces screen’s *Add project…*, choose *From another machine…*, type an SSH destination or pick from the tailnet, then add one, several or all of that machine’s atm projects to the workspace. *All* follows the machine, so later projects appear by themselves. Remote projects then work like local ones, marked with their machine. They show as offline while it’s out of reach. Agents don’t change. **1.2** covers clients: the desktop app in the first version with system `ssh`, and a mobile app later. A phone has no `ssh` and no `tailscale` CLI, so it needs corridor’s `russh` transport and a Tailscale route without the CLI. atm’s protocol and host program don’t change for mobile. corridor’s doc notes both too. New questions: Q4 (mobile timing) and Q5 (whether *all* follows the machine or is a one-time import).

## docs/remote-bridge-design.md:259 · round 8 · t7
> 2. **The host program:** `atm corridor serve`, the handler over atm-lib for every row of §6, the watcher's events as

- [x] **Hakan Serce** · 2026-12-02T06:31:18Z · c15
  I thought host programs didn't need to serve anything, they just needed to be an stdio application.
  - **claude:c8e6a7cf** · 2026-12-02T06:32:06Z · c16
    Right. It is only a stdio program, and "serve" was the wrong word, borrowed from herdr’s `herdr-host serve`. Renamed throughout: the host program is started as `<program> corridor` (atm’s as `atm corridor`), corridor’s entry point is `corridor::host::run`, and §3.3 now says `run` is the program’s main loop on stdin and stdout, not a server, returning when stdin ends. The start command, the install sequence, versioning, exit codes and the tasks use the new names. The only "serve" left is in herdr’s own command name, quoted in §2.

## docs/remote-bridge-design.md:258 · round 9 · t8
> 1. **`atm-link`:** the protocol crate, its `Call`, `Reply`, `Watch` and `Change` from §6, on `atm-common`'s types.

- [x] **Hakan Serce** · 2026-12-02T06:32:42Z · c17
  why not atm-corridor-protocol ?
  - **claude:c8e6a7cf** · 2026-12-02T06:33:06Z · c18
    Better: it says what it is. Renamed to `atm-corridor-protocol` (`crates/atm-corridor-protocol`), and its type from `AtmLink` to `AtmProtocol`, in §1.3’s diagram, §2, §6 and task 1.
