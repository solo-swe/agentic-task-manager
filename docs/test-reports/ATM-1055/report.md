# ATM-1055: the offline banner counts down to the next retry

Tested on 2026-12-14 in the real app (a debug build), against Docker machines over SSH, by ATM-1049's run
([its report](../ATM-1049/report.md), steps 27 and 28). The screenshots are of the app's own window.

| Step | Expected | Happened | |
|---|---|---|---|
| gone stopped, on omega @ gone's board | offline, dimmed, read-only, the last answer kept, *Retry now* | *gone offline · retrying…*, over the last answer ([11](11-machine-offline.png)) | ✅ |
| The banner's words, read every 1.5 s | the seconds to the next retry count down, then *retrying…*; never stuck at *retrying in 0 s* | *retrying…* → *retrying in 1 s* → *retrying in 1 s* → *retrying…* → *retrying in 5 s* ([20](20-offline-countdown.png)) | ✅ |

Two readings 1.5 s apart both say *1 s*. That fits a retry between them, with the next wait starting over; the run
reads the words only, so it can't tell. When a retry is due, the banner says *retrying…*, where it used to stay at
*retrying in 0 s* (ATM-1049's F5). The countdown is unit- and e2e-tested with a fake clock (*retrying in 7 s* after
3 of 10 s, then *retrying…*).
