+++
id = "01a235c9-84a3-7462-a672-46990e4b8a92"
number = 245
title = "A reply arriving no longer moves the document: the bar never wraps on news"
status = "approved"
tasks = ["ATM-866"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T08:05:28Z
updated = 2026-12-02T16:11:39Z
+++

Reviewing a document, an agent's reply moved the page and could lose what was being written.

## The cause
Not a redraw: the review's bar (its tabs, then the Diffs tools, wrapping) grew a line when the reply arrived. The tabs' **"1 new"** badges, and with a new round the **"Round N new"** button and the Round picker's longer **"(new)"** option, made the tools wrap under the tabs: the whole file, 48 px lower, under the reader. In WebKit (the app) there's no scroll anchoring to hide it.

## The fix (`ReviewPage.svelte`)
- The tabs' "new" badges sit over the tab's top corner, taking no room.
- "Round N new" sits over the Round picker's top corner, likewise, still pressable.
- The Round picker's options lose " (new)": the button says it, and the picker keeps its width.

## Tests
A new spec (`reviews.spec.ts`, Rendered, `@webkit`): a reply half written on a chain and a comment half written with its cursor inside, then the agent's reply arrives, then a new round: the document doesn't move, both boxes keep their text, the comment its focus and cursor. Full e2e passed (one WebKit jump test failed once under load and passes alone).

## To check
How the badges look over the tab's corner, and the "Round N new" button above the picker. ATM-863's form closing at once wasn't explained by this.
