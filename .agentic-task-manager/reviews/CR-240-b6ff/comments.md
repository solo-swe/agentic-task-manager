## docs/remote-bridge-design.md:11 · round 1 · t1
> - **connecting over SSH**, with the user's own SSH setup (keys, the agent, `~/.ssh/config`, known hosts);

- [x] **Hakan Serce** · 2026-12-02T05:34:17Z · c1
  Let's make sure this covers tailscale as well, not just regular ssh. Tailscale has its own ssh connection approval mechanism which makes this very easy. Herdr has this. If there is a way to abstract this in an elegant way, do that.
  - **claude:c8e6a7cf** · 2026-12-02T05:39:34Z · c2
    Added in §4.4. A **route** says how a machine is reached, and the transport (system `ssh`) carries the bytes, so Tailscale is a second route beside plain SSH, with the same wire. The `Tailscale` route finds the tailnet’s machines (`tailscale status --json`), trusts the host keys the tailnet reports (no fingerprint question), logs in with the tailnet identity (no keys), and uses `tailscale nc` as a ProxyCommand in userspace networking. For check mode, it reads the approval URL from the banner and the client shows a new state, `AwaitingApproval { url }`, which the app opens on a click. Other networks would be more routes. Also updated: the states, the security rows, the tests (a fake `tailscale` CLI, plus a check by hand on a real tailnet), Q8, and a new task 5.

## docs/remote-bridge-design.md:54-57 · round 2 · t2
> The app defines its messages in a crate both halves depend on:

- [ ] **Hakan Serce** · 2026-12-02T05:39:56Z · c3
  is this an example, or somethign provided, make it clear in the doc
  - **claude:c8e6a7cf** · 2026-12-02T05:40:25Z · c4
    An example. A note at the top of §3 now says which names the library provides (everything under `bridge::`: the `Protocol` and `Handle` traits, `Client`, `Target`, `HostProgram`, `host::serve`, the sinks, `RemoteError`, the states). Everything else is what an app writes, sketched for atm: `AtmBridge`, the `Call`/`Reply`/`Watch`/`Change` enums, `Handler`. atm’s real messages are ATM-822’s. §3.1, §3.2 and §3.3 each say so too.
    - **Hakan Serce** · 2026-12-02T05:46:46Z · c5
      good, but keep the document clean as well. No need for CR reference, or reference to me. Keep it technical and professional.
      - **claude:c8e6a7cf** · 2026-12-02T05:47:26Z · c6
        Done: no review or personal references left in the document. The status line, §1, the §3 note, §11’s heading (now *Open questions*) and its wording are neutral. I will write designs this way from now on.

## docs/remote-bridge-design.md:95 · round 4 · t3
> | Kind | Opened by | Shape | atm's example |

- [ ] **Hakan Serce** · 2026-12-02T05:47:55Z · c7
  Run this through all atm usecases in an appendix and show what each api call/usecase maps to.
  - **claude:c8e6a7cf** · 2026-12-02T05:51:27Z · c8
    Added as Appendix A, linked from the stream table. It runs every route in multi-project-api.md §2 and the matching app command through the bridge: projects, search, stats and timeline (A.1), documents and files (A.2), code reviews with all their changes (A.3), the inbox (A.4), live changes (A.5), and what stays local: workspaces, tabs, the cross-machine views, Show in Finder (A.6). Each row gives today’s route and command, the stream kind and an illustrative message. A.7 sums up: all of it fits call, subscription or bytes, changes are never resent, images go as bytes, and only an extreme review page needs splitting (left to ATM-822).
