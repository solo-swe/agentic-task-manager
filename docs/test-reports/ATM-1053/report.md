# ATM-1053: the Workspaces screen lists a workspace's remote projects

Tested on 2026-12-14 in the real app (a debug build), against Docker machines over SSH, by ATM-1049's run
([its report](../ATM-1049/report.md), step 20). The screenshot is of the app's own window.

The `default` workspace lists alpha on box (one project, added with the CLI), all of alt's default workspace (added
with the CLI), and omega on gone (added in the app's Add machine dialog just before).

| Step | Expected | Happened | |
|---|---|---|---|
| `default` on the Workspaces screen, right after omega was added through the Add machine dialog | its remote projects after its own, grouped by machine, and counted | *On box*: alpha; *On alt*: *All projects of its default workspace*; *On gone*: omega. *Projects 3*, and *3 projects* in the left column ([19](19-workspace-remote-projects.png)) | ✅ |

The first time through, this step found a problem, now fixed in this task's second commit. The screen read the
workspace's projects only when it opened, so it showed *2* while the left column said *3*: omega was added by the
dialog after the screen had read them. The screen now reads them again whenever the workspaces are reloaded, by its
own changes, the dialog's or another window's. A component test covers it (*reads its projects again when the
workspaces are, so a project added elsewhere shows*).

The remote-projects and Workspaces e2e specs pass (22 tests).
