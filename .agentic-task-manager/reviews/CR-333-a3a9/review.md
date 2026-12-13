+++
id = "01a265d0-6501-7478-80d1-16d76f7da3a9"
number = 333
title = "Print or save a document as PDF from the document viewer"
status = "approved"
tasks = ["ATM-909"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T15:54:45Z
updated = 2026-12-12T05:27:01Z
+++

**Print / Save as PDF** from the document viewer, and from a document's page. A *Print* button in the viewer's toolbar opens the system's print dialog, whose Save as PDF makes the file. It prints the document as CompMD drew it; atm doesn't render or change it.

**How it works**
- `documents/print.ts` marks the viewer being printed `data-print-root` and opens the dialog.
  - In the browser, the dialog is `window.print()`.
  - In the app, it is the new `print_window` command, because WKWebView prints nothing for `window.print()`.
- While the dialog is up, the page is put in light mode (`data-mode`), so a dark page doesn't print light text on white paper. CompMD's frames follow the mode too.
- Both changes are undone on `afterprint`, or at the page's next click or key. The app's dialog may not report when it closes, but it blocks input while it is up.
- The print styles (`app.css`, `@media print`):
  - hide everything that neither holds nor is inside the marked viewer (using `:has`);
  - take away the viewer's window: its fixed place, size, scroll and zoom transform, so the document runs over as many pages as it needs, at its own size;
  - hide the toolbar, the contents, the find bar, the grip and the link marks;
  - keep the page style.
- Pre, figures, images, SVG, iframes, blockquotes and table rows avoid breaking across pages. Headings stay with what follows. Table heads repeat on each page.

**App**
- `print_window` is on the calling window only and takes nothing. It is in the capability (`allow-print-window`), `build.rs`, the handler list, and both window-command tests.
- `docs/security-architecture.md` has a paragraph on it. The file is written by the system's dialog, never by atm.

**Look at**
- The light mode shows briefly in the app before the dialog opens: two frames, so the change reaches CompMD's frames first.
- I couldn't try the macOS dialog itself here. The command is Tauri's `WebviewWindow::print`, and the app tests call it.

**Tests**
- `print.test.ts`: the browser's dialog vs the app's command, what the page shows when the dialog opens, undoing it on each of the three events, a page without a mode, and no second print while one is in progress.
- `DocumentViewer` component: the button prints this viewer, through the app's command only in the app; no button before the document is shown.
- e2e `documents.spec.ts`, Chromium and WebKit: light and marked when the dialog opens. With print media emulated, only the document shows, unzoomed, static and as tall as itself. After `afterprint` the page is back as it was.
- The app's window-command tests call `print_window`.

**Checks:** documents.spec 65 passed. vitest, coverage, svelte-check, eslint and clippy are clean.
