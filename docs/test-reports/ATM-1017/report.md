# ATM-1017: a chart, a data table, a Spotify and a YouTube embed in a CompMD document

[The test document](../../tests/compmd-components.comp.md) imports four packs that atm doesn't bundle, loaded from
the registry: `@comp-markdown/chart`, `@comp-markdown/data-table`, `@comp-markdown/embed-spotify` and
`@comp-markdown/embed-youtube`, all at 1.0.0. Its imports moved from `@0` to `@1`: the packs are at 1.0.0 since
ATM-1095, and their syntax is unchanged.

This checkout's build (CompMD 1.2.0) was run in the Docker harness in `tests/remote-e2e/`.
- The document was committed into a local project on the `client` container, and into `alpha` on the `box` machine.
  Each project had a review of it (CR-2, the file reviewed whole).
- **The web page:** the client's `atm service`, in Chromium in the pinned Playwright container (on the client's
  network). The web page opens only local projects: a project on another machine says it opens in the app, as
  designed.
- **The app:** the app in the client container, WebKitGTK driven over WebKitWebDriver. Tested with the local project
  and with `alpha @ box`.

Each page was checked in two places: the document viewer, and the review's Diffs tab in its rendered view.

## Results

| | Chart | Data table | Spotify | YouTube |
|---|---|---|---|---|
| Web page: document viewer | draws | draws, sortable, with search | the player opens | the player opens |
| Web page: review, rendered | draws | draws | the player opens | the player opens |
| App, local and remote: document viewer | draws | draws | **blank** | **blank** |
| App, local and remote: review, rendered | draws | draws | **blank** | **blank** |

The four packs' metadata and tarballs came through atm's registry proxy (200 each) on the web page, and directly from
npm in the app (ATM-1070). Neither page logged a CompMD warning.

The embeds open as the page draws, with no click first. That is CompMD 1.2.0's default, kept in ATM-1095 (CR-430). The
task's old check, that "the embeds ask before opening the player", no longer applies.

### The web page

| Document viewer | Review, rendered |
|---|---|
| ![web document](01-web-document.png) | ![web review](02-web-review-rendered.png) |

### The app

| Local: chart and table | Local: the embeds |
|---|---|
| ![app local chart](03-app-local-chart-table.png) | ![app local embeds](04-app-local-embeds.png) |

| Remote (`alpha @ box`): document | Remote: review, rendered | Remote: review, the embeds |
|---|---|---|
| ![app remote](05-app-remote-chart-table.png) | ![app remote review](06-app-remote-review.png) | ![app remote embeds](07-app-remote-review-embeds.png) |

## Finding 1: in the app, a provider's player never loads

CompMD draws each embed in its `player.html` frame (`compmd://localhost/frames/…`), which frames the provider's page
(`https://www.youtube-nocookie.com/embed/…`, `https://open.spotify.com/embed/…`). In the app, that inner frame stays at
`about:blank`, and the app's stderr says why:

```
atm-app: a webview's navigation to https://www.youtube-nocookie.com/embed/M7lc1UVf-VE was refused
atm-app: a webview's navigation to https://open.spotify.com/embed/playlist/37i9dQZF1DXcBWIGoYBM5M was refused
```

The app's navigation guard (`app/src-tauri/src/navigation.rs`, ATM-677, audit A6) lets a webview load only the app's
page, CompMD's frames, atm's files and `about:`. It applies to frames too, so a provider's page is refused. Letting
the players in means changing that guard, which is a security rule: it needs your decision.

## Finding 2: on the web page, the player frame is on the dashboard's own origin

Under `atm serve`, CompMD's frames are served from the dashboard's own origin: `http://localhost:8765/assets/compmd/1.2.0/compmd/frames/…`.
- The strict and permissive frames, where the packs' code runs, are sandboxed with `allow-scripts` only. That gives
  them an opaque origin.
- `player.html` is sandboxed with `allow-scripts allow-same-origin allow-popups allow-popups-to-escape-sandbox
  allow-presentation`. It therefore runs as the dashboard's origin. Chrome warns that such a frame "can escape its
  sandboxing".

What runs in it is only CompMD's own `player.js`:
- It accepts one message, from its parent: an `https:` or `http:` URL with a title and an `allow` list.
- It frames that URL. No pack code runs in it.
- Its own policy is `script-src 'self'`, which under atm serve is the dashboard's origin, and `frame-src https: http:`.

The provider's page itself is cross-origin, so it can't reach the dashboard. But a bug in `player.js`, or a script
that the dashboard's origin serves, would run with the dashboard's rights.

In the app this doesn't arise: the frames are on `compmd://localhost`, another origin than the page
(`tauri://localhost`).

`docs/security-architecture.md` said, after ATM-1095, that a provider's page never loads. That was wrong:
`player.html`'s own `frame-src https: http:` governs the frames inside it, and atm's page policy doesn't reach them.
This change corrects that paragraph.

## Proposed follow-ups (yours to confirm)

1. **The app: allow the players.** Let a frame inside CompMD's `player.html` go to an `https:` provider page, and
   only there: the top-level window and every other frame stay as they are. The decision is whether to allow it, and
   for which providers (any `https:` page, or the seven embed packs' hosts).
2. **atm serve: the player frame's origin.** Serve CompMD's frames from an origin of their own, as the app does (for
   example another port, or a `compmd.localhost` host), so that `allow-same-origin` gives the player frame its own
   origin rather than the dashboard's. Alternatively, take this to CompMD, whose `player.html` asks for
   `allow-same-origin`.

## Round 3 (2026-12-16): after the guards analysis and its implementation

Run again after ATM-1098 (the guards analysis) and its implementation: ATM-1099 (the main window stays on the app's
page, frames are left to CompMD), ATM-1101 (remote data) and ATM-1102 (task text like documents). The same harness and
document, plus the Windows VM.

| | Chart | Data table | Spotify | YouTube |
|---|---|---|---|---|
| Web page: document viewer and review | draws | draws | plays | plays |
| App on Linux, local and remote: document viewer and review | draws | draws | **plays** (was blank) | loads, then **Error 153** |
| App on Windows: document viewer | draws | draws | **plays** | **plays** |
| App on macOS | not tested: ATM-1100 (the main-window guard on macOS) is in progress; until then the players stay blank there | | | |

No warning from the app on Linux; the page's log is empty. On Windows the main window, sent to `https://example.com/`
by the page's script and over CDP, stayed on the app's page.

**Finding 1 is fixed** by ATM-1099: the app no longer refuses a provider's page in a frame.

**Error 153 on Linux** is not atm's guard: YouTube's page loads, then refuses to play because the request has no
`Referer`. On Linux the frames are on `compmd://localhost`, a custom scheme WebKit sends no `Referer` from; on Windows
they are on `http://compmd.localhost` and the video plays. It is CompMD's to fix: CompMD's inbox has it (CMD-IN-25).

**Finding 2** (under atm serve, the player frame is on the dashboard's origin) stands. ATM-1098 recommended leaving it
to CompMD.

| Web page | App on Linux: Spotify | App on Linux: YouTube | App on Windows |
|---|---|---|---|
| ![web](08-r3-web-document.png) | ![spotify](09-r3-app-local-spotify.png) | ![youtube](10-r3-app-remote-youtube-153.png) | ![windows](11-r3-windows-players.png) |

## Other

The harness's step "A machine on port 2222, given as --port" fails: `atm machine add alt --port 2222` is now accepted
(corridor's port option), and the step still expects a refusal. The step is out of date; it is unrelated to this test.
