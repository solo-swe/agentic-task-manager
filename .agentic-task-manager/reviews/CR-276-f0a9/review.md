+++
id = "01a244f8-9111-768c-8235-0234a133f0a9"
number = 276
title = "CompMD’s sandbox is the boundary: atm’s filters over it removed (tabs draw)"
status = "approved"
tasks = ["ATM-896"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-05T06:51:10Z
updated = 2026-12-05T07:18:50Z
+++

CompMD's sandbox is the boundary: atm stops filtering what CompMD renders. This follows CR-275, where tabs still drew nothing.

**Why tabs drew nothing**
`packComponents` handed the sandbox only components with a built module. CompMD's basics (`tabs`, `tab`, `foldable`, `steps`) are the sandbox's own trusted components, with no module, so atm dropped them, and the page said "A tab here couldn't be drawn".

**Removed (atm's filters over CompMD)**
- `packComponents`: the sandbox now gets every component the processor names. It runs each at its trust level: the basics in the page, a pack's module in a strict frame, and a component a document defines itself in a strict frame (opaque origin, no network).
- `safeTree`'s image, link and raw HTML stripping, and `secureLinks`' link stripping. CompMD's renderer already follows links and shows images only by its own `safeUrl`, and keeps raw HTML to its own tags. `safeHref` goes with them.
- `allowedOrigins: []` in both requests, which only restated CompMD's default.

**What stays (integration, not filtering)**
- `projectTree` (was `safeTree`): a relative link becomes a document-viewer link, the viewer's relative image points at the files route as before, and a task key becomes a link to its task.
- `externalLinks` (was `secureLinks`): a link out of the dashboard opens in a new tab without access to the page.

**Images**
- The page's `img-src` is `'self' data: blob: https: http:` in atm serve's page (`page_csp`), the dev server's and the app's `tauri.conf.json`, so CompMD's image gate decides which images show. It asks the reader the first time an image's origin appears; an e2e test allows one and sees it load, with nothing fetched before the answer.
- A document's relative images are ATM-898's, now blocked on CompMD's next release: a per-view resolver in the sandbox's `open()`.

**Agent-facing text**
`/atm-create-tasks`' list of what renders, and the header of `atm docs compmd`. This was reviewed in writing in the security doc rather than in a sandbox run: it describes rendering only.

**Tests**
- Unit tests: the basics reach the sandbox; a document's own component reaches it as `strict`; `projectTree` leaves CompMD's tree as given; and the link and request tests are updated.
- e2e: tabs render and switch in the document viewer; a remote image is asked about, then loads.
- Checks run: svelte-check, ESLint and Prettier; 2,786 unit tests; the functional e2e suite; `cargo test` for atm-common and the app.

**Please check:**
- the security doc's ATM-896 entry and its I13 and I14 rows;
- that a document's own components now running in CompMD's strict frames is what you want;
- the image policy.
