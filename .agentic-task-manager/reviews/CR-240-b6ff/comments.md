## docs/remote-bridge-design.md:11 · round 1 · t1
> - **connecting over SSH**, with the user's own SSH setup (keys, the agent, `~/.ssh/config`, known hosts);

- [ ] **Hakan Serce** · 2026-12-02T05:34:17Z · c1
  Let's make sure this covers tailscale as well, not just regular ssh. Tailscale has its own ssh connection approval mechanism which makes this very easy. Herdr has this. If there is a way to abstract this in an elegant way, do that.
  - **claude:c8e6a7cf** · 2026-12-02T05:39:34Z · c2
    Added in §4.4. A **route** says how a machine is reached, and the transport (system `ssh`) carries the bytes, so Tailscale is a second route beside plain SSH, with the same wire. The `Tailscale` route finds the tailnet’s machines (`tailscale status --json`), trusts the host keys the tailnet reports (no fingerprint question), logs in with the tailnet identity (no keys), and uses `tailscale nc` as a ProxyCommand in userspace networking. For check mode, it reads the approval URL from the banner and the client shows a new state, `AwaitingApproval { url }`, which the app opens on a click. Other networks would be more routes. Also updated: the states, the security rows, the tests (a fake `tailscale` CLI, plus a check by hand on a real tailnet), Q8, and a new task 5.
