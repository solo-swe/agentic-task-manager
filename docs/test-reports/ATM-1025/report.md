# Test report: ATM-1025, the code-block bar in the page's style

Tested on 2026-12-13 in Chromium (Playwright) against this branch's build, in light and dark mode (the Default
theme). The screenshots come from the e2e fixture: review CR-2 (its diffs, and a summary with a Rust block), a task
whose description has a TypeScript block, a Markdown document with a shell block, and a TypeScript source file in the
document viewer. The e2e test "a run's code bar: its language and lines, and Copy a text button in the page's style"
checks the bar's label and the Copy button's look by computed style.

The style follows the code blocks on compmd.dev's blog. The block is one bordered box, and the bar is a quiet strip
above the code: the language in bold monospace, then "· N lines", with Copy at the right as a text button. Copy has
no fill and no edge until hovered; on hover it gets the theme's border and a raised fill. Everything is in the
page's tokens and the theme's colors. In the diff, a run fills its column edge to edge, so it gets the bar without
the box.

## Results

| Check | Result |
|---|---|
| The diff, split and unified: bar with language and lines; Copy styled, not the browser's button | ✅ |
| Task text and a review's summary: the code block in a bordered box with the bar | ✅ |
| A Markdown document (the GitHub document style): the same box, with the style's code under the bar and no gap between them | ✅ |
| A source file in the document viewer: one bar over the whole file, the viewer's line numbers beside the code | ✅ |
| Light and dark mode | ✅ |
| Copy on hover: the theme's edge and fill | ✅ |
| e2e: reviews, documents and details specs (176 tests) | ✅ |
| Repository checks (tokens, American English, …), 900 tests | ✅ |

## Screenshots

### The diff, split (light)

Before, then after:

![Before](01-diff-split-light-before.png)
![After](01-diff-split-light-after.png)

### The diff, split (dark)

![Before](02-diff-split-dark-before.png)
![After](02-diff-split-dark-after.png)

### The diff, unified (dark)

![Before](03-diff-unified-dark-before.png)
![After](03-diff-unified-dark-after.png)

### A review's summary (dark)

![Before](04-summary-dark-before.png)
![After](04-summary-dark-after.png)

### Task text (light)

![Before](05-task-text-light-before.png)
![After](05-task-text-light-after.png)

### A Markdown document in the viewer (light)

![Before](06-doc-markdown-light-before.png)
![After](06-doc-markdown-light-after.png)

### A source file in the viewer (dark)

One bar over the whole file:

![Before](07-doc-source-dark-before.png)
![After](07-doc-source-dark-after.png)

### Copy on hover (dark)

![Copy hovered](08-bar-hover-dark-after.png)
