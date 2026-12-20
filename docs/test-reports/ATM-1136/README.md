# ATM-1136: the review page's header, on one page

Tested on the built dashboard, in Chromium at 1400 × 760, against the e2e suite's fixture server (a review of three
rounds, one file, one open thread), light and dark.

## The page

The Overview, Diffs and Comments sub-tabs are gone. One page shows the files, the diffs and the threads at once.

- **Header:** the reference and title, whose turn it is (_Waiting on you_), Poke the agent, Request changes, Approve
  with its other decisions (▾), and More (Close review, Skip task).
- **The bar under it:** Files (the tree) and Threads (the sidebar) toggles, the round menu, the review's tasks, and
  the counts (_1 open · 0 resolved_).
- **Threads sidebar:** for now it holds the old Overview's About (the description, the shown round's note, and one
  line of facts: author, who decides, branch, files and lines) and the Comments list, until ATM-1137 builds it.

![The page, dark](page-dark.png)
![The page, light](page-light.png)

## The round menu

Each round alone (_Round 3_, with its note's first line), the rounds since an earlier one, and the whole review. The
one shown is checked. The trigger names it: _Round 3 of 3_, _Rounds 2 to 3_, _The whole review_, or _Now, as it is
being made_ for a live review.

![The round menu, light](round-menu-light.png)
![The round menu, dark](round-menu-dark.png)

## More

Close review and Skip task, each with what it does. Picking one opens the decision form once the menu has closed,
with its _Why_ box.

![More, dark](more-menu-dark.png)
![More, light](more-menu-light.png)

## Checked by tests

- The component tests (ReviewPage, ReviewHeader, ReviewOverview) and `page.test.ts`: the turn text, the order of
  the header's buttons, the round menu's spans and labels, More's items, and the facts line.
- The e2e specs (`reviews.spec.ts`, `review-page.spec.ts`, `app.spec.ts`) in Chromium and, for those tagged, WebKit:
  old `/diffs` and `/comments` addresses open the one page, the round menu asks the server for each view, and
  Close and Skip go through More.
- One fix came out of the narrower diffs: a line number sat up to half a pixel off its text, a different way wrapped
  and unwrapped, from its row's whole-pixel rounding. Each number now takes the rounding back.
