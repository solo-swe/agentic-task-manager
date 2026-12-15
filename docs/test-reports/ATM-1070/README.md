# ATM-1070: CompMD components in the dashboard and the app

One document with an example of each component (timeline, chart, badge, rating, sticky note, tabs, steps, foldable,
card, mermaid), each the pack's own example from compmd.dev, and a section that reads `./sales.csv` (a list of its
rows, and a chart of them). It was opened in a local project and in a remote project, using the Docker harness in
`tests/remote-e2e/`: the app ran in the client container, and the remote project `alpha` was on the `box` container.
Each view was compared with compmd.dev's components pages. All screenshots were taken in the pinned Playwright
container: Chromium for the web page and compmd.dev, and WebKitGTK over WebKitWebDriver for the app.

## 1. The timeline's line (the web page and the app)

| Before | After | compmd.dev |
|---|---|---|
| ![before](web-local-before.png) | ![after](web-local-after.png) | ![compmd.dev](compmd-dev-timeline.png) |

**The bug:** the timeline drew its dots but no line.

**The cause:** CompMD's spec (§9.4) defines `--compmd-border-subtle` and `--compmd-border-strong` as whole borders
(`1px solid …`). The dashboard set `--compmd-border-strong` to a bare color. That made the timeline's
`border-left: var(--compmd-border-strong)` invalid, so it drew nothing. The computed value was `0px none`, where
compmd.dev's is `1px solid`.

**The fix:** `app.css` now sets both tokens as whole borders. It keeps `--compmd-border-subtle-color` as the color
that the sandbox's tabs and steps read. `tests/checks/compmd-theme.test.ts` checks that the tokens keep this form.

## 2. Registry packs in the app (local and remote)

| Before, local | Before, remote |
|---|---|
| ![app local before](app-local-before.png) | ![app remote before](app-remote-before.png) |

**The bug:** in the app, every pack fetched from the registry (timeline, chart, badge, rating, sticky note) showed
its fallback text. This happened in local and remote projects alike. The console said "CompMD: a document's packs
could not be fetched".

**The cause:** `@compmd/registry` 1.0.0, with `fetch: "host"`, refuses a registry URL that isn't on the page's own
origin. The app's registry proxy is CompMD's plugin, at `compmd://localhost/registry/`, which is a different origin
from the app's page. So the remote project was not the cause.

**The fix:** in the app the page now fetches packs from npm directly (`fetch: "direct"`, Hakan's decision). The
window's `connect-src` adds `https://registry.npmjs.org/`. Under atm serve nothing changes: packs still go through
atm's proxy.

| After, remote: timeline | After, remote: badge, rating, sticky note, tabs, steps |
|---|---|
| ![app remote timeline](app-remote-timeline.png) | ![app remote packs](app-remote-packs.png) |

After the fix, the app's console shows no CompMD warning, in the local project or the remote one.

## 3. A document's data files (Hakan's decision: in this sprint)

| Web page, local | App, local | App, remote |
|---|---|---|
| ![web](web-local-all.png) | ![app local](app-local-data.png) | ![app remote](app-remote-data.png) |

**The bug:** a document's `md.data` (`from: ./sales.csv`) and its imports of other documents of the project were
never given to CompMD. The document got only its own file, so a chart reading the data threw.

**The fix:** the viewer now reads the files that a document's frontmatter names (found with CompMD's `frontmatterOf`),
through the same documents route it opens the document with. It then gives them to CompMD.
- The rows and the chart render on the web page, and in the app for local and remote projects alike.
- A path that leaves the project, a URL, a `host:` source or a pack's file is never read.
- At most 20 files are read.

The chart above the data section draws only its title. Its rows are written inline as a JSON string, but `rows`
takes data, not a string, so the mistake is in the test document, not in atm. The chart reading the file draws.

## Tests

- `tests/checks/compmd-theme.test.ts`: the border tokens are whole borders.
- `tests/unit/compmd.test.ts`:
  - `registryOptions`: fetching is direct in the app, and goes through the proxy under atm serve.
  - `withDocumentFiles`: what is read, what is never read, imports and their own data, the cap, and failures.
- `compmd-processor.integration.test.ts`: the real processor renders a CSV's rows once the file is given, and reports
  F026 without it.
- `tests/e2e/documents.spec.ts`: in the document viewer, a CSV's rows render, and a path that leaves the project is
  never requested.
- `app/src-tauri/src/tests.rs`: the window's `connect-src` holds `compmd.config.json`'s registries.
