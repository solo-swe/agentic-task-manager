# Test report: ATM-519, the desktop app on Windows 11

Tested on 2026-12-13 in a Windows 11 VM (dockurr/windows), driven through its screen, with the app installed by the
installer of ATM-1011 (cross-built from this branch; [its report](../ATM-1011/report.md) covers the installer, SmartScreen and `atm` on
the PATH). The window has no decorations: the page draws the title bar, the menus and the window buttons. The project
is a small test project, MER.

## Results

| Check (design §2, §6) | Result |
|---|---|
| Snap layouts on hovering the page's maximize button | ❌ not shown (Win+Z shows them for the window) |
| Resizing from the edges | ✅ every edge, with the resize cursors; also the window menu's Size |
| The system window menu, Alt+Space | ✅ |
| Dragging by the title bar; a double click maximizes and restores | ✅ |
| The menu's accelerators with the native menu hidden | ❌ they don't fire (the menus work when clicked) |
| Smoke: the installer, `atm` on PATH in a new terminal | ✅ (ATM-1011's report) |
| Smoke: a project opens | ✅ |
| Smoke: printing | ✅ Windows' print dialog with the document alone |
| Smoke: Check for Updates answers | ✅ "atm 0.49.0 is up to date" |

The two ❌ are what the design asks to decide (recorded in [§2 and §6](../../app-desktop-ui-design.md#2-the-title-bar)):

- **Snap layouts on hover.** Windows offers them only over what its hit test calls a maximize button. A page's button
  gets them only by subclassing the window to answer `WM_NCHITTEST` with `HTMAXBUTTON` there, a hack by the design's
  measure. The design's fallback is the system's title bar on Windows. The question is whether hover snap layouts are
  worth that.
- **Accelerators.** WebView2 has the keyboard, so a hidden menu's accelerators never fire. The design's decided fallback
  is for the page to handle the menu's keys from its definition. That is a follow-up task to add.

Also seen:

- At first launch the window was taller than this VM's screen: the status bar was under the taskbar until the window
  was maximized or resized. The size is the saved or default one (1280×860 at the VM's scaling). Whether a smaller
  real screen gets the same wasn't tested.
- On the document viewer, its toolbar fills the title bar's middle, so less of the bar is left to drag the window by.

## Screenshots

### The window

First launch. The window is larger than the screen, so its status bar is hidden:

![First launch](00-first-launch.png)

Hovering the page's maximize button shows its tooltip, but no snap layouts:

![Hovering maximize](01-maximize-hover.png)

Win+Z shows the snap layouts for the same window, so the system has them:

![Win+Z](02-win-z-snap-layouts.png)

Alt+Space opens the system window menu:

![Alt+Space](03-alt-space.png)

The menu's Size resizes the window from the keyboard:

![Size from the window menu](04-size-from-system-menu.png)

Dragging the bottom edge:

![Bottom edge](05-bottom-edge-drag.png)

The left edge shows the resize cursor, and dragging it resizes the window:

![Left edge cursor](14-left-edge-cursor.png)

![Left edge](15-left-edge-drag.png)

Dragging the window by an empty part of the title bar moves it:

![Title bar drag](16-title-bar-drag.png)

A double click on the title bar maximizes it, and a second one restores it:

![Double click](17-double-click-maximizes.png)

The right edge, once on screen:

![Right edge](18-right-edge-drag.png)

### The menus and their keys

Ctrl+B (Show Sidebar), then Ctrl+, (Settings): nothing happens:

![Ctrl+B and Ctrl+comma](06-ctrl-b-ctrl-comma-nothing.png)

The page's View menu lists Show Sidebar with Ctrl+B:

![The View menu](07-view-menu.png)

Clicked, the item works (the sidebar folds to its rail):

![Show Sidebar clicked](08-show-sidebar-clicked.png)

Ctrl reaches the page: Ctrl+A selects it. So the keys arrive, and only the hidden native menu doesn't act on them:

![Ctrl+A](09-ctrl-a-reaches-page.png)

### Smoke test

Help has About and Check for Updates…, where the design puts them on Windows:

![The Help menu](10-help-menu.png)

![Check for Updates](11-check-for-updates.png)

A document opened from a task's link, then its Print button:

![The document viewer](12-document-viewer.png)

![The print dialog](13-print-dialog.png)
