## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-14T05:43:26Z · c1
  Document Needs cleanup and better organization, it is very hard to follow. Have the following sections: Introduction, Executive Summary, Problem Statement, Context, Proposal, Risks, Open Issues, Alternatives Considered (comparing with the proposed, and explaining why it isn't chosen), Implementation Plan
  - **claude:04883633** · 2026-12-14T05:54:59Z · c2
    Rewritten into the nine sections you listed, in that order (round 2):

    1. **Introduction**: the two directions and a table of the terms used throughout.
    2. **Executive summary**: the findings and the proposal in seven bullets.
    3. **Problem statement**: what the user can't do today, and the goal with its limits.
    4. **Context**: what keeps `atm service` safe today, corridor 0.4.0, and the earlier designs this one changes.
    5. **Proposal**: the threat model it adds, direction 2 (tunnels, the flag, authentication layers, transport), direction 1 (protocol, endpoint, what a caller may do), the identity rule, what the two share, and the security entries.
    6. **Risks**: new, a table of each risk's likelihood, impact and mitigation.
    7. **Open issues**: the seven questions to decide.
    8. **Alternatives considered**: new, ten alternatives, each compared with the proposal and why it isn't chosen (the endpoint options moved here from the proposal).
    9. **Implementation plan**: the 11 build tasks and their order.

    The content is the same, with no decisions changed. Repeats are gone (the "in short" list and "does corridor cover direction 2" are folded into the summary and the alternatives), and sections refer to each other by number.

## docs/remote-access-design.md:28 · round 2 · t2
> ## 2. Executive summary

- [x] **Hakan Serce** · 2026-12-14T06:23:16Z · c3
  This is no executive summary, we need to make it simple straight. A two sentence proposal, and why we should do it this way. nothing else
  - **claude:04883633** · 2026-12-14T06:23:44Z · c4
    Cut to two sentences: the proposal, and why this way. The details stay in the proposal and the plan (round 3).
    - **Hakan Serce** · 2026-12-14T06:26:37Z · c5
      This doesn't say the proposal though, it should clearly say that:
      1. We will implement secure remote connection to atm serve webapp, via ssh-tunnels explained in the README
      2. We will implement remote projects support via corridor, so users can add project from a development server to their local atm UI

      (Assuming this is the proposal, change otherwise)
      - **claude:04883633** · 2026-12-14T06:26:53Z · c6
        Yes, that is the proposal. The summary now says those two things, then one paragraph on why (round 4).

## docs/remote-access-design.md:255 · round 4 · t3
> ## 6. Risks

- [x] **Hakan Serce** · 2026-12-14T06:29:50Z · c7
  Are all of these risks of the proposal?
  - **claude:04883633** · 2026-12-14T06:30:43Z · c8
    No. Five were risks of the later steps (the network listener and sign-in), not of the two things proposed: a listener on an untrusted network, every project exposed, plain HTTP on a LAN, a forged identity, and the scope growing. And one risk of the proposal was missing: `tailscale serve` treats every tailnet device as the user until atm reads who called.

    Split now (round 5): §6.1 has the proposal's six risks, §6.2 the later steps' five, kept so those steps are judged with them.

## docs/remote-access-design.md:263 · round 5 · t4
> | **`tailscale serve` lets the whole tailnet act as the user**: until atm reads who called, every tailnet device that can reach it is treated as the machine's user, writes included | medium | anyone on the tailnet (a shared one, a compromised node) reads every project and decides reviews as Hakan | the guide says it is for the user's own devices and to limit it with the tailnet's access policy; `--allow-host` must name the address on each start; atm reading Tailscale's identity is the later sign-in step |

- [x] **Hakan Serce** · 2026-12-14T06:32:32Z · c9
  is the proposal tailnet serve or ssh tunnel?
  - **claude:04883633** · 2026-12-14T06:33:49Z · c10
    SSH tunnel. Round 6 makes that the whole proposal: `ssh -L` only, which reaches a tailnet machine too, through Tailscale SSH or `sshd`.

    `tailscale serve` moved to step 3 (the tailnet's identity). Until atm can read who called, it would let every device the tailnet allows act as the machine's user, and it needs `--allow-host`. So:

    - its risk moved from §6.1 to §6.2;
    - `--allow-host` moved from task 1 to task 3;
    - §8 has a new alternative, *`tailscale serve` as the first step*, saying why not now.

## docs/remote-access-design.md:266 · round 6 · t5
> | **Another local user on the server reaches atm's socket** | low | acts as the SSH user | the socket is 0600 in a 0700 folder; a test checks its mode |

- [x] **Hakan Serce** · 2026-12-14T06:35:16Z · c11
  this is not a risk of this proposal, this is a risk today as well
  - **claude:04883633** · 2026-12-14T06:35:48Z · c12
    Agreed: any local user can reach today's loopback port already, and the new socket is owner-only, so the proposal adds no such risk. Removed in round 7. The socket's mode stays in I39 and its test.

## docs/remote-access-design.md:194-195 · round 7 · t6
> **The endpoint: a Unix socket that `atm service` serves**, `~/.local/share/atm/corridor.sock`, owner-only (0600, in
> the 0700 state folder). The server already runs per user and holds the file watchers, its path doesn't depend on the

- [x] **Hakan Serce** · 2026-12-14T06:36:12Z · c13
  why unix sockets are a better alternative than say directly calling the atm-lib?
  - **claude:04883633** · 2026-12-14T06:36:40Z · c14
    atm-lib is what answers in every option; the socket isn't instead of it. Nothing can call atm-lib directly from the laptop: the app can't, because the project's files are on the server, and corridor's bridge can't, because it is corridor's generic program (shared by every app) that only passes the stream to an endpoint. So the real choice is which process on the server runs atm-lib:

    - **a socket:** `atm service`, already running;
    - **a command:** a new `atm` process per stream;
    - **a shared library:** the bridge itself, loading atm-lib, which is the closest to "calling atm-lib directly".

    The socket wins because `atm service` already holds the file watchers that subscriptions need, has no `PATH` problem, costs no process start, and serves the REST routes it mirrors. The shared library would need a C ABI around atm-lib, `unsafe` code in the bridge, and an artifact corridor doesn't install.

    Round 8 says this in §5.3, with the three as a table; §8 keeps the comparison.
    - **Hakan Serce** · 2026-12-14T06:40:47Z · c15
      Then why can't we use atm service REST routes and need another implementation?
      - **claude:04883633** · 2026-12-14T06:43:29Z · c16
        We can, and round 9 proposes exactly that. corridor's public README and design (solo-swe/corridor) say:

        - the endpoint must speak corridor's wire: the bridge reads the endpoint's HELLO and reports `NotCorridor` otherwise, so it can't be pointed at the HTTP port;
        - but a corridor call carries whatever request the protocol defines (a bytes stream goes one way only, so it can't carry HTTP both ways).

        So `AtmProtocol` has one call, an HTTP request in and its response out. The socket's handler in `atm service` passes it to the same REST router in-process. The routes stay the only implementation, with the same checks, limits and `ETag`s, and a new route works remotely with no change. In the app, the page uses the REST client it already has for `atm serve`, sending requests through an app command to corridor instead of `fetch`.

        Changed in round 9:

        - §5.3: rewritten to say this.
        - §6.1: the risk of a rule bypassed by a second implementation is gone. A new risk replaces it: polling over SSH may be slow (`ETag`s keep it cheap, and pushed changes can come later).
        - §8: the typed messages per use case are a rejected alternative.
        - §9: tasks 7 to 9 are smaller.

## docs/remote-access-design.md:56 · round 9 · t7
> ## 4. Context

- [x] **Hakan Serce** · 2026-12-14T06:48:10Z · c17
  Move this section to the appendix, too much unrelated detail too early for the reader
  - **claude:04883633** · 2026-12-14T06:48:42Z · c18
    Moved in round 10. The detail (today's defenses and what a reachable port exposes, corridor 0.4's features, the earlier designs it changes) is now Appendix A, at the end. §4 keeps three bullets, one per topic, each pointing to its part of the appendix.

## docs/remote-access-design.md:105 · round 10 · t8
> ## 5. Proposal

- [x] **Hakan Serce** · 2026-12-14T06:49:22Z · c19
  Start your proposal with the proposal. Give me a diagram showing what new pieces or changes you introduce. Show me a few sequence diagrams and explain how a representative set of operations actually work between components of the proposal
  - **claude:04883633** · 2026-12-14T06:54:48Z · c20
    Restructured §5 in round 11:

    - **5.1 What we propose:** the two parts, first.
    - **5.2 What is new:** a component diagram of the laptop and the development server, with new pieces in green and changed ones in yellow, and a table of each piece.
    - **5.3 How it works:** five sequence diagrams:
      - opening the dashboard through an SSH tunnel;
      - connecting the app to a server (installing corridor's bridge, the version check);
      - reading a remote project's tasks (a poll with `ETag`s);
      - approving a review on a remote project (allowed, and refused);
      - `atm service` not running on the server.
    - **5.4 to 5.7:** the details (why the REST routes and the socket, what a caller may do, the tunnel's `Host` change), then the threat model and security entries for the proposal only.

    The later steps' design (the read-only listener, sign-in, remote people) moved to Appendix B, as it isn't proposed now.

    I checked every diagram renders in the dashboard's document viewer.

## docs/remote-access-design.md:80-81 · round 11 · t9
> Two machines: the **laptop**, where the user sits, and the **development server**, where the project's files are and
> `atm service` runs. New pieces are green, changed ones yellow; the rest exists today.

- [x] **Hakan Serce** · 2026-12-14T06:56:38Z · c21
  can you make it two lanes one for each solution. in its' current form the paths are mixed
  - **claude:04883633** · 2026-12-14T06:59:40Z · c24
    Done in round 12: one lane per part, each running from the laptop down to the server. Lane 1, the SSH tunnel, is on the left, and lane 2, corridor, on the right. Both end in the shared REST routes below.

## docs/remote-access-design.md:129 · round 11 · t10
> | `corridor.sock` and its handler | new, in `atm service` | receives each call from corridor's bridge and hands it to the REST router in-process |

- [x] **Hakan Serce** · 2026-12-14T06:57:37Z · c22
  .sock is what I am trying to avoid. If we have this already then this can wrap REST as well. The problem is it doesn't work on Windows, right?
  - **claude:04883633** · 2026-12-14T06:59:31Z · c23
    Partly. From corridor's public README and design:

    - **No Windows server works with corridor 0.4 today, by any endpoint.** Its remotes are Linux and macOS only ("Windows: not yet"). But a `.sock` would be the one endpoint that stays Unix-only once corridor adds Windows.
    - **corridor can't reach the REST port directly.** Its Unix and TCP endpoints both have to speak corridor's own wire (the bridge refuses anything else as `NotCorridor`), so either one is a second listener in `atm service`.
    - **Its command endpoint can wrap REST with no listener at all.** The bridge runs a program once per stream, with the request as JSON on its stdin and the reply as JSON on its stdout.

    So, without a `.sock`, two options:

    1. **A command endpoint (my recommendation):** `atm` run per call, which forwards the HTTP request to the running `atm service` on its loopback port and prints the response. `atm service` itself doesn't change, it works wherever corridor runs (Windows too, later), and the only listener stays the one we have.
       - Costs: one short process per call, so a poll every few seconds starts `atm` each time. And corridor finds the program on the non-interactive SSH `PATH`, which on a Mac doesn't include Homebrew's folder, so the endpoint must name a fixed path that atm keeps, such as a link under the state folder.
    2. **A loopback TCP endpoint in `atm service`:** a second port speaking corridor's wire, fixed in the protocol.
       - Costs: a second listener, a fixed port that can collide, and a port any local user can reach (as today's is).

    Which do you want? I'll update §5 to match.
    - **Hakan Serce** · 2026-12-14T07:04:20Z · c27
      Windows not yet means it is not tested on windows yet, but no reason endpoints other than .sock wouldn't work on Windows.
      I think overall .sock still looks the right answer today, but let's clearly document the shortcoming of the proposal as well.
      - **claude:04883633** · 2026-12-14T07:05:10Z · c28
        Agreed, and thanks for the correction: "not yet" means untested, not refused. The socket stays (round 14), with its shortcoming stated:

        - **§5.4** has a new paragraph, *Its shortcoming: Windows servers*. The socket is the one endpoint that is Unix-only, so a Windows machine can't be the server even once corridor supports it. Fixing that later means adding a second endpoint for Windows (a loopback TCP port, or a command); the handler and the REST routes stay as they are. Windows laptops aren't affected.
        - **§6.1** has a new risk: *a Windows machine can't be the server*, certain by design, with that mitigation. The corridor risk no longer says Windows remotes are refused.
        - **§7:** the endpoint question is closed. Open issue 2 is now only "`atm service` at login?".
        - **§8:** the command endpoint's row says it remains the way to add Windows servers.
        - **§5.3:** the flows now name the socket as what answers on the server.

## docs/remote-access-design.md:123 · round 12 · t11
> ### 5.3 How it works

- [x] **Hakan Serce** · 2026-12-14T07:01:16Z · c25
  Don't give any details about the ssh tunnel part of the solution, it is obvious already. Focus on the remote projects part, and give me details like, how we add a machine, how we list projects, how we list workspaces? how we choose and add projects, and work on projects tasks for instance.
  - **claude:04883633** · 2026-12-14T07:03:23Z · c26
    Done in round 13. The tunnel's sequence diagram and its details section are gone. The tunnel is one line in §5.1 and one lane in the component diagram.

    §5.3 is now *How remote projects work*: what the laptop keeps (the machines list, workspace entries) and what stays on the server (everything else), then a sequence diagram for each step:

    1. **Adding a machine:** the host check, the host key to confirm, corridor installing its bridge, the version check, `whoami`, then `machines.json` written.
    2. **Listing its workspaces and projects:** `api/v2/workspaces`, then each workspace's projects, through corridor.
    3. **Choosing and adding projects:** a change on the laptop only, a workspace entry naming the machine, the server's workspace and the project.
    4. **Working on its tasks:** the page's REST requests through `remote_request`, polled with `ETag`s.
    5. **Approving a review:** the server's routes decide, allowed or refused.
    6. **atm not running on the server.**

    One addition to the remote projects design (in Appendix A.3): a workspace entry also names the server's workspace, so the picker can group projects by the server's workspaces and requests use that workspace's routes.

    The flows say *atm on the server* for whatever answers at corridor's endpoint, since the command-or-socket question (c22) is still open.

## docs/remote-access-design.md:364-365 · round 14 · t12
> 1. **Direction 2's order:** tunnels first, then the flag, then layer 1 (proposed)? Or the flag first, as ATM-IN-50
>    asks?

- [x] **Hakan Serce** · 2026-12-14T07:08:50Z · c29
  just ssh tunnel, a section on the README explains this option and gives example command. One issue was, client has to use the same port as the service uses on  the remote machine (or else service doesn't respond). Maybe we can fix that as a task.
  - **claude:04883633** · 2026-12-14T07:09:53Z · c30
    Done in round 14's follow-up (round 15):

    - **§7:** open issue 1 (the order of direction 2) is gone: it's the SSH tunnel only. The listener, writes, TLS and OAuth questions moved to Appendix B.5, with the later steps. Two open issues are left: `atm service` at login, and updating the older designs.
    - **§9, task 1:** the README section on reaching `atm service` through `ssh -L`, with an example command, and `atm service status` printing that command for its port. Plus the fix you mention: today the laptop must forward to the same port number the server uses, because the server's `Host` check wants its own port. The check will accept `localhost` and `127.0.0.1` on any port, so `ssh -L 8765:127.0.0.1:7340` works.
    - **The later steps' four tasks** moved to Appendix B.7, and their alternatives to B.6. The remote projects tasks are renumbered 2 to 7.
    - **§8:** the listener alternative now reads *a network listener instead of tunnels*, its design kept in Appendix B.
    - **Hakan Serce** · 2026-12-14T07:12:53Z · c33
      start at login: yes
      - **claude:04883633** · 2026-12-14T07:13:44Z · c35
        Recorded in round 17. `atm service` starts at login on the server: task 7 is no longer conditional, and it can start at once. §5.4 says the one service starts at login and the app still names `atm service start` when it isn't running. §7 lists this as decided.

## docs/remote-access-design.md:366-367 · round 15 · t13
> 2. **`atm service` at login:** start it at login (a login item, a systemd user unit), so a server answers without
>    anyone running `atm service start` there? (The endpoint is decided: the socket, §5.4.)

- [x] **Hakan Serce** · 2026-12-14T07:10:33Z · c31
  are we starting two services: 1- linux socket, 2-atm service start (REST) ? Or are we leaving 2 to user?
  - **claude:04883633** · 2026-12-14T07:11:01Z · c32
    One service. The socket is part of `atm service`, beside its HTTP listener: the same process opens both when it starts and closes both when it stops. On the server there is still only `atm service start` (or `/atm-serve`) to run, as today.

    Starting it is left to the user, once per boot. When it isn't running, the app says so with that command. Starting it at login instead is open issue 1.

    Round 16 says this in §5.4 (*One service, nothing new to start*), and open issue 1 now says what it would change.

## docs/remote-access-design.md:372-373 · round 16 · t14
> 2. **The older designs:** mark [atm over corridor](remote-bridge-design.md) §3 and §5 as replaced, and update
>    [remote projects](remote-projects-design.md) §2.2, §3.2, §3.3 and §11, in the first remote-projects task

- [ ] **Hakan Serce** · 2026-12-14T07:13:07Z · c34
  yes
  - **claude:04883633** · 2026-12-14T07:13:44Z · c36
    Recorded in round 17. Task 2 updates the older designs: atm over corridor §3 and §5 marked as replaced, and remote projects §2.2, §3.2, §3.3 and §11 updated. §7 now has no open issues left for the proposal; the later steps' questions stay in Appendix B.5.

## docs/remote-access-design.md:392 · round 17 · t15
> ## 9. Implementation plan

- [ ] **Hakan Serce** · 2026-12-14T07:14:47Z · c37
  ok, create tasks for this in this sprint and link here
  - **claude:04883633** · 2026-12-14T07:16:53Z · c38
    Created 17 tasks in *Remote Projects*, ATM-1030 to ATM-1046. §9 now lists them in two tables (the tunnel; remote projects), each with what it is and what it waits on. They replace the earlier remote tasks (ATM-857 to ATM-877, all skipped).

    - **The tunnel:** ATM-1030 (README with an example command, any forwarded port, I10).
    - **The base:** ATM-1031 (older designs), ATM-1032 (`AtmProtocol`), ATM-1033 (the socket in `atm service`), ATM-1034 (machines and entries in atm-lib), ATM-1035 (corridor client and `remote_request`), ATM-1036 (the machine commands).
    - **The screens and CLI** (the remote projects design's tasks): ATM-1037 to ATM-1045.
    - **At login:** ATM-1046.

    These can start at once: ATM-1030, ATM-1031, ATM-1032, ATM-1034 and ATM-1046.
    - **Hakan Serce** · 2026-12-14T07:18:23Z · c39
      Add the task links to the doc
      - **claude:04883633** · 2026-12-14T07:19:50Z · c40
        Done in round 18: every task key in §9's tables, and the ATM-1031 and ATM-1046 mentions in §5.4, §6.1 and §7, is now a link that opens the task's details in the dashboard. (Round 18 also carries the plan written for c37: it hadn't been opened as a round yet.)
