# Test report: ATM-1060, the Add machine dialog says which step of connecting failed

Tested on 2026-12-15 in two ways:

- **atm itself:** the CLI, `atm machine add`, which goes through the same atm-lib code as the app's dialog, run on
  the remote e2e harness's client container (`tests/remote-e2e/`, Docker machines over SSH).
- **The dialog:** in Chromium (Playwright) against this branch's build, the page playing the atm app (the e2e
  fixture's `asApp`). Its `add_machine` was given the states and words atm gave on the harness.

The screenshots are of the dialog.

## Before

Every connection that couldn't be opened ended the same way: *offline · retrying…*, then *the link to the remote was
lost*. A host that wasn't there, one that refused the connection, and an address nothing answered at could not be
told apart. An IP address was named by its first number (*192*).

## Results

| Case (on the harness) | atm says now | |
|---|---|---|
| A host that isn't there (`nosuchhost`) | *nosuchhost wasn't found (ssh: Could not resolve hostname nosuchhost: Temporary failure in name resolution): check its name, or the Host entry for it in ~/.ssh/config* | ✅ |
| A port nothing listens on (`Host closed`, port 2299) | *closed refused the connection (ssh: connect to host box port 2299: Connection refused): check that ssh runs there, on the port you gave* | ✅ |
| An address nothing answers at (`192.0.2.1`, TEST-NET-1) | *192-0-2-1 didn't answer (the bridge stopped answering): check that it is on and on your network (a VPN or tailnet you use for it)* | ✅ |
| The login refused (`--user nobody`) | unchanged: *refused the login (… Permission denied (publickey).): set up an ssh key…* | ✅ |
| atm's service stopped (`gone`) | *atm isn't running on gone: install atm there if it isn't, then run atm service start there (…)* | ✅ |
| atm's versions apart | *atm on old-box is older than this app's (its protocol version 2, this app's 3): update atm on old-box*: both versions, as corridor gives them (unit-tested, as the harness has one atm) | ✅ |
| Each failure in the dialog links to *How to set up a machine*: Help's *Projects on another machine*, the dialog closed (e2e, component test) | ✅ |
| Help's topic says what a machine needs (ssh with a key, atm installed and running) and what each failure means | ✅ |
| Readable in the dark and the light theme | ✅ |

On the harness, atm installed but not running, and atm not installed, look the same: nothing is at atm's socket.
corridor reports both as one state, so the words cover both ("install atm there if it isn't").

## Screenshots

A host that isn't found:

![Not found, dark](01-not-found-dark.png)
![Not found, light](01-not-found-light.png)

The connection refused:

![Refused, dark](02-refused-dark.png)
![Refused, light](02-refused-light.png)

No answer, the address named whole:

![No answer, dark](03-no-answer-dark.png)
![No answer, light](03-no-answer-light.png)

atm not running there, or not installed:

![Not running, dark](04-not-running-dark.png)
![Not running, light](04-not-running-light.png)

atm's versions apart, both shown:

![Versions, dark](05-versions-dark.png)
![Versions, light](05-versions-light.png)

*How to set up a machine*, Help at its topic:

![Help](06-help-dark.png)

## Not tested here

- **Windows' and macOS' resolver words** (*No such host is known*, *nodename nor servname provided*): unit-tested
  from the systems' own messages. The harness runs Linux only.
- **The real app window:** the dialog was shown in the e2e fixture, not the Tauri app. Its words come from the same
  atm-lib call (`Machines::add`) the CLI makes, and that call was run for real above.
