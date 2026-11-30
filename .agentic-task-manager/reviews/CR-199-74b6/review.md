+++
id = "01a22e35-58a1-7038-9614-6c44313874b6"
number = 199
title = "Spike: the document viewer on devtools page"
status = "changes_requested"
tasks = ["ATM-800"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-30T20:46:17Z
updated = 2026-11-30T22:29:44Z
+++

The spike for IN-17, from the published `@compmd/devtools` 0.14.0 (README, types), no code changes.

**Finding:** the rendering is already one and the same. The devtools preview and atm's viewer both render through `@compmd/sandbox`'s `View`. atm uses it in host mode, so the page is in atm's DOM. The package doesn't export its page on its own: the preview is full window, in a shadow root, fed by a language server's events, with no handle on its view. Switching would lose the gutter (`lines()`), the contents and find (atm's DOM), atm's styles (shadow root, frame mode) and `safeTree` (no step between processing and rendering). It would add 346 KB plus workers that load the 3.9 MB WebAssembly a second time.

**Proposed instead:**
1. The CompMD Inspector in the document viewer (`mountDevtools` on the view atm already has), loaded on demand: diagnostics, components, data.
2. Measure the largest documents' processing, and move it to a worker if one holds the page (ATM-789's cause, for documents).

No request for CompMD's inbox: what atm would reuse is already public.

For you to decide: whether this answers IN-17, and whether to make the two proposed tasks.
