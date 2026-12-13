+++
id = "01a27105-c096-7486-ae10-86b61a309550"
number = 370
title = "The release ships the app for Windows as an NSIS installer"
status = "approved"
tasks = ["ATM-1011"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T20:08:52Z
updated = 2026-12-13T21:21:22Z
+++

Round 2: tested in the Windows VM, with a test report, and one fix.

- **Test report:** [docs/test-reports/ATM-1011/report.md](docs/test-reports/ATM-1011/report.md), with screenshots of SmartScreen (More info, Run anyway), each installer page, the app opening, `atm` found by a new terminal with `Path` kept unexpanded, and the uninstall.
- **Fix:** a running `atm service` kept `atm.exe` locked. An update reported success and left the old `atm.exe`, and an uninstall left the folder behind. The installer hooks now run the installed `atm.exe service stop` before files are written or removed (`installer-hooks.nsh`, PREINSTALL and PREUNINSTALL). I re-tested both cases with the server running, and both pass.
- A check in `ci-workflow.test.ts` keeps the NSIS config and the four hooks in place. `packaging/README.md` describes the hooks.
