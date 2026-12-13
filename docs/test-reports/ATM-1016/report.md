# Test report: ATM-1016, Mermaid in the app on Windows

Tested on 2026-12-13 in a Windows 11 VM (dockurr/windows), in the installed app (the installer of ATM-1011, built from
this branch, atm 0.49.0), on a test project whose task MER-1 has a small flowchart in its description.

This task is an analysis ([the analysis](../../windows-mermaid-freeze-prototype.md)), so this report shows the bug
as it stands, before any fix. §5 of the analysis has the console's error from the same app.

## Result

| Check | Result |
|---|---|
| A ` ```mermaid ` block in a task's description is drawn in the app on Windows | ❌ not drawn |

The block shows as its source, with CompMD's note "A mermaid here couldn't be drawn; the console says why." The
text before and after it renders.

![MER-1's diagram, not drawn](01-diagram-not-drawn.png)

Once the fix the analysis recommends (A) is approved and made, the same task is checked again here, and this report
gets the "after" screenshot.
