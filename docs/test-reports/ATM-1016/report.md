# Test report: ATM-1016, Mermaid diagrams on Windows (option A)

Tested on 2026-12-13 in the Windows 11 VM (WebView2 158):
- **The installed app:** this branch's release build, cross-compiled and installed with its NSIS installer.
- **The CDP test build:** the same code, built with `--remote-debugging-port` added to WebView2's arguments at
  build time (nothing committed), so Playwright could attach and read each frame.

The project has MER-1, a task whose description has a Mermaid flowchart.

## Results

| Check | Before (`freezePrototype: true`) | After (the app's guarded freeze) |
|---|---|---|
| MER-1's diagram | not drawn: "A mermaid here couldn't be drawn" | ✅ drawn |
| `Object.isFrozen(Object.prototype)` in the app's page | true | ✅ true |
| `Object.isFrozen(Object.prototype)` in CompMD's strict frame | true | ✅ false |
| An `invoke('agents_status')` from the page | answered | ✅ answered |
| An `invoke('agents_status')` from the frame | no answer | ✅ no answer: `fetch` refused by the frame's CSP, then no answer to the `postMessage` fallback |

What the CDP probe printed for each frame after the fix:

```
http://tauri.localhost/projects/ed6cc2f2/tasks/MER-1  {"top":true,"frozen":true,"svg":15,"invoke":"answered: …"}
http://compmd.localhost/frames/52fb721bbff3015a/strict.html  {"top":false,"frozen":false,"svg":1,"invoke":"no answer in 5 s"}
```

The console also showed a `TypeError … reading 'plugins'`. It comes from Tauri's own `path` plugin script, which
wry runs inside frames on Windows like Tauri's other main-frame scripts (§1.3 of the analysis). It isn't from this
change, and §1.3's follow-up covers it.

Also covered by tests:
- The e2e test "the app's freeze, run in every frame as WebView2 runs it…" injects `freeze.js` into every frame,
  as WebView2 does. It checks that the page is frozen, the frame isn't, and the diagram draws. With the guard
  removed, the diagram doesn't draw and the test fails.
- `freeze.rs`'s unit test checks the script itself.
- `the_windows_csp_is_strict` checks that `freezePrototype` is off and the app's script is the guarded freeze.

## Screenshots

Before, in the installed app:

![Before](01-diagram-not-drawn.png)

After, in the installed app:

![After](02-after-drawn.png)

After, the page as the CDP test build showed it:

![CDP](03-cdp-page.png)
