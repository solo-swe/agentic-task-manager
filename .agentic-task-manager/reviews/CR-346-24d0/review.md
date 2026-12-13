+++
id = "01a26c38-6bde-71c6-8ad8-b491214024d0"
number = 346
title = "README: getting started per platform, the app on each, a developer section"
status = "closed"
tasks = ["ATM-989"]
author = "claude:9e6d9d56"
reviewers = []
created = 2026-12-12T21:46:06Z
updated = 2026-12-13T03:43:11Z
+++

The README was written for macOS. This rewrites its install and development parts for every platform; nothing else changes.

- **Quick Start:** Homebrew for macOS and Linux, the zip and PATH steps for Windows.
- **Installation:** a table of what is released per platform, then a section each for macOS, Linux and Windows (download, checksum, PATH, upgrading). Linux's glibc floor is Ubuntu 22.04's, where the release builds it.
- **The app:** macOS from the cask or the DMG (its file name corrected to `Agentic Task Manager.app`); Linux and Windows built from source with `cargo build --release -p atm-app -p atm-cli`, and what a built app doesn't do there yet (updates, `atm://` links).
- **Development:** prerequisites per platform (WebKitGTK and `libxdo-dev` on Linux as CI installs them, the MSVC build tools on Windows, Xcode's tools on macOS), building and running atm and the app, the dev server, the tests and checks, and the cargo-make tasks.
- **Fixed on the way:** the eighth skill (`/atm-triage-inbox`, with a reference entry), `atm project workflow set`, `atm db archive`, the stale "90% threshold" text, `app/` in the project structure.

To check: the Windows PowerShell steps (not run on a Windows machine), and that the app section's claim holds: a plain `cargo build` of `atm-app` shows the embedded page, as the Tauri guide says of `cargo run -p atm-app`.

Note: the commit also carries `.agentic-task-manager/inbox.json`, which had changes in the working tree before this task (atm commits the inbox with the task files).
