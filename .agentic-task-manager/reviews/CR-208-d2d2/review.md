+++
id = "01a22f3c-31cb-7690-bbcb-93542c82d2d2"
number = 208
title = "The task's own page: /projects/<id>/tasks/<key>"
status = "approved"
tasks = ["ATM-805"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T01:33:23Z
updated = 2026-12-01T05:31:06Z
+++

A task's own page, `/projects/<id>/tasks/<key>` (docs/tab-focused-layout-design.md §5.3), in either layout and on the web.

- **One component, two places:** the details panel's content moved into `TaskDetails.svelte` (its header, chips, rail and sections, as they were: the same ids, so the existing specs keep working). `DetailPanel` keeps the overlay, Escape and which task is open; the new `TaskPage` shows `TaskDetails` at the page's width (up to 960 px), with no × (Back leaves it).
- **The address:** `lib/address.ts` reads and writes the path (`taskpage`, a path parameter like a review's), `taskPageOf` and `taskPageAddress`; `PAGE_PATH`, atm-api's `pages.rs`, the e2e server's copy (which also lacked `/list` and `/new`), and `docs/multi-project-api.md` §2.7. The key is found as `?task=` finds one (an earlier key, an alias, the ID; archived too); one that names no task says so.
- **Getting there:** the details panel's header has *Open as a page* (in place; ⌘-click a new tab). ATM-809 will make tab-focused's clicks open the page directly.
- **A fix it needed:** the page's tab reads as the default view, so the Sprint filter wrote `?sprint=` onto it as a new history entry and Back stayed on the page. The task page is now among the pages that never gain it (with a review's page, the Inbox and Documents).
- **Security doc:** an entry for the new page path (§3.3).

Worth a look: *Open as a page*'s icon and place in the header, and whether the page should keep the board's Sprint filter in its address (it doesn't now).

**Tests:** unit (the address: read, write, round trip, `PAGE_PATH`, the item; `TaskPage`: shown, missing); `pages.rs`; e2e (opened at its address, from the panel's link and Back, a missing key). The checks, 2229 unit tests, clippy and fmt pass. The full e2e: 666 pass; one `@timed` test (the app's tab switch, 233 ms against 200) failed with the machine at load 13 to 21, after passing at 151 ms in the run before. It will be measured again on a quiet machine before this is done.
