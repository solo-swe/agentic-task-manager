# ATM-1109: the workspace icon picker scrolls only vertically

Tested on Linux against the build (`pnpm run build:page`), in the app as the e2e fixture plays it, on the Workspaces
screen: a workspace's icon and color button, then the icon grid.

## What was wrong, and the fix

The grid's ten columns were `1fr`, which is `minmax(auto, 1fr)`: a column can't shrink below its button's automatic
minimum width. The square buttons (`aspect-ratio: 1`) can get a wider one, depending on the engine, so where the
vertical scrollbar takes space the row can come out wider than the box. With `overflow-y: auto`, `overflow-x` was
`auto` too, so the row then scrolled sideways.

Now the columns can shrink (`minmax(0, 1fr)`, and `min-width: 0` on the buttons), `overflow-x` is `hidden`, and the
scrollbar's gutter is kept (`scrollbar-gutter: stable`). So the grid is as wide whether the scrollbar overlays or
takes space.

## Steps and results

1. In Chromium, with scrollbars shown and taking space as on Windows (headless Chromium hides them; the test turns
   that off): ten icons a row, whole and square, the scrollbar beside them, no sideways scrollbar.

   ![Chromium, the top of the grid](chromium-top.png)

2. Scrolled to the end: still ten a row, nothing cut at the right.

   ![Chromium, scrolled down](chromium-scrolled-down.png)

3. In WebKit (the app's engine on macOS): the same grid; its scrollbar overlays here.

   ![WebKit, the top of the grid](webkit-top.png)

## What was not run

- The overflow itself didn't reproduce on Linux: before the fix, Chromium with a 15 px scrollbar still fit ten icons
  a row. The fix works whatever the engine's minimum width is, and the test checks what it promises: no sideways
  overflow, none to show, ten whole square icons a row, with a scrollbar that takes space.
- **Not checked:** the app on Windows, and on macOS with "always show scrollbars", where it was seen. Both need the
  real machines (the Windows VM is started only when asked).

## Checks

- e2e: `workspace-icons.spec.ts`, new, in Chromium with scrollbars shown and in WebKit (`@webkit`). It checks:
  - `scrollWidth` equals `clientWidth`, and `overflow-x` is hidden;
  - the grid scrolls down;
  - ten icons a row, each whole and square;
  - Chromium's scrollbar takes its space.

  Before the fix it fails. `workspaces-screen.spec.ts` and the icon test in `app.spec.ts` still pass in both
  engines.
