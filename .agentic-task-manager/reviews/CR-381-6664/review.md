+++
id = "01a27373-5349-7318-89d2-b471af336664"
number = 381
title = "The dashboard through an SSH tunnel: any loopback port, the tunnel command, the README"
status = "approved"
tasks = ["ATM-1030"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T07:27:47Z
updated = 2026-12-14T08:05:09Z
+++

The dashboard through an SSH tunnel ([remote access](docs/remote-access-design.md) §9, ATM-1030).

**What changed**
- **The server takes any port** (`crates/atm-api/src/lib.rs`, `is_loopback_host`): a Host of `localhost`, `127.0.0.1` or `[::1]`, on any port or none. Until now it had to be the server's own port, so a tunnel had to use the same port number on the laptop. Another name is still refused (DNS rebinding). A change still needs an `Origin` equal to the Host it was sent to, so a page served on another local port can't send one, through a tunnel or not.
- **`atm service status`** prints the tunnel command for the running port (`ssh -N -L <port>:127.0.0.1:<port> <this machine>`), and `--json` has it as `tunnel`.
- **README:** "Opening the dashboard from another machine", with an example, the local port being free to choose, and a line on who the tunnel lets act as you.
- **I10** in `docs/security-architecture.md`, with its new checks.

**To check**
- The security reasoning in `is_loopback_host`'s doc comment and in I10: relaxing the port opens nothing to a page on this machine. Its requests name our port in their Host anyway, and its changes fail on the Origin.
- Tests: the unit tables in `crates/atm-api/src/tests.rs`, and `serve.test.mjs` "through a tunnel on another port", which runs a real TCP forwarder.
