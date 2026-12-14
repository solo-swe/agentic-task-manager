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

Two things seen (ATM-1049's report, F8 and F9), both decided on CR-404:
- **F8, fixed in round 3:** the dropped write's words showed twice, in the page's banner and under the comment box.
  A refusal of a comment, a reply, an edit, a poke or a draft is now said only under its box, which keeps what was
  typed; a decision's or a close's refusal still shows above the page, as nothing else says it. Screenshot 14 is
  from a run after the fix (the same run's 38 steps all held), and the e2e spec checks it (*while its machine is
  away, refused before it leaves, said once under the box*).
- **F9, fine as it is:** the comment written from the client shows as *Dev on box*, the machine's own git user.
