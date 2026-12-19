# ATM-1130: a comment follows its line from its blame origin

Tested on 2026-12-19 in Chromium, against the build, in an 1100×900 window. The page is CR-2's Diffs tab at round 3,
as atm answers it once it has followed each comment from the line it was made on.

## What the page shows

| Light | Dark |
|---|---|
| ![](followed-light.png) | ![](followed-dark.png) |

- *Why upper case?* was made on `src/old.rs`, line 2, in round 1. A rename moved the file, and a line was added above
  it. atm found the line on `src/a.rs`, line 3, in round 3, so the thread sits there, on the file it is in now.
- *Count once.* was on lines 7–8, which a later commit changed. atm names that commit (`abcdef0`), and the note links
  to the round and lines where the comment was made. The lines as they were (the snippet) are under it. The thread
  isn't drawn again as a comment on the whole file: before this change, a drifted comment with no place in the round
  shown was.

## The same review in the terminal

`atm review comments` prints where each thread stands in the latest round after the comments, as in the CLI suite's
test (*a comment on a file an earlier round changed follows its line in later rounds, outdated once changed*):

```
Where they stand:
  t1: on a.txt, line 3 in round 3
```

and, once its line changed:

```
Where they stand:
  t1: outdated in round 4: commit 3f2a…(12 characters) changed its line (made on round 2, line 2)
```

## Tests

- e2e, `reviews.spec.ts`: *a comment follows its line to the file a rename moved it to; an outdated one names the
  commit, with its snippet*.
- Unit, `page.test.ts`: a chain on the file a rename moved its line to; a drifted one with no place isn't a whole
  file's.
- CLI suite, `reviews/lifecycle.test.mjs`: a comment on `a.txt` made on a round that changed only `b.txt`, then followed
  through a line added above it (round 3) and outdated by the commit that changed it (round 4).
