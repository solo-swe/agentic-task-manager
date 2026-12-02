+++
id = "01a2359d-a9d4-709d-b5af-f7c849f3e81c"
number = 243
title = "Design: remote projects in the app"
status = "approved"
tasks = ["ATM-822"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T07:17:34Z
updated = 2026-12-02T07:30:41Z
+++

The UX for remote projects, on top of atm over corridor (CR-240): machines, remote projects in workspaces, the screens and the states.

## The main proposals
- **Machines:** `machines.json` in atm's state folder (SSH destination or tailnet node; no credentials, no host keys). A workspace gains two entry kinds: one remote project (machine + path), and *all projects on a machine*, which follows that machine (§2).
- **The same project on two machines** is two projects, told apart by machine (§2.3).
- **Adding:** *Add project…* gains *From another machine…*; the Add machine dialog has SSH and Tailscale tabs; the first connection confirms a host key, asks for approval or sets atm up in place; then you pick one, some or all of its projects (§3, four wireframes).
- **At work:** a remote project reads `ATM @ build-box` wherever a name shows; everything works as local except Show in Finder; offline pages keep their last answer in memory, dimmed and read-only (§5, a wireframe).
- **Addresses** `/projects/<id>@<machine>/…` (§5.3); views across projects merge local and remote, leaving out offline machines with a line (§5.4).
- **Machines in the Workspaces screen**, with removing a machine (§6, a wireframe).
- **The webapp** lists remote entries as "open it in the app"; the CLI lists them (§8). Security rows and the entry (§9).

## To check
§10 has 5 open questions. §11 proposes 10 tasks for ATM Remote Projects.
