# Test report: ATM-1011, the app for Windows as an installer

Tested on 2026-12-13 in a Windows 11 VM (dockurr/windows), as user `Docker`, without administrator rights for the
install. The installer was cross-built on Linux from this branch, as the release config builds it
(`tauri.release.conf.json`: `installMode: currentUser`, the installer hooks), with the updater signature left out
(no key here). Its name and Zone.Identifier (ZoneId 3, the GitHub release URL) were set as a browser download sets
them, so Windows treats it as one.

## Results

| Check | Result |
|---|---|
| SmartScreen warns about the unsigned installer; **More info**, then **Run anyway** runs it, as the README says | ✅ |
| The installer asks for no administrator rights and installs into `%LOCALAPPDATA%\Agentic Task Manager` | ✅ |
| `atm-app.exe`, `atm.exe` and `uninstall.exe` are installed, with a Start menu shortcut | ✅ |
| The finish page starts the app, which opens a project | ✅ |
| A new terminal finds `atm` (`where.exe atm`), and `atm version` prints 0.49.0 | ✅ |
| The user's `Path` gets the folder, keeps `%USERPROFILE%` unexpanded, and lists it once after a reinstall | ✅ |
| The uninstaller closes the app (it asks), removes the folder and takes the folder off `Path` | ✅ |
| An update with `atm service` running replaces `atm.exe` | ❌ then ✅ (fixed in this round) |
| An uninstall with `atm service` running removes the folder | ❌ then ✅ (fixed in this round) |

## Found and fixed: a running `atm service` kept `atm.exe`

The dashboard server runs `atm.exe` from the install folder, and Windows doesn't replace or delete a running program's
file. The installer asks only the app to close, so:

- an **update** with the server running reported success (exit 0) and left the old `atm.exe` in place;
- an **uninstall** removed everything else, and the PATH entry, but left `atm.exe` and the folder, with the server
  still running.

The installer hooks now run the installed `atm.exe service stop` before the installer writes files and before the
uninstaller removes them (`NSIS_HOOK_PREINSTALL`, `NSIS_HOOK_PREUNINSTALL`); it waits until the server has exited. The
next `atm service` starts it again. Re-tested with the server running each time:

```text
before install, atm running:       Id 8052  ...\Agentic Task Manager\atm.exe
install exit: 0
atm.exe after: same as the build's: True
after install, atm running:        (none)
Dashboard server started: http://localhost:8765/projects/ed6cc2f2
                                   Id 204   ...\Agentic Task Manager\atm.exe
uninstall exit: 0
folder left: False
user Path: %USERPROFILE%\AppData\Local\Microsoft\WindowsApps
after uninstall, atm running:      (none)
```

A check in `ci-workflow.test.ts` holds the config and the four hooks in place.

## Screenshots

### SmartScreen

The first launch of the downloaded installer:

![SmartScreen's warning](01-smartscreen.png)

**More info** shows the file and "Unknown publisher", and **Run anyway**:

![SmartScreen after More info](02-smartscreen-more-info.png)

### The installer

![The welcome page](03-welcome.png)

The folder is the user's own, so no administrator prompt follows:

![The install location](04-location.png)

![Installation complete](05-complete.png)

The details list `atm.exe` beside the app. The PATH hook writes nothing to this log:

![The install details](06-details.png)

![The finish page](07-finish.png)

### After the install

The finish page started the app:

![The app open on a project](08-app-opens.png)

A new terminal, started from Run (Explorer's environment, as a user's new terminal gets it), finds `atm`. The user's
`Path` keeps `%USERPROFILE%` as written:

![atm on the PATH](09-new-terminal.png)

### The uninstall

![The uninstaller](10-uninstall.png)

With the app open, the uninstaller asks to close it:

![The uninstaller closing the app](11-uninstall-app-running.png)

![Uninstall complete](12-uninstall-complete.png)

A new terminal no longer finds `atm`. The folder is gone and `Path` is as it was:

![After the uninstall](13-after-uninstall.png)

## Notes

- The installer's side image and header icon are NSIS's defaults (the window's own icon is atm's). They could be
  branded later (`bundle.windows.nsis.sidebarImage`, `headerImage`). Not in this task's scope.
- These screenshots were taken before the fix. The fix adds no window or page: it runs before the files are written
  or removed, so they show the installer as it is now.
