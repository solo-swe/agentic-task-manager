# ATM-1051: the app writes to a remote project through its machine

Tested on 2026-12-14 in the real app (a debug build), against Docker machines over SSH, by ATM-1049's run
([its report](../ATM-1049/report.md), steps 25, 31 and 32). The screenshots are of the app's own window.

| Step | Expected | Happened | |
|---|---|---|---|
| On alpha @ box's CR-1, *Comment on the review*, then *Comment now* | the comment saved on box | on box's CR-1: `atm review comments CR-1` there lists *Looks right from the client.* ([09](09-remote-comment.png)) | ✅ |
| On omega @ gone's CR-1, gone paused, a comment sent, then gone killed while still paused | *may not have been made*, the page reloaded (docs/remote-projects-design.md §5.2) | *The connection to gone dropped before it answered: the change may not have been made. The page reloads; check it before trying again.* The comment stays in its box, to send again ([14](14-write-in-flight.png)) | ✅ |
| What reached gone, once it was started again | the comment once, or not at all | not at all: *CR-1: no comments* | ✅ |

Before this change, both comments were refused before they left: the app's local command was handed the page's
`<id>@<machine>` ID, which isn't a project ID here (ATM-1049's F1).

Two things seen, for you to decide (ATM-1049's report, F8 and F9):
- the dropped write's words show twice, in the page's banner and under the comment box;
- the comment written from the client shows as *Dev on box*, the machine's own git user.
