# Test report: ATM-1062, images from any address show without CompMD asking first

Tested on 2026-12-15:

- **The page:** in Chromium (Playwright) against this branch's build, the e2e fixture serving the dashboard as `atm
  serve` does.
- **The app on Windows:** a release build of this branch, cross-compiled, in the Windows 11 VM (WebView2), driven
  over CDP. It ran against a project there whose task and document hold an image from `github.githubassets.com`.

## Results

| Check | Result |
|---|---|
| `compmd.config.json` has `"origins": "any"`. The processor's request (task text and documents) carries `allowedOrigins: "any"`, and the sandbox's options `origins.configured: "any"`, in the page and the app (unit and integration tests) | ✅ |
| The rest of CompMD's policy is unchanged: imports, the bundled packs strict, no data source but the task (integration test) | ✅ |
| Task text: an image from another origin shows at once, Markdown's and an `<img>`'s, with no question (e2e) | ✅ |
| A document: an image from another origin shows at once, with no question (e2e, where ATM-896's question was) | ✅ |
| The app on Windows: the task's image and the document's load from the web at once (both 32 px wide, from `github.githubassets.com`), with no question | ✅ |
| The whole functional e2e suite (753), its timed and WebKit tests (75), the unit, integration and repository checks | ✅ |

## Screenshots

Task text in the page: an image from another origin (the fixture's `http://localhost:9`), shown at once:

![Task text, dark](01-task-dark.png)
![Task text, light](02-task-light.png)

The app on Windows, a task with an image from the web:

![The app on Windows, a task](07-app-windows-task.png)

The app on Windows, a document with one:

![The app on Windows, a document](08-app-windows-document.png)

## Seen on the way, not this task's

The app's console on Windows had two errors that have nothing to do with images:
- SvelteKit's `_app/version.json` check, refused by the app's `connect-src`.
- CompMD's registry fetch, refused because `compmd.localhost/registry/` isn't on the page's origin under `fetch:
  "host"`. A document's packs from the registry may not load in the app.

Both are left for a separate look.

## Not tested here

- **The app on macOS:** this machine has no Mac (ATM-1059 is for that). The app on macOS reads the same
  `virtual:compmd` sandbox options as on Windows and in the page. The unit test checks both of the dashboard's
  paths, the page's and the app's.
