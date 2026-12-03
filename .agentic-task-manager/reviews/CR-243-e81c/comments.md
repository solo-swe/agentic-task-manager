## docs/remote-projects-design.md:91 · round 1 · t1
> ### 3.2 Choosing the machine

- [x] **Hakan Serce** · 2026-12-02T07:23:20Z · c1
  Do we need to explicitly choose ssh vs tailscale? In herdr mobile for instance, the only questions are host (ip.hostname/tailscale host name), username, port.
  - **claude:c8e6a7cf** · 2026-12-02T07:25:58Z · c3
    No: one form now, with host, user and port, as herdr mobile does it (§3.2, new wireframe). The host is anything `ssh` takes: a name, an address, a `~/.ssh/config` alias, or a tailnet machine’s name or 100.x address. atm picks the route. If the `tailscale` CLI is there and the host is a tailnet machine with Tailscale SSH on, it uses the Tailscale route (host key vouched for, check-mode approval). Otherwise it uses plain SSH. `machines.json` keeps host, user, port and the route it found, and *Reconnect* looks the route up again. corridor needs a `Target::host(host, user, port)` that resolves its route. I left that as COR-IN-1 in corridor’s inbox, and task 3 waits on it.

## docs/remote-projects-design.md:93 · round 1 · t2
> ```wireframe {alt="The Add machine dialog: an SSH tab with a destination field, and a Tailscale tab listing the tailnet's machines"}

- [x] **Hakan Serce** · 2026-12-02T07:24:24Z · c2
  Also we do not need to list what is available in tailscale (although it would be amazing if this is doable fast enough), meaning iwithout too much effort.
  - **claude:c8e6a7cf** · 2026-12-02T07:26:00Z · c4
    Agreed: listing the tailnet is no longer a step. The host field offers suggestions only as a convenience, and only when they come quickly. The tailnet’s online machines come from one local call to `tailscaled` (`tailscale status --json`, usually tens of milliseconds), and `~/.ssh/config`’s Host aliases from a file read. Each is asked once when the dialog opens, with a limit of about 300 ms. A missing, slow or failing source is left out without a word, and the field works the same. That keeps the effort small: no polling and no tailnet UI.

## docs/remote-projects-design.md:307 · round 2 · t3
> - **The CLI:** `atm workspace projects` lists remote entries with their machine. Adding machines and remote projects is

- [x] **Hakan Serce** · 2026-12-02T07:26:53Z · c5
  will we also have "atm machine" group of commands?
  - **claude:c8e6a7cf** · 2026-12-02T07:29:02Z · c6
    Yes, proposed now in §8: `atm machine list`, `add <host> [--user] [--port] [--name]` (connects, finds the route, confirms an unknown host key on the terminal, sets atm up), `projects <machine>`, `rename` and `remove`, plus `atm workspace add-project --machine <machine> (<id> | --all)`. They use the same atm-lib calls as the app’s commands. Like `atm workspace create`, they are the user’s to run: no skill pre-approves them. A check-mode approval prints its URL. It is task 10 in §11. Q3 now only asks whether it lands with the app’s screens or after them.

## docs/remote-projects-design.md:344 · round 3 · t4
> ## 10. Open questions

- [x] **Hakan Serce** · 2026-12-02T07:30:01Z · c7
  proposed are good
