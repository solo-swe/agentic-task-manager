+++
id = "01a277cb-7bd8-7355-8d53-83ab505cb9b6"
number = 413
title = "cargo make dev and cross run clippy for Windows through cargo-xwin"
status = "approved"
tasks = ["ATM-1007"]
author = "claude:04883633"
reviewers = []
created = 2026-12-15T03:42:33Z
updated = 2026-12-15T04:03:30Z
+++

`cargo make dev` now also runs clippy for Windows, cross-compiled from Linux or macOS. `cargo make cross` runs it alone. A Windows-only failure shows in the seconds clippy takes, rather than 40 minutes into CI.

**One change from the task as written:** it checks **MSVC through cargo-xwin**, not `x86_64-pc-windows-gnu`.
- I tried windows-gnu first. The whole workspace needs a MinGW C compiler for it (`ring`, through rustls, compiles C), and neither this machine nor a usual Mac has one. The by-hand checks in ATM-994 got round that by checking a few crates only.
- cargo-xwin brings the Windows SDK and CRT headers (downloaded once, into its cache), and compiles the C code with clang-cl.
- MSVC is the target CI's Windows jobs build, so this also catches what's MSVC-specific.

**What to check, in `Makefile.toml`**
- `clippy-windows` runs on Linux and macOS only (`condition.platforms`).
  - When cargo-xwin, the `x86_64-pc-windows-msvc` target or `llvm-rc` is missing, it says what to install and passes. It's a help, not a gate: CI's Windows jobs are the gate.
  - It looks for `llvm-rc` (the app's build compiles its Windows resources with it). Debian and Ubuntu install it only under `/usr/lib/llvm-N/bin`, and Homebrew keeps it off the PATH, so the newest one found is used.
  - Its target folder is `target/xwin-check`, so the host's build isn't rebuilt after it.
- `cross` is the same check on its own.
- `dev` now runs clippy, then clippy-windows, then checks, then coverage.
- macOS can't be checked from Linux or Windows: its crates' C code needs Apple's SDK. The description and AGENTS.md say so, and on a Mac the host clippy is the macOS check.

**Tests**
- `cargo make cross` on this machine: the whole workspace with every target is clean for Windows. The first run took a few minutes (the Windows dependencies); after that it takes 4 s.
- A planted `std::os::unix::fs::symlink` call in atm-common failed it with `E0433: could not find unix in os`, in seconds. Then I took it out.
- `cargo make --print-steps dev` lists the new order.
- Not run here: the skip path (it would mean uninstalling cargo-xwin), and a Mac.
