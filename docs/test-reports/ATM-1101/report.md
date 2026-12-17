# ATM-1101: a document's remote data, under atm serve and in the app

The test document is [docs/tests/compmd-remote-data.comp.md](../../tests/compmd-remote-data.comp.md). Its frontmatter
reads a CSV from `raw.githubusercontent.com` (240 rows of a share price) and its body counts the rows and draws them
with the chart pack. The screenshots were taken before its intro sentence was reworded: it said the reader is asked
about the origin, but with `origins: "any"` nothing is asked.

## What changed during the task

Opening `connect-src` was not enough. Before the fetch was added, the document rendered "The CSV has no rows" with no
request to the web at all, under atm serve, because CompMD's processor fetches nothing. The viewer now asks it which
remote sources a document reads (`sources`), fetches them and hands them back (`withRemoteData`). Hakan chose to add
this to the task.

## Linux (the Docker harness, `tests/remote-e2e/`)

| | Where | Result |
|---|---|---|
| 1 | atm serve, a local project, in Chromium | One request to the CSV's URL, with no `Referer`, answered 200; "The CSV has 240 rows"; the chart drawn. Five-second renders reuse the copy, so there was no second request. |
| 2 | the app (WebKitGTK), a local project | 240 rows, the chart drawn, no warning |
| 3 | the app, alpha on box (a remote project) | the same |

Under atm serve a project on another machine isn't shown ("Projects on other machines open in the atm app"), as
designed.

![atm serve](01-linux-web-local.png)
![The app, local](02-linux-app-local.png)
![The app, a project on box](03-linux-app-remote.png)

## Windows (the VM, WebView2)

| | Where | Result |
|---|---|---|
| 4 | the app, a local project | One request to the CSV, with no `Referer`, answered 200; 240 rows; the chart drawn |

The console also had a `500` for `http://tauri.localhost/_app/version.json` (SvelteKit's version check, which the app
doesn't serve) and Tauri's "couldn't find callback id" warnings from the test reloading the page. Neither comes from
this change.

![Windows](04-windows-app.png)

## Tests

- Unit (`tests/unit/compmd.test.ts`): `withRemoteData` (fetched and given back by URL; nothing listed; CompMD failing;
  a failed fetch left out; the 20-source cap; the five-minute reuse, and no reuse of a failure) and `fetchRemote` (no
  credentials or referrer; redirects followed; the content type; a failure, an error status, too large by header or
  body; exactly at the limit).
- Integration, against CompMD's real processor (`compmd-processor.integration.test.ts`): it lists the URL, and with
  the copy it renders the rows. A failed fetch leaves the data null. Task text lists no remote source.
- The page policies: atm-common's `page_csp` tests, the app's `the_windows_csp_is_strict`, `serve.test.mjs`'s
  security headers, and the e2e security spec.
