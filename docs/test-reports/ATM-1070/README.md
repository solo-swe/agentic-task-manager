# ATM-1070: CompMD components in the dashboard and the app

One document with an example of each component (timeline, chart, badge, rating, sticky note, tabs, steps, foldable,
card, mermaid), each the pack's own example from compmd.dev, opened in a local project and in a remote project
(`tests/remote-e2e/`'s Docker harness: the app in the client container, the remote project `alpha` on the `box`
container), and compared with compmd.dev's components pages, all screenshotted in the pinned Playwright container
(Chromium for the web page and compmd.dev, WebKitGTK over WebKitWebDriver for the app).

## The web page: the timeline's line (fixed)

| Before | After | compmd.dev |
|---|---|---|
| ![before](web-local-before.png) | ![after](web-local-after.png) | ![compmd.dev](compmd-dev-timeline.png) |

The timeline drew its dots but no line. CompMD's spec (§9.4) defines `--compmd-border-subtle` and
`--compmd-border-strong` as whole borders (`1px solid …`); the dashboard set `--compmd-border-strong` to a bare color,
so the timeline's `border-left: var(--compmd-border-strong)` was invalid and drew nothing (computed: `0px none`,
against compmd.dev's `1px solid`). `app.css` now sets both as whole borders, and keeps `--compmd-border-subtle-color`
as the color the sandbox's tabs and steps read. `tests/checks/compmd-theme.test.ts` holds the form.

After the fix the web page renders the timeline, tabs, steps, foldable, badge, rating, sticky note, card and mermaid
as compmd.dev does, in the dashboard's colors. The chart draws only its title, as compmd.dev's own chart demo does in
headless Chromium: not a difference of atm's.

## The app, local and remote: registry packs don't render (open)

| Local project | Remote project |
|---|---|
| ![app local](app-local.png) | ![app remote](app-remote.png) |

In the app, every pack fetched from the registry (timeline, chart, badge, rating, sticky note) shows its fallback
text, in a local project and a remote one alike; the bundled packs (card, mermaid) and the sandbox's own (tabs, steps,
foldable) render. The console says "CompMD: a document's packs could not be fetched". The cause is in
`@compmd/registry` 1.0.0: with `fetch: "host"` (the default) it refuses a registry URL whose origin is not the page's
own, and the app's registry is CompMD's Tauri plugin at `compmd://localhost/registry/`, another origin than the
app's page. The web page's registry is under its own origin, so it is not affected. The remote project is not the
cause: the same document in a local project fails the same way in the app.

The fix needs a decision (CompMD's check, or the app fetching from npm directly under a wider Content-Security-Policy).

## Also seen

- A document's data file (`data: - from: ./sales.csv`) isn't given to it: a document gets its own file only
  (`docs/compmd-viewer-design.md` §5), so a chart reading one throws instead of showing its fallback.
