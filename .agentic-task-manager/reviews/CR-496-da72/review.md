+++
id = "01a29251-75ea-7015-a5db-c1dde52dda72"
number = 496
title = "A draft comment survives every update to the review page"
status = "approved"
tasks = ["ATM-980"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T07:19:01Z
updated = 2026-12-20T07:25:03Z
+++

A comment being typed now stays where it is when the page is rebuilt under it.

- The line pick in DiffView remembered its place as positions in the diff's current layout. Now it remembers the lines themselves, and when the diff is rebuilt (others' updates shown with the icon or the toast) it finds those lines again, opening a folded run if they are in one. The box keeps its text and its lines.
- Others' updates are already held until you press the icon (ATM-1140), so nothing you didn't ask for rebuilds the page while you type.

**Check:** type a comment on a line, get a reply from someone, press the icon beside Poke. The box should stay on its line with its text.

**Tests:** in review-page.spec, each kind of update now has a second case: the update is shown with the icon while a comment is open, and the comment must keep its text and line.
