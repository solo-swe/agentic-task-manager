+++
id = "01a28140-30a4-75bf-b78b-372ea50b0630"
number = 438
title = "Main-frame navigation guard on macOS"
status = "approved"
tasks = ["ATM-1100"]
author = "claude:04883633"
reviewers = []
created = 2026-12-16T23:46:37Z
updated = 2026-12-16T23:51:19Z
+++

The main window's guard on macOS, as on Linux (ATM-1099): only the main frame is held to the app's page; frames go where CompMD's policy lets them.

**How.** wry's navigation delegate answers WebKit's navigation response itself, and the app's navigation handler gets only a URL, for every frame. So `navigation/main_frame_macos.rs` replaces the response method of the delegate's class, once, through objc2's runtime: a main-frame response that `main_frame_loads` refuses is canceled; every other response goes to wry's own method (downloads still work). The class is read from the webview's delegate, not named. A webview with no delegate, or a delegate with no such method, stops the app rather than run it unguarded. `navigation.rs` then lets frames go to the web on macOS (`EveryFrameMainGuarded`), with its test.

**`unsafe`, approved by Hakan (2026-12-16):** the app lists the workspace's lints itself with `unsafe_code` denied, not forbidden, as atm-fs does; only that file allows it, each call with a `SAFETY:` comment. The Rust guide records the exception.

**Dependencies (macOS only), already in the tree through wry, at wry's versions:** `objc2`, `block2`, `objc2-foundation`, `objc2-web-kit`. `cargo deny check` passes.

**Not compiled here:** this machine has no macOS target, so the file is checked by its API docs only. To check on a Mac: the app builds (clippy with `-D warnings`), it starts, the CompMD test document (`docs/tests/compmd-components.comp.md`) shows the Spotify player, and the window sent to a web page (from the page's console: `location.href = 'https://example.com/'`) stays on the app's page. YouTube will most likely show Error 153, as on Linux: CompMD's (CMD-IN-25), not this guard.

Also: the security doc (I25 and an ATM-1100 paragraph) and the coverage allowlist entry for the adapter.
