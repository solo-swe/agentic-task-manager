+++
id = "01a27385-4c9e-75b8-873e-4d8f5bcd1866"
number = 383
title = "atm service install and uninstall: start atm at login"
status = "approved"
tasks = ["ATM-1046"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T07:47:25Z
updated = 2026-12-14T08:10:44Z
+++

`atm service install` writes atm's login item and `atm service uninstall` removes it. On macOS that is a LaunchAgent, `~/Library/LaunchAgents/com.solo-swe.atm.service.plist`. On Linux it is a systemd user unit, `~/.config/systemd/user/atm-service.service` (or under `XDG_CONFIG_HOME`), plus its `default.target.wants` link. Either one runs `atm service start --all` at login. `atm service status` says whether it is installed (and `starts_at_login` in `--json`).

**Please check:**
- **atm runs no `launchctl` or `systemctl`.** The task expected an adapter that loads the item. That would add programs to I24's list of what atm starts, which is a security rule and your decision, so I left it out. atm writes the files only: launchd reads LaunchAgents at login, and the user's systemd reads the unit and its wants link when it starts. So the item takes effect from the **next login**, and install says `atm service start` starts the server now. If you want install to load it at once, that is the I24 change, with an adapter in atm-fs.
- **Which login.** On Linux, any login starts the user's systemd, SSH included, so a development server reached over SSH gets atm. On macOS a LaunchAgent starts at a desktop login only. §5.4 of the remote access design said "after a reboot the server answers without anyone logging in", which isn't true of a login item. It now says this, and that `loginctl enable-linger` starts the unit at boot.
- **The unit is a oneshot with `RemainAfterExit=yes`.** `atm service start` starts the detached server and returns, and the server runs on in the unit's group until logout. The plist has `RunAtLoad` and `AbandonProcessGroup`.
- **A Homebrew atm** (`…/Cellar/atm/<version>/bin/atm`) is written as `<prefix>/bin/atm`, so the item lasts across upgrades (`lasting_program`).
- **Skills:** `atm-serve` pre-approved `Bash(atm service:*)`, which would have covered `install`. It is narrowed to `start`, `stop` and `status`, the actions it runs. That is a skill change, so it needs the agent sandbox before the release PR.
- **Docs:** README (starting the dashboard, the tunnel section, the command table), `atm docs commands`, the remote projects message, and I24 in the security doc.

**Tests:**
- atm-lib `login_item`: 10 unit tests in a TestDir. They cover the paths per system, XDG, the files' texts (escaping), install, unchanged, updated, uninstall removing exactly those files, a file in the link's place refused, and the cellar path.
- atm-cli: install, uninstall and status through `atm service`.
- Unit coverage is at its floors (100%). Clippy is clean. `serve.test.mjs` passes (57).
