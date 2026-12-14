# ATM-1029: CompMD's part of the page policies from its cspFor

Tested on 2026-12-14.

## The app, on Windows

A build of the app from this change (cross-compiled, WebView2), given a `TAURI_CONFIG` of its own (the debugging
port), which build.rs kept: the webview listened on it. MER-1, a task with a Mermaid diagram, opened:

![MER-1's diagram drawn in CompMD's frame](windows-diagram.png)

Read over the debugging port:
- the frame is `http://compmd.localhost/frames/<hash>/strict.html` and holds the drawn SVG;
- atm's runtime loaded under a `script-src` naming it by its exact path
  (`http://atm.localhost/assets/compmd/1.0.0/compmd.js`), not its folder (the second round), with no script refused;
- the page's `connect-src` was atm's own sources (Tauri's IPC, the `atm:` scheme in both forms) followed by CompMD's
  (its `frames/` and `registry/` on both origins), as build.rs merges them;
- an IPC call made from the frame was refused by its policy, as before.

## atm serve, in the browser

The e2e suite runs every test under the policy `csp.mjs` builds from `dist/compmd-csp.json`, the same file atm embeds
(`serve.test.mjs` checks the two agree), and fails a test on any refusal. 726 functional tests passed, the diagrams,
the registry packs and the code highlighting among them. The policy now frames only the bundle's folder and loads the
runtime by its path; no source reaches the packs' folder.

## Automated

- `the_windows_csp_is_strict`: the app's built policy is `tauri.conf.json`'s own part plus exactly CompMD's, and
  strict whatever CompMD asks.
- atm-common: the merge, for two origins, a CompMD asking for more and one asking for less, the embedded file read.
- `compmd-csp.test.ts`: the origins asked for, the merge, the file written only for dist.
- `security-headers.test.ts`: the dev page is the server's own part, Vite's needs and `cspFor`'s.
- `serve.test.mjs` and `security.spec.ts`: the served policy's shape.
