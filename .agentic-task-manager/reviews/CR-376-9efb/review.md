+++
id = "01a271ad-4d51-7437-b655-761a4da29efb"
number = 376
title = "Mermaid on Windows: the app freezes its page only (option A)"
status = "approved"
tasks = ["ATM-1016"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T23:11:52Z
updated = 2026-12-13T23:17:30Z
+++

Option A from CR-368, built. Tauri's `freezePrototype` is off, and the app freezes `Object.prototype` in its own page only, so CompMD's frames draw Mermaid on Windows.

## What changed
- **`app/src-tauri/src/freeze.js` and `freeze.rs`:** `if (window.top === window) Object.freeze(Object.prototype);`, added by a small plugin of the app's (`js_init_script`), registered first in `with_plugins`. Tauri asks for the main frame only; wry honors that on macOS and Linux, and the guard keeps the frames out on Windows.
- **`tauri.conf.json`:** `freezePrototype: false`.
- **I26** (`docs/security-architecture.md`): the page is frozen by the app's own script, top frame only, and the frames are sandboxed rather than frozen. Its checks are listed with it.
- **`docs/windows-mermaid-freeze-prototype.md`:** status set to approved and built; §6 holds the check on Windows after A.

## What to check
- The guard: a frame's `window.top` is never itself, and the sandbox doesn't allow top navigation.
- The order: Tauri's own scripts are prepended, then this plugin's, then the other plugins'. That's the same order as Tauri's freeze, which sat at the end of its initialization script.

## Tested
- **e2e:** the script, read from the same file the plugin embeds, is injected into every frame, as WebView2 does. The page is frozen, the frame isn't, and the help topic's diagram draws. With the guard removed, the test fails (the diagram never draws).
- **Unit tests:** `freeze.rs` checks the script. `the_windows_csp_is_strict` checks that `freezePrototype` is false and the script is the guarded freeze.
- **Windows 11 VM, installed release build:** MER-1's diagram draws; before, it showed "couldn't be drawn". Over CDP: the page is frozen, the frame isn't, the frame has its SVG, the page's `invoke` is answered, and the frame's `invoke` gets no answer. The report is `docs/test-reports/ATM-1016/report.md`.
- **Checks:** the app's 218 tests, clippy, `cargo make coverage-rust`, the repository checks (900) and Prettier all pass.
