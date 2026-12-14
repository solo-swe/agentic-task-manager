+++
id = "01a275ae-2022-749b-87db-05e0dc84ce6b"
number = 399
title = "Remote projects end to end against Docker machines, with its report"
status = "changes_requested"
tasks = ["ATM-1049"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T17:51:15Z
updated = 2026-12-14T18:07:59Z
+++

Remote projects tested end to end on real SSH connections to Docker machines, run by hand and never by CI. The
report is `docs/test-reports/ATM-1049/report.md`, with 18 screenshots of the real app's window.

## What to check

- `tests/remote-e2e/`:
  - **Containers:** one Ubuntu 26.04 image, pinned by digest, for three machines and a client. The machines are
    `box`, `alt` (sshd on port 2222, reached through a `Host` entry) and `gone` (stopped mid-run).
  - **`run.mjs`:** makes a throwaway key, ssh config and known hosts in a fresh temporary folder for each run, as the
    client's `~/.ssh`, and deletes them at the end. The user's `~/.ssh` is never read, and no credential is
    committed.
- **The app's window** is driven over WebDriver: Ubuntu's WebKitWebDriver starts it in automation mode. Installing
  `tauri-driver` from crates.io was refused here, so WebKitWebDriver is called directly with what tauri-driver would
  send.
- **The machines get curl.** Without it, no machine could be added (F2).
- **Results:** 34 of 36 checks held, but 4 of them didn't test what they named. Six findings, F1 to F6, each
  proposed as a follow-up task. The worst two:
  - F1: every write to a remote project fails in the app. `send` hands the page ID `<id>@<machine>` to the app's
    local command.
  - F2: atm carries no corridor bridge to upload. `embedded-bridges` is off everywhere, so a machine without curl or
    wget can't be added.
