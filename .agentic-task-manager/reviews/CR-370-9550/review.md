+++
id = "01a27105-c096-7486-ae10-86b61a309550"
number = 370
title = "The release ships the app for Windows as an NSIS installer"
status = "open"
tasks = ["ATM-1011"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T20:08:52Z
updated = 2026-12-13T20:08:52Z
+++

The release builds the atm app for Windows: Tauri's NSIS installer (x86_64), unsigned at first, which brings its own
`atm` and puts it on the user's PATH, and updates itself.

**This changes the release workflow (your call):** a new `app-windows` job (windows-2025, release environment, the
updater key only) and a read-only `updater-manifest` job with no secret. Nothing else gains a permission.

## The change

- `tauri.release.conf.json`: the NSIS installer, per user (no administrator), with installer hooks.
- `app/src-tauri/windows/installer-hooks.nsh`: after install, the app's folder (where Tauri puts `atm.exe` beside
  the app) is added to the user's Path; after uninstall, taken off. PowerShell edits the registry value, not NSIS:
  NSIS strings stop at 1024 characters, and a longer Path would come back empty and be lost on write. The value keeps
  its `REG_EXPAND_SZ` type, the folder reaches PowerShell through the environment (never in the command), and Windows
  is told the environment changed, so a new terminal sees it.
- `release.yml`:
  - `app-windows`: the CLI, the app compiled with no secret until a pass compiles nothing (as `app-macos`, ATM-661 and
    ATM-749), then the installer built and signed for the updater, refusing if anything compiles with the key.
    Uploads `atm-app-<v>-x86_64-setup.exe` and its `.sig`.
  - `app-macos` uploads its archive's `.sig` and no longer writes `latest.json`.
  - `updater-manifest`: downloads both apps' artifacts and writes `latest.json` with `windows-x86_64` beside the two
    Mac entries. `release` needs it.
- `packaging/updater-manifest.mjs` takes the folder of both apps' artifacts and refuses without either one or its
  signature (`packaging.test.mjs`).
- The checks (`ci-workflow.test.ts`): the job order, the compile-before-secrets rules for both app jobs, and the
  manifest job holding no secret.
- Docs: README (Quick Start, Prerequisites, the app section: SmartScreen's More info, Run anyway),
  packaging/README, and the security document's I29 and updater section.

## Checked

Cross-built the installer locally with the release config (`cargo-xwin`, NSIS 3.11), without the updater signature
(no key here), and in the clean Windows 11 VM:
- the silent install worked (exit 0): `atm-app.exe`, `atm.exe` and `uninstall.exe` in
  `%LOCALAPPDATA%\Agentic Task Manager`;
- the user's Path got the folder and stayed `REG_EXPAND_SZ` with its `%USERPROFILE%` entry. `atm version` worked
  from it, and a program Explorer started (Win+R, so a new terminal) found `atm`;
- installing again listed the folder once. Uninstalling took it off and removed the folder;
- the Start menu shortcut opened the app.

## Not checked, and why

- The CI job itself runs only on a `v*` tag: the first release run is the real test (Windows bundling, and
  `<setup>.exe.sig` named so by Tauri). I can dispatch nothing for it.
- The update itself (an older installed app updating to a newer one) needs two signed releases. ATM-519's smoke test
  covers Check for Updates.
- SmartScreen's prompt: a silent install in the VM doesn't show it.
- The changelog: left to the release task.
