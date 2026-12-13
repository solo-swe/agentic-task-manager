# Mermaid on Windows and `freezePrototype` (ATM-1016)

The analysis ATM-1016 asks for before any code: why the app draws no Mermaid diagram on Windows, the ways to keep
the app's page frozen without freezing CompMD's frames, and a recommendation. Status: **A approved** (Hakan, CR-368,
2026-12-13) and built: `app/src-tauri/src/freeze.rs` and `freeze.js`, I26 updated; checked on Windows in §6.

## 1. The cause

### 1.1 Where the freeze runs

`freezePrototype: true` (`app/src-tauri/tauri.conf.json`, I26) makes Tauri add `Object.freeze(Object.prototype)`
(`tauri-2.12.7/scripts/freeze_prototype.js`) to its initialization script (`src/manager/webview.rs`,
`initialization_script`). Tauri registers that script, and its IPC script and the others, **for the main frame
only** (`main_frame_script`, `for_main_frame_only: true`).

wry, which runs the scripts, keeps that flag on macOS (WKWebView's `forMainFrameOnly`) and Linux (WebKitGTK), but
not on Windows. Its documentation says so (`wry-0.57.1/src/lib.rs`, `with_initialization_script_for_main_only`):

> **Windows:** scripts are always added to subframes regardless of the `for_main_frame_only` option.

WebView2's `AddScriptToExecuteOnDocumentCreated` has no main-frame-only option, and wry adds every script with it.
The newest wry in the registry, 0.58.2, says the same. So on Windows the freeze runs in every frame: CompMD's strict
frame, where a Mermaid diagram is drawn, too.

### 1.2 What breaks: the override mistake, in Day.js

Reproduced in Chromium, WebView2's engine, by the e2e fixture with the freeze injected as Tauri does it, the
diagram of `detail.spec.ts`'s Mermaid tests drawn three ways (a probe, not kept):

| Freeze in | Diagram | `Object.prototype` frozen in the page / the frame |
|---|---|---|
| every frame (what WebView2 does) | **not drawn**: the frame shows the diagram's code | yes / yes |
| the main page only (what WKWebView does) | drawn | yes / no |
| nowhere | drawn | no / no |

The error, in the frame, as CompMD reports it:

```
TypeError: Cannot assign to read only property 'valueOf' of object '#<_>'
    at …/packs/@comp-markdown/mermaid@0.4.1/dist/mermaid.js:1:4508
CompMD: mermaid shows nothing (failed): Cannot assign to read only property 'valueOf' of object '#<_>'.
```

At that place the Mermaid pack bundles **Day.js** (Mermaid's date library, for Gantt charts), loaded with the rest
of Mermaid whatever the diagram. Day.js defines its class's methods by assignment: `v = _.prototype; …
v.valueOf = function () { … }`. Nothing writes to a built-in prototype: it is the **override mistake**. Once
`Object.prototype` is frozen, its `valueOf` (and `toString`, `hasOwnProperty`, …) is read-only, and in strict code an
assignment to a property of that name on *any* object that inherits it throws, even when the object would get an own
property. Any library that assigns `toString` or `valueOf` on its prototypes breaks the same way: Day.js is the
first one Mermaid reaches.

This matches what Hakan saw on a Windows machine (diagrams draw once the freeze is kept out of the frames), and §5
confirms it in the app on Windows 11: the same error, at the same place, in the frame's console.

### 1.3 A finding beyond Mermaid

The same wry behavior puts **all** of Tauri's main-frame scripts into CompMD's frames on Windows, not only the
freeze: the IPC script, with the window's invoke key in its closure, and `window.__TAURI_INTERNALS__`. That is the
case today, and it isn't changed by any option below. What stands between a frame and the app's commands:

- the strict frame's own policy, `default-src 'none'` with no `connect-src`, so the IPC script's `fetch` to
  `ipc://localhost` (or `http://ipc.localhost`) is refused;
- the fallback, `window.ipc.postMessage` → `window.chrome.webview.postMessage`: wry listens only on the webview's
  `WebMessageReceived`, not on `CoreWebView2Frame`'s, and on Windows 11 a frame's `invoke` through it gets no answer
  and no callback reaches the main page either, for a real command or an unknown one (§5): the message doesn't reach
  the app;
- and if it did, Tauri's check of the request's origin against the capability: `compmd:` is refused in both forms
  (`the_main_windows_capability_lets_it_call_the_commands`, I25), and the frame's origin is opaque.

So a frame doesn't reach a command, but it holds the key, and only these layers keep it from using it. It is worth
its own task, whatever is decided here: the check of §5 kept as a test of the Windows smoke test (ATM-519), and the
question to Tauri upstream.

## 2. The ways to freeze the main page only

### A. Tauri's setting off; the app freezes the main frame itself (recommended)

`freezePrototype: false`, and the app adds an initialization script of its own, run in every frame (as wry runs
them on Windows anyway), that freezes only the top frame:

```js
if (window.top === window) Object.freeze(Object.prototype)
```

- **Where it's added:** the app's windows come from two places, Tauri's configuration (`main`) and `build_window`
  (`window-*`). A plugin's `js_init_script` reaches both, every webview the app makes, without creating the main
  window in code: a small plugin of the app's (`app/src-tauri/src/freeze.rs`) registered before the others.
- **Security against I26:** the app's page is frozen as now, before its first script, on every platform: the
  initialization scripts run at document creation, before the page's own. The guard is the browser's: a frame's
  `window.top` is its parent's window, never itself; a frame can't make `top === window` true (the sandboxed frame
  can't navigate the top, `allow-top-navigation` isn't granted). On macOS and Linux nothing changes but who adds the
  script. What CompMD's frames lose: nothing they have on macOS today; they are unfrozen, as in `atm serve`'s page in
  a browser. What a frame can reach is unchanged (§1.3): its sandbox (opaque origin, no network, no frames), and the
  sha384-pinned packs it runs.
- **Ordering:** Tauri's own scripts run before the plugin's (they are prepended), so Tauri's IPC setup runs
  unfrozen, as it does now (Tauri's freeze is at the end of its initialization script). The page runs frozen.
- **Cost:** a dozen lines of Rust, one of JavaScript; I26 and its check change (`the_windows_csp_is_strict` reads
  `freezePrototype: false` and the plugin's script). A Tauri update that fixes the Windows behavior changes nothing
  here.

### B. A WebView2 option for main-frame-only scripts

None: `AddScriptToExecuteOnDocumentCreated` runs in every frame. Running a script per frame through
`CoreWebView2Frame` (the `FrameCreated` event) is the other way around (adding to frames, not leaving them out).
`ExecuteScript` on navigation starting runs too late (after the page's scripts may have started). Nothing to build
on.

### C. Tauri's newest release

Tauri 2.12.7 is the lock's; the main-frame-only flag is Tauri's already, it is wry that can't honor it on Windows,
and wry 0.58.2 still can't. Waiting for upstream fixes nothing now.

### D. Turn `freezePrototype` off entirely

Diagrams draw everywhere, and the app's page is no longer frozen: a prototype pollution in the page (through a
dependency, or a parsing bug fed task text) would no longer fail. That weakens I26 on every platform to fix one,
and is Hakan's decision; A keeps everything D gives without the loss.

### E. A fix in CompMD (Mermaid drawing without the write)

The pack would have to patch Day.js (assign with `Object.defineProperty`, or drop Day.js), and then every later
library Mermaid bundles that assigns `toString` or `valueOf` (common in transpiled classes), in each Mermaid update.
And it would keep the frames frozen only on Windows: a difference between platforms with no security reason behind
it (the frames are sandboxed for that, not frozen). Not ours to maintain; at most a note to CompMD that its packs
can't run under a frozen `Object.prototype`.

## 3. Recommendation

**A.** It keeps I26's freeze of the app's page on every platform, gives the frames on Windows what they have on
macOS, costs one small plugin, and doesn't depend on wry or WebView2 changing. Separately, a task for §1.3.

## 4. What implementing A changes

- `app/src-tauri/tauri.conf.json`: `freezePrototype: false`, with the reason beside I26.
- `app/src-tauri/src/freeze.rs`: the plugin, with the script as a constant; registered in `lib.rs` first.
- I26 (`docs/security-architecture.md`): "the window's page frozen (`Object.prototype`) by the app's own
  initialization script, the top frame only (wry runs every script in every frame on Windows); CompMD's frames
  unfrozen, sandboxed"; its check, `the_windows_csp_is_strict`, asserting `freezePrototype` false, and a new unit test
  that the plugin's script is the guarded freeze.
- Tests: the guarded script's behavior in the e2e fixture (the page frozen, the frame not, the diagram drawn: the
  probe of §1.2, kept as a test, the script read from the same file the plugin embeds); in the app, an integration
  test that a window's page reports `Object.isFrozen(Object.prototype)`, where the app's tests run a webview; and in
  ATM-519's Windows smoke test, a document with a Mermaid diagram drawn.

## 5. Checked on Windows

In a Windows 11 VM (WebView2 158), the app at this commit, cross-compiled (`cargo xwin`, release), with a project
whose task has a Mermaid flowchart. A test build whose window adds `--remote-debugging-port` to WebView2's arguments
(Tauri's `TAURI_CONFIG` at build time, nothing committed) let Playwright attach over CDP and read each frame.

| | The app's page | CompMD's strict frame |
|---|---|---|
| `Object.isFrozen(Object.prototype)` | true | **true** (wry's injection, §1.1) |
| `__TAURI_INTERNALS__`, `window.ipc`, `chrome.webview.postMessage` | present | **present** (§1.3) |
| an `invoke('agents_status')` | answered | `fetch` refused by the frame's CSP, then no answer to the `postMessage` fallback, and no callback in the main page |
| the diagram | — | not drawn: CompMD shows the code, "A mermaid here couldn't be drawn" |

The frame's console, as in §1.2:

```
TypeError: Cannot assign to read only property 'valueOf' of object '#<_>'
    at http://compmd.localhost/packs/@comp-markdown/mermaid@0.4.1/dist/mermaid.js:1:4508
```

To check after A, the same way: the page frozen, the frame not, the diagram drawn, and the frame's `invoke` still
unanswered.

## 6. Checked on Windows after A

The same VM, with this branch's release build installed and a CDP test build made the same way
(`docs/test-reports/ATM-1016/`):

| | The app's page | CompMD's strict frame |
|---|---|---|
| `Object.isFrozen(Object.prototype)` | true | **false** |
| an `invoke('agents_status')` | answered | no answer, as before |
| the diagram | — | **drawn** |
