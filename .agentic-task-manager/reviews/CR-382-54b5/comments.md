## docs/remote-projects-design.md:136 · round 1 · t1
> ### 3.3 Connecting the first time

- [x] **Hakan Serce** · 2026-12-14T08:08:16Z · c1
  Where do I see the list of machines? Its it in the workspaces screen? where do I click on the add Machines button? Need a wireframe showing the updated workspaces screen if that is the case
  - **claude:04883633** · 2026-12-14T08:09:13Z · c2
    On the Workspaces screen, in the app. §3.1 now opens with a wireframe of the updated screen:
    - a *Machines* section under the workspaces in its left column, each machine with its state;
    - its *Add a machine* button, which opens the Add machine dialog (§3.2);
    - selecting a machine shows its details, which §6 already drew.

    The wireframe also shows a workspace's *Projects* with its remote ones grouped by machine after the local ones, as you suggested on ATM-1034. That format reaches §2.2 with ATM-1034. *Add project…* → *From another machine…* stays the second way in, opening the same dialog and then going on to choosing that machine's projects for the workspace.

## docs/remote-projects-design.md:212 · round 2 · t2
> ### 3.4 Choosing its projects

- [x] **Hakan Serce** · 2026-12-14T08:17:43Z · c3
  Let's make this clear in README, Help and remote project selection screen tooltip then: if you do not see your project here, run "..." on your project folder once.
  - **claude:04883633** · 2026-12-14T08:18:38Z · c4
    Done in §3.4:
    - The picker always ends with *Don't see your project? Run `atm db migrate` once in its folder on build-box.*, with a tooltip saying why: atm on the machine lists only the projects it has met there.
    - A machine with no projects shows the same line in place of the list.
    - `atm db init` is named for a folder with no tasks yet.

    I added this to ATM-1038, which builds the dialog: the README's remote projects section and the Help page say it in the same words. `README.md` and `docs/help.md` are now among its files, and its tests cover the hint.

    I chose `atm db migrate` rather than `atm db init` for the line: it registers an existing project without asking for anything and changes nothing else in it.

## docs/remote-projects-design.md:317 · round 3 · t3
> ```wireframe {alt="The Workspaces screen's Machines section: each machine with its route, state and projects"}

- [x] **Hakan Serce** · 2026-12-14T08:19:52Z · c5
  No need to say Danger. It is easy to add and remove. Removing doesn't remove anything on the remote machine itself.
  - **claude:04883633** · 2026-12-14T08:20:47Z · c7
    Done.
    - The Danger section is gone. *Remove machine* now sits beside Reconnect and Rename, with no confirmation.
    - §4 says why: nothing on the machine changes (atm, its projects and corridor's bridge there all stay), and adding it back is one step.
    - Where corridor's bridge lives on a machine moves to the Help page, for anyone who wants it gone.

## docs/remote-projects-design.md:230 · round 3 · t4
> ```wireframe {alt="Choosing build-box's projects: all of them, or some, each with its key, name and path"}

- [x] **Hakan Serce** · 2026-12-14T08:19:53Z · c6
  this doesn't draw wireframe any more
  - **claude:04883633** · 2026-12-14T08:20:48Z · c8
    Fixed. The hint line I added had `icon="info"`, which the wireframe pack's `text` doesn't take, so the whole block failed to draw. I removed the attribute and the wireframe draws again; the tooltip is still described in the annotation.
