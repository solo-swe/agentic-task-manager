# ATM-1099: the main frame's guard on Linux and Windows

**What changed.** The app's navigation guard (`app/src-tauri/src/navigation.rs`) now holds only the main frame to the
app's page. Frames go where the page's `frame-src` lets them, which is CompMD's policy, with no rule of atm's on top.
This is guard 1 of [the guards analysis](../../compmd-guards-removal.md).
- **Windows:** wry's handler sees the main frame alone (WebView2's `NavigationStarting`), so it is the guard.
- **Linux:** the handler sees every frame and lets the web through. The main frame is guarded by WebKitGTK's response
  decision (`navigation/main_frame.rs`).
- **macOS:** unchanged until ATM-1100.

**Build tested:** this branch at the task's commit.
- Linux: the app in the remote-e2e Docker harness (`node tests/remote-e2e/run.mjs --cli-only --keep`), WebKitGTK as
  the harness's image has it, driven through WebKitWebDriver. Two projects: a local one, and `alpha` on box (remote,
  over corridor).
- Windows 11: the dockur VM, a cross-compiled release build with CDP on, driven over CDP.

The document is ATM-1017's `docs/tests/compmd-components.comp.md`: a chart, a data table, a Spotify embed and a
YouTube embed.

## Linux

| Check | Result |
|---|---|
| CompMD's frames (strict, permissive, `player.html`) load, local and remote, in the document viewer and the review's rendered view | Pass |
| The Spotify player draws | Pass ([01](01-linux-spotify.png), [03](03-linux-remote-review.png)) |
| The YouTube player's page loads in its frame | Pass: no refusal in the app's log (before: `a webview's navigation to https://www.youtube-nocookie.com/… was refused`, ATM-1017) |
| The YouTube video plays | **No:** YouTube shows "Error 153, Video player configuration error" ([02](02-linux-youtube-error-153.png)). See the finding below |
| The window sent to `https://example.com/` by the page's own script stays on the app's page | Pass: `location` still `tauri://localhost/projects/…`; the log says `atm-app: the window's navigation to https://example.com/ was refused` |
| The same, sent by WebDriver | Pass, the same line in the log |
| A frame the page adds for `https://example.com/` | Blank, and no refusal from atm: the page's own `frame-src` turns it away, as designed ([04](04-linux-window-stays.png)) |

## Windows

| Check | Result |
|---|---|
| MER-1's diagram, in CompMD's strict frame (`http://compmd.localhost`) | Pass ([06](06-windows-diagram.png)): the handler, now the main frame's rule alone, doesn't see frames, as Microsoft documents |
| The frames of the document: strict, permissive, `player.html`, then `open.spotify.com` and `www.youtube-nocookie.com` | All loaded (CDP's frame list) |
| Spotify draws, YouTube plays | Pass ([05](05-windows-players.png)) |
| The window sent to `https://example.com/` by the page's script, and by CDP | Pass: both aborted (`net::ERR_ABORTED`), the window stays on the document ([07](07-windows-window-stays.png)) |

## Finding: YouTube's Error 153 in the app on Linux (and very likely macOS)

YouTube's player refuses an embed whose request has no `Referer`; Error 153 is that refusal. In the app on Linux, the
frames are on a custom scheme, `compmd://localhost`, and WebKit sends no `Referer` from it to an `https:` page. On
Windows they are on `http://compmd.localhost`, so a `Referer` is sent and the video plays. Under atm serve the frames
are on the dashboard's `http://localhost` origin, and it plays too (ATM-1017).

This is not the guard: the provider's page loads. It comes from where CompMD's plugin serves the frames on WebKit.
Fixing it is CompMD's (the plugin's scheme, or the YouTube pack's way of identifying the embedder). Proposed: an issue
on CompMD, and the release notes saying YouTube plays on Windows and under atm serve, not yet in the app on Linux and
macOS.

## Not covered

- macOS: ATM-1100.
- WebKitGTK older than 2.40: none of the supported distributions ships one. The app would not start there (the
  symbol is missing), which is the floor working.
