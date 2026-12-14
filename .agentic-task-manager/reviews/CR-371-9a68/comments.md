## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-14T05:43:26Z · c1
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

- [ ] **Hakan Serce** · 2026-12-14T06:35:16Z · c11
  this is not a risk of this proposal, this is a risk today as well
  - **claude:04883633** · 2026-12-14T06:35:48Z · c12
    Agreed: any local user can reach today's loopback port already, and the new socket is owner-only, so the proposal adds no such risk. Removed in round 7. The socket's mode stays in I39 and its test.
