# Test report: ATM-1043, the web dashboard lists remote projects to open in the app

Tested on 2026-12-14 in Chromium (Playwright) against this branch's build, with the e2e fixture's server listing two
projects of its own and two remote entries: the project *ATM* on the machine *Build box*, and all of the workspace
*work* on the machine *home*. The e2e test "the remote projects are listed under the cards, on their machine, to open
in the app (ATM-1043)" checks the same steps.

## Results

| Check | Result |
|---|---|
| The projects answer (`GET …/projects`, and the app's command) has `remote` beside `projects`, each entry with its machine's name (route and atm-lib tests) | ✅ |
| Adding a remote project or renaming its machine moves the answer's `ETag` (route and atm-lib tests) | ✅ |
| The Overview tab lists them under the project cards, under *On other machines*, a row each | ✅ |
| A project's row: its name there, then *on <machine>: open it in the app* | ✅ |
| All of a workspace's: *All projects of <workspace>* | ✅ |
| A row is listed only: no link or button, as `atm serve` connects to no other machine | ✅ |
| Not on the other tabs (Omniboard here) | ✅ |
| Nothing at all without remote projects, and an older server's answer without `remote` reads as none | ✅ |
| Readable in the dark and the light theme | ✅ |

## Screenshots

The Overview with two projects of its own and two remote ones:

![The overview](01-overview.png)

The rows, dark theme:

![The remote rows, dark](02-remote-rows.png)

Light theme:

![The remote rows, light](03-remote-rows-light.png)

## Not in this task

Opening a remote project is the app's (its machine commands, ATM-1036, and the remote project pages that follow); in
the web dashboard the row only says where it is.
