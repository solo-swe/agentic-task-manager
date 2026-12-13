+++
id = "01a270bd-6780-749a-92b6-5f93479db72f"
number = 369
title = "atm.exe starts on a clean Windows: the VC runtime linked in"
status = "approved"
tasks = ["ATM-1023"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T18:49:50Z
updated = 2026-12-13T19:52:32Z
+++

The Windows `atm.exe` the release builds exited at once with `0xC0000135` (a DLL not found) on a Windows 11
without the Visual C++ redistributable: it imported `VCRUNTIME140.dll`. Found testing ATM-1016 in the Windows VM.

## The change

- `atm-cli`'s build script calls `static_vcruntime::metabuild()`, as tauri-build does for the app: the VC runtime
  linked in, the UCRT (part of Windows 10 and 11) left to Windows. It does nothing on other platforms.
- **A new build dependency, for your approval:** `static_vcruntime = "3"` in the workspace, already in the tree
  through tauri-build (`cargo deny check`: ok).
- A repository check (`ci-workflow.test.ts`) that keeps it, and that no build asks for `+crt-static`.
- packaging/README: the Windows archive needs no redistributable.

## Not `+crt-static`

I tried the usual fix first: `-C target-feature=+crt-static` for the MSVC target in `.cargo/config.toml`. It fixed
the CLI, but **broke the app's link**: `+crt-static` drops the UCRT DLL for the static one, and tauri-build's
`static_vcruntime` drops the static one for the DLL, so the app linked neither (`undefined symbol: round`). CI's
Windows build would have failed the same way (`link.exe`'s NODEFAULTLIB wins over DEFAULTLIB too).

## Checked

- Cross-compiled for `x86_64-pc-windows-msvc`: the new `atm.exe` imports only system DLLs and the UCRT's
  `api-ms-win-crt-*`, no `VCRUNTIME140.dll` (`llvm-readobj --coff-imports`).
- On the clean Windows 11 VM: `atm version` prints 0.49.0, exit 0, and `atm task list` works; the old build exited
  with `0xC0000135`. The app, built the same way, still starts.
- clippy, fmt, cargo deny, the repository checks.

## Not done

- The changelog entry: left to the release task, with this sprint's others.
