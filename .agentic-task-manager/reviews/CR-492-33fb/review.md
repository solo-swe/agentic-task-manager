+++
id = "01a2921b-1f22-76ff-888e-729f316033fb"
number = 492
title = "Review page: the document bar"
status = "approved"
tasks = ["ATM-1138"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T06:19:40Z
updated = 2026-12-20T06:38:32Z
+++

The review page's document bar, as docs/review-page-design.md §3 draws it.

- **Layout menu** (new `LayoutMenu.svelte`, Bits UI DropdownMenu): one button, "Layout: Split", opening Split, Unified and Final, then Wrap long lines and, where the range has others' lines, Color this review's lines. The menu stays open as items are picked. The ids `#review-wrap` and `#review-color` are kept on the menu items.
- **Annotations** is a labeled toggle beside it, and **Source or Rendered** labeled text buttons (only with a Markdown file).
- The navigation is pushed right and labeled: **Change** (previous and next change) and **Thread** (previous and next comment), then zoom and the threads toggle.
- The progress meter left the bar: the files' header now shows "N of M viewed", green once every file is viewed.

What to check:
- The bar in light and dark, and the Layout menu (screenshots in docs/test-reports/ATM-1138/).
- The comment navigation stays in the bar, labeled Thread: the design puts it in the threads sidebar, which the task didn't list; say if you want it moved.

Tests: component tests for the Layout menu and the viewed count; the page's tests and the e2e specs pick layouts and line options through the menu.
