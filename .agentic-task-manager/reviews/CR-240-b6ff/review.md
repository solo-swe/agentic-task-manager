+++
id = "01a23446-9cdb-7429-92d3-0e27be5eb6ff"
number = 240
title = "Design: a remote bridge over SSH, as a library crate"
status = "approved"
tasks = ["ATM-821"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T01:02:52Z
updated = 2026-12-02T06:34:40Z
+++

The design for IN-19's library crate: a remote bridge over SSH, modeled on herdr mobile's `herdr-host`. I read herdr mobile's published docs (README, HOST_PROTOCOL.md); it's GPL-3.0, so we take its ideas, never its code.

## The main proposals
- **The API:** the app declares one `Protocol` type, with its calls, subscriptions and events. The library gives the app a `Client`, and gives its host program a `serve` loop around the app's handler (§3).
- **SSH:** the system's OpenSSH `ssh`, so the user's `~/.ssh/config`, agent and hardware keys all work. It sits behind a `Transport` trait, so a Rust SSH library can be added later (§4).
- **Keys:** pinned on first use, and a changed key is a hard stop. atm stores no credentials.
- **The wire:** one exec channel per machine, with framed streams and flow control, on herdr's pattern (§5).
- **Installing:** the client uploads the host program (proposed), rather than the remote downloading it. One file per version, checked by checksum on both ends and placed with a rename (§6).
- **Connections:** the states are spelled out. After a drop, calls fail with a retryable error and subscriptions come back marked `Resubscribed` (§7).
- **Where it lives:** in this workspace first, with no atm dependency, then in its own repository (§9).

## Your calls
§11 has 7 questions: system ssh or a Rust library, upload or download, the name and where it lives, password and 2FA hosts, Windows remotes, the test sshd, and whether atm's host program is atm itself. §12 proposes 8 implementation tasks; I'll create them once you've answered.
