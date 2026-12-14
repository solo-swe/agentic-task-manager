+++
id = "01a27116-3866-723d-a869-c3bf96de9a68"
number = 371
title = "Design: remote access, both ways"
status = "approved"
tasks = ["ATM-973"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T20:26:51Z
updated = 2026-12-14T07:20:20Z
+++

The remote access design, both directions, for your review: `docs/remote-access-design.md`. Nothing is built.

## What it found

- **Today's server is safe only because no other machine can reach it.** The session token is in the page, so it
  is no defense against a caller who can load the page. Every write acts as the machine's git user: a reachable
  port would let anyone decide reviews as you (§2.1).
- **corridor 0.4.0 (crates.io, 2026-12-07) owns the bridge** (its ADR 0002). atm writes only a protocol and the
  remote side that answers at an endpoint. Our atm over corridor design's host program is replaced, and atm must
  be installed on the remote (§2.2).
- **corridor can't serve a browser.** For someone with the app, direction 1 already gives remote projects in their
  UI. Direction 2 is for a browser without the app, and for other people (§7).

## What it proposes

- **Direction 2 in three steps:**
  1. Tunnels (`ssh -L`, `tailscale serve`) with the server still on loopback.
  2. Your `--dangerously-accept-remote-connections <address>`: one named address, read-only for remote callers,
     never saved.
  3. Authentication layers: the tailnet's identity first, then passwords, then OAuth.
- **One identity rule for both directions:** a remote caller is a person, never an agent and never the machine's
  user (§6).
- **Direction 1:** the endpoint is a Unix socket that `atm service` serves.
- **Encryption:** SSH's or WireGuard's, no TLS of atm's own yet.

## To decide (§9)

The order of direction 2, the endpoint, remote writes before authentication, what a remote listener serves (one
workspace?), TLS, OAuth, and updating the two older designs.

## Build tasks

§10 proposes 11, in order. Once you approve, I'd add them through create-tasks, after showing them to you.
