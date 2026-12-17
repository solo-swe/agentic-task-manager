+++
id = "01a280c0-0efc-7458-b693-b8f576fb8984"
number = 434
title = "The main frame stays on the app page, frames are left to CompMD"
status = "approved"
tasks = ["ATM-1099"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T21:26:40Z
updated = 2026-12-16T22:51:14Z
+++

Guard 1 of the guards analysis (CR-433): the app's main frame loads only the app's page; frames go where CompMD's `frame-src` lets them, with no rule of atm's on top.

**What changed**
- `navigation.rs`: `main_frame_may_load` (the app's page, `about:`, the dev server in a dev build). `may_load`, the navigation handler's rule, by how the platform tells it of navigations (`HandlerReach`):
  - **Windows:** the handler sees the main frame alone (WebView2's `NavigationStarting`), so it *is* the main frame's guard: only the main frame's rule.
  - **Linux:** it sees every frame, so it lets the web through (and the CompMD frames and atm's files); `file:`, `data:`, `javascript:` and `blob:` stay refused.
  - **macOS:** unchanged until ATM-1100.
- `navigation/main_frame.rs` (Linux, an adapter on the coverage allowlist): a `decide-policy` handler on every webview refuses a **response** that is the main frame's main resource unless `main_frame_may_load` allows it. wry consumes navigation decisions but leaves response ones to the handlers after it.
- **For your approval: a direct dependency.** `webkit2gtk` with `v2_40` (WebKitGTK 2.40, March 2023, for `is_main_frame_main_resource`) is now a direct dependency of the app, Linux only. It is the version wry already uses, so it adds nothing to the tree, and cargo-deny passes.
- `docs/security-architecture.md`: I25's navigation sentence, and a paragraph on the change.

**Test report** (`docs/test-reports/ATM-1099/report.md`)
- **Linux** (remote-e2e harness, local and remote project): CompMD's frames load; Spotify draws; the YouTube page loads (no refusal any more). The window sent to `https://example.com/` by the page's script and by WebDriver stays on the app's page, and the log says so.
- **Windows** (the VM, a cross-compiled build over CDP): MER-1's diagram draws; every frame loads (CompMD's, Spotify, YouTube); both players play. Both navigations of the window to `https://example.com/` are aborted.

**Finding.** On Linux YouTube shows "Error 153": it refuses an embed with no `Referer`, and WebKit sends none from the frames' custom scheme `compmd://`. On Windows (`http://compmd.localhost`) and under atm serve it plays. That isn't the guard (the page loads), but where CompMD's plugin serves frames on WebKit, so it is CompMD's to fix. I propose an issue on CompMD.

**Checks:** clippy (here and for Windows), `atm-app`'s tests, cargo-deny, `test:checks`. The coverage gate holds the app at 100%. It still fails on `atm-cli` and `atm-lib` lines from ATM-1044 (`machine.rs`, `cli.rs`, `machines.rs`, `workspace.rs`, `remote/fake.rs`) and on the CLI's `main.rs` at 41 lines, all there before this task.
