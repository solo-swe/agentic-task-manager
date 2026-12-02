+++
id = "01a237c5-234d-72f4-bc10-a492992ccb1a"
number = 255
title = "The Workspaces screen: every workspace, its look and projects, a new one; a members read"
status = "open"
tasks = ["ATM-844"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T17:19:56Z
updated = 2026-12-02T18:49:36Z
+++

Round 2: the screen reworked after the review's four points.

## What changed
- **The look, in place:**
  - The form fields are gone.
  - The head shows the workspace's mark, large, and its name as the title.
  - A click on the mark opens its colors (None and the eight) and its icons (its initial and 24 emoji). One click picks one, saved at once; the menu stays open for the other.
  - The pen beside the title edits the name in place. Enter or leaving the box saves it, and Escape leaves it as it was.
  - A new workspace looks the same: its name in the title's place, focused, and its mark picked the same way. Create and Cancel sit where Make active and Delete are.
- **Delete:**
  - Its dialog and Remove's are now drawn at the end of the page's body (`Dialog`'s new `portal`), as the review popup was in ATM-863. Before, they were drawn inside the main area.
  - I couldn't reproduce the failure here: the old e2e passed in Chromium. So the delete test now also runs in WebKit (`@webkit`), and a new test deletes the workspace the window shows, with a project in it.
  - The Delete button no longer shares its ID with the dialog's elements.
- **The space:**
  - The list runs down the left of the whole main area, with a border, each workspace's mark and name over its count.
  - The workspace takes the rest of the width: a head band, then its projects as cards across it, each with its name, its folder, "missing" when gone, and Remove on hover.
  - Make active shows only when the window doesn't show the workspace; otherwise the head says "Active in this window".
  - The new workspace's projects are cards too, picked by a click.
- **Add project:**
  - It is now one menu under the button: projects atm knows, then **a folder**.
  - In the app, you type the folder's path and press Add. A folder with a project joins. A folder with none asks first, naming it ("… has no atm project yet. Set one up there?"), and Set up runs `atm db init`'s work there and adds it.
  - The webapp says a folder is added in the app; the server has no route that takes a path, by design (security doc, ATM-841).
  - When every known project is in already, the menu says so, and the folder way is still there.

## Not here
- **A native folder picker** (a Choose… button) needs `tauri-plugin-dialog`, a new dependency. On your yes it goes next to the path box, and hands the same command the same path.

## Tests
- **Component:**
  - `WorkspacesPage.component.test.ts`: rename in place (Enter, Escape, no change), picking the color and icons from the mark, the active one's badge, Add's "every project is in" and the empty workspace.
  - The draft's mark and its picked look.
  - New `WorkspaceAddProject.component.test.ts`: a folder by its path in the app, set up only after the confirmation, and a refusal.
- **Unit:** new `workspace-changes.test.ts`: the folder's commands, their answers, and that the browser or a `..` ID sends nothing.
- **e2e:** `workspaces-screen.spec.ts` updated, with the delete test in WebKit too and the new test of deleting the shown workspace.
- **Checks:** the check, 2615 unit tests, and the full functional e2e with WebKit (675) pass.
