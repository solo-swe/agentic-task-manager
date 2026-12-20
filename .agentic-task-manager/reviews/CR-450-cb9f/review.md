+++
id = "01a28a79-9444-72fa-b488-8fe912a0cb9f"
number = 450
title = "A files round’s rendered documents load the images and files they refer to"
status = "approved"
tasks = ["ATM-1105"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T18:45:53Z
updated = 2026-12-19T03:01:01Z
+++

A files round's tree holds only the files it names, so a rendered document asked that tree for its images and got a 404 for each one (CR-359 round 3 showed none of its 11 screenshots).

Now the page works out which of the view's sides are a files round's tree (`filesRoundTrees` in `reviews/page.ts`): round N's side when N is a files round, and round M's when the view is since a files round M. Such a side loads the round's own files at the tree and every other file (images, data files, imports) from the working copy. Range rounds are unchanged.

**Fixtures:** the e2e spec's rounds were files rounds that listed no files, which can't happen. They are now commit ranges, which is what their `base1`/`head3` revisions already said.

**Checks:**
- unit, with coverage: 2,174 passed;
- svelte-check and eslint: clean;
- full e2e: only the 13 that also fail on HEAD;
- CR-359 round 3 under this build's atm: 11 of 11 images load (`docs/test-reports/ATM-1105/`).

The app and remote projects weren't run, as they need Docker.
