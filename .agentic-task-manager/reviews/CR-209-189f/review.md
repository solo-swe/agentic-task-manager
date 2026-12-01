+++
id = "01a22f4a-ceca-711f-9b43-e7b57f58189f"
number = 209
title = "The document's own page: /projects/<id>/documents/<path>"
status = "approved"
tasks = ["ATM-806"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T01:49:21Z
updated = 2026-12-01T05:30:34Z
+++

A document's own page, `/projects/<id>/documents/<path>` (docs/tab-focused-layout-design.md §5.3), in either layout and on the web.

- **The viewer as a page:** `DocumentViewer` takes `page`: the same parts (the gutter, the contents, find, Copy path, Open on GitHub) in the page's place, at its width up to 1100 px, scrolling inside down to the status bar as the boards do. No window: nothing to move or resize, no Back or ×, and Escape closes only the find bar and the contents. A link to another document from the page opens that one's page.
- **The address:** the path after `documents/` is the document as `?doc=` writes it: `…/src/app.ts:L40-L45` its lines, `…/docs/x.md%23routes` a heading, each segment encoded on its own so slashes stay. `docOf`'s parsing is shared (`documentPageOf`, `documentPageAddress` in `documents.ts`); a segment `.` or `..` names no page. `PAGE_PATH`, `pages.rs`, the e2e server's copy, `docs/multi-project-api.md` §2.7, and the security doc (§3.3: the path is resolved and read exactly as `?doc=`'s).
- **Getting there:** the floating viewer's title bar has *Open as a page* (in place; ⌘-click a new tab). ATM-809 will make tab-focused's document links open the page directly.
- **Also:** the task page (ATM-805) now fits the window the same way (basis 0, as the boards), instead of `height: 100%`.

Worth a look: the page's width (1100 px) and that the page keeps no Back button of its own (the window's and the browser's Back do it).

**Tests:** unit (the address: read, write, round trip, `PAGE_PATH`; `documentPageOf` and `documentPageAddress`: lines, heading, encoded names, `.` and `..` refused); `pages.rs`; e2e (opened at its address with nothing to move or close and Escape doing nothing; from the viewer's link and Back; at lines, marked and in view). The checks, 2241 unit tests, clippy and fmt pass; the full e2e, 672 pass, the timed ones included (the app's tab switch 46–148 ms, against 200: the measurement CR-208 owed).
