# Test report: ATM-1037, the Add machine dialog

Tested on 2026-12-14 in Chromium (Playwright) against this branch's build, the page playing the atm app (the e2e
fixture's `asApp`). The fixture answered the app's machine commands: `machine_suggestions` with three hosts of
`~/.ssh/config`, and each `add_machine` with its script (the connection's states on the page's channel, then its
answer). The e2e spec `add-machine.spec.ts` and the component tests `AddMachineDialog.component.test.ts` check the same
steps. atm-lib's tests check how the suggestions are read and each failure's words, and the app's tests check the
`machine_suggestions` command.

## Results

| Check | Result |
|---|---|
| The Workspaces screen has a *Machines* heading with *Add a machine* in the app; the browser has neither | ✅ |
| The form: host, user (optional), port (optional), and a line on what atm uses of ssh and that atm must run there | ✅ |
| The hosts of `~/.ssh/config` suggested under the host field (patterns and hosts already added left out), filtered as you type; a pick fills the host | ✅ |
| Suggestions that come later than 300 ms, or not at all, are left out without a word (unit test) | ✅ |
| A host, user or port that can't be one is refused in the dialog, and no machine is reached | ✅ |
| *Connecting to build-box…* while the connection opens | ✅ |
| A new host key: its fingerprint to check, *Trust and connect* adds it again trusting that key | ✅ |
| corridor installing its bridge: a progress bar and how much is sent of how much | ✅ |
| A Tailscale approval: *Open approval page* opens the URL in the browser, and the dialog goes on once the connection does | ✅ |
| Added: atm's version there, and its name in atm, changed on *Done* (or kept when unchanged; a refused name said) | ✅ |
| Each failure stops with its title and what to do: a changed host key, authentication, no build for its system, corridor not installed, atm not running, atm too old or too new, unreachable | ✅ |
| *Try again* goes back to the form with what was typed | ✅ |
| Closing the dialog while connecting leaves what the connection later says unread | ✅ |
| Readable in the dark and the light theme | ✅ |

## Screenshots

The Workspaces screen in the app, with *Add a machine*:

![The Workspaces screen](01-workspaces-screen.png)

The form, with the suggestions:

![The form, dark](02-form-suggestions-dark.png)
![The form, light](02-form-suggestions-light.png)

Connecting:

![Connecting](03-connecting-dark.png)

A new host key to confirm:

![A new host key, dark](04-host-key-dark.png)
![A new host key, light](04-host-key-light.png)

corridor installing its bridge:

![Installing, dark](05-installing-dark.png)
![Installing, light](05-installing-light.png)

Added, with its name in atm:

![Added](06-added-dark.png)

A Tailscale approval:

![Approval](07-approval-dark.png)

Failures: atm not running there, authentication, a changed host key:

![atm isn't running](08-not-running-dark.png)
![Authentication failed](09-auth-failed-dark.png)
![The host key changed, light](10-host-key-changed-light.png)

## Not in this task

- **Tailnet suggestions** (`tailscale status --json`): atm would have to run `tailscale`, and I24 lets it start only
  git, itself and the browser opener. This needs the user's decision first. A tailnet machine is added by typing its
  MagicDNS name, like any other host.
- **The Machines list** on the Workspaces screen and the machine's details are ATM-1042's. Choosing the machine's
  projects once it is added (§3.4) is ATM-1038's.
