# Test report: ATM-1026, the system's title bar on Windows

Tested on 2026-12-13 in the Windows 11 VM (WebView2 158). The app is this branch's release build, cross-compiled
(`cargo xwin`) and installed with its NSIS installer. The project has a task with a Mermaid diagram (MER-1).

## Results

| Check | Result |
|---|---|
| Windows draws the title bar: the window's name, its own minimize, maximize and close buttons | ✅ |
| The page's two rows sit under it: the menus and the tab's title, with no window buttons drawn by the page | ✅ |
| Snap layouts on hovering maximize | ✅ |
| Alt+Space opens the system menu (Restore, Move, Size, Minimize, Maximize, Close) | ✅ |
| A double click on the title bar maximizes, and again restores | ✅ |
| Dragging the title bar moves the window | ✅ |
| Dragging on the page's menu row doesn't move the window | ✅ |
| The page's menus open, with their shortcuts (View) | ✅ |

The page's side is also covered by the tests:
- the Windows shell in `AppTitleBar.component.test.ts`: menus, no window buttons, a press on the bar sends nothing;
- the e2e title bar test's Windows step: no buttons, and a click, double click or press on the sidebar's top
  calls no window command;
- `windows.rs`'s unit tests: the shell, and `page_draws_frame` only on Linux.

## Screenshots

Before: the undecorated window, with the page drawing its own buttons (ATM-519's spike).

![Before](01-before-page-drawn-bar.png)

After: Windows' title bar, with the page's rows under it.

![The system's title bar](02-system-title-bar.png)

Snap layouts, on hovering maximize:

![Snap layouts](03-snap-layouts.png)

Alt+Space:

![The system menu](04-alt-space.png)

A double click on the title bar maximizes it, and another restores it:

![Maximized](05-double-click-maximized.png)

![Restored](06-double-click-restored.png)

Dragged by the title bar:

![Dragged](07-dragged.png)

A drag on the page's menu row leaves the window where it was:

![Not dragged](08-page-row-not-dragging.png)

The page's View menu:

![View menu](09-view-menu.png)
