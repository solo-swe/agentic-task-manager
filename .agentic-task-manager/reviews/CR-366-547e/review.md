+++
id = "01a26ebf-780c-7634-82aa-969e3cfd547e"
number = 366
title = "Submit and Poke popups get the shared button styles"
status = "open"
tasks = ["ATM-1022"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T09:32:51Z
updated = 2026-12-13T09:32:51Z
+++

**Cause:** ATM-863 (cb884c15, released in **0.47.0**, not 0.49.0) moved the Submit and Poke forms into a Bits UI portal at `<body>`. The page's shared `.review-button` styles only apply under `.review-page` or `.review-title-row` (ATM-830), so the buttons in the portal lost them. Measured in Chromium before the fix: 0 px radius and 0 px padding.

**Fix** (`ReviewPage.svelte`): the four shared button rules now also match under `.review-submit`, the class both popups have.

**Why no test caught it:** no screenshot covered the review page, and the specs check roles and states, not looks. Now:
- **e2e** (`reviews.spec.ts`): the Submit and Poke popups' buttons have the same radius, padding, font size and flex layout as the title row's Poke button. This catches any later break of this scoping.
- **Screenshots** (`visual.spec.ts`, dark and light): the Submit popup with its three buttons. The baselines were made in the pinned container. The other 84 baselines are unchanged.

Other portaled content (the workspace, project and context menus) uses global styles and isn't affected.

**To check:** the two new baselines (styled buttons, the check beside Approve's label), and the popup itself in the app.
