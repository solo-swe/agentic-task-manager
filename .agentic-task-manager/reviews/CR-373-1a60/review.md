+++
id = "01a27148-c75b-76e6-9f87-4b7d40cf1a60"
number = 373
title = "Code-block bars in the page style, after compmd.dev"
status = "approved"
tasks = ["ATM-1025"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T21:22:04Z
updated = 2026-12-13T21:26:31Z
+++

CompMD's code-block bar (its language, line count and Copy, drawn on every code block since CompMD 0.20.0, and on every run of a diff) is now styled after the code blocks on compmd.dev's blog, using the page's tokens and the theme's colors.

- `dashboard/src/app.css`: a code block is one bordered box, and the bar is a quiet strip above the code. It shows the language in bold monospace, then "· N lines", with Copy as a text button. Copy has no fill or edge until hovered, then gets the theme's border and fill. It turns green while it says Copied. The Show code toggle on `render=both` blocks is in the accent color, with a ▸ that turns as it opens.
- `DiffCode.svelte`: a run fills its column edge to edge, so it gets the bar without the box.
- `doc-styles.css`: in every document style, the style's own code block sits under the bar with no margin or corners of its own (the GitHub style left a gap).
- e2e: "a run's code bar: its language and lines, and Copy a text button in the page's style" (computed styles: the label, Copy transparent and edgeless at rest, the theme's border on hover).

Please check the [test report](docs/test-reports/ATM-1025/report.md), which has before and after screenshots in light and dark: the diff (split and unified), a review summary, task text, a Markdown document, and a source file in the viewer (one bar over the whole file).

Checks: the reviews, documents and details e2e specs pass (176 tests), and so do the repository checks (900).
