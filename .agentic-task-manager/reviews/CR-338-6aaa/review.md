+++
id = "01a26788-8632-77a8-a0a7-aea43b2f6aaa"
number = 338
title = "Relative images resolved by each CompMD view: viewer, review sides, task text, app"
status = "approved"
tasks = ["ATM-898"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T23:55:30Z
updated = 2026-12-12T05:26:56Z
+++

ATM-898, unblocked by CompMD 0.18.0’s per-view resolver (atm is on 0.20.0 since ATM-965). Each CompMD view now resolves its text’s relative images itself, where atm used to rewrite them in the tree.

What to check:

- **The resolver:** documentFolder in dashboard/src/lib/compmd.ts.
  - It resolves a relative image, font or file from the document’s folder; task text resolves from the project’s root.
  - The resolved path goes to the source’s files-route address.
  - A path leaving the project, or malformed, resolves to data:, so nothing is asked for and the alt text shows.
  - A relative link stays as written: projectTree has already made it a viewer link.
  - projectTree’s localImage rewrite is gone.
- **CompMd.svelte:** passes resolve to the sandbox’s open(). It reads the props when CompMD asks, so a view kept for another document resolves from that one’s folder. In the app it also passes files: appFile (api/images.ts), which reads the address through the app’s existing file command.
- **Where images now show:**
  - **Document viewer:** working copy, as before. References and raw img now resolve too.
  - **A review’s rendered sides:** each at its own revision (files route with at=). Before, they showed alt text.
  - **A task’s description, notes and questions:** from the project’s root. Before, they loaded against the page’s address.
  - **The app:** shown from a blob: URL. Before, alt text.
- **Fixture fix (e2e helpers):** the app’s fake document command returned the stored route answer, so in the app a working-copy document never left Loading… The existing tab-focused test passed anyway, because it only measures layout. The fake now answers the document, or the refusal as the app’s error. The fake also gains the file command.
- **Docs:** V5 and the Images rule in docs/compmd-viewer-design.md. docs/security-architecture.md gains an ATM-898 section: no new entry point; the files route’s checks; the app’s file command; the image gate. The app’s old “accepted” alt-text item is gone.
- **Agent sandbox:** the create-tasks skill’s line on images changed, so the agent sandbox must run before the release PR.
- **Release notes:** a CHANGELOG entry under Fixed. WHATS-NEW is at its six bullets, so no bullet; say if you want one in place of another.

Tests:
- Unit, integration and checks: 3184. New: documentFolder’s cases, appFile, and CompMd’s open() options in the browser, in the app and without imageUrl.
- svelte-check, eslint, prettier and pnpm run check.
- The functional e2e suite in Chromium and WebKit: 765 passed. New: a reference and raw img; one leaving the project; a task description’s image; the app’s blob image; a review’s two sides at their revisions.
- atm-cli’s nextest: 331.
