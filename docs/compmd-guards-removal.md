# Removing the guards atm adds on top of CompMD (ATM-1098)

Hakan's decision (CR-359, c8 and c10): atm adds no guards of its own on top of what CompMD provides. ATM-1017's test
showed the YouTube and Spotify players blank in the app because of one such guard. This document goes through each
one before any is removed. For each it says what the guard does, what CompMD already does in its place, what removing
it risks, the steps to remove it, and a recommendation. **The decisions are Hakan's.** Implementation tasks follow from
them.

The list comes from a scan of the dashboard, atm serve and the app (CR-359 c9). What CompMD provides is taken from its
published packages' READMEs at 1.2.0 (`@compmd/sandbox`, `@compmd/render`) and its spec §15, *Security*.

## What CompMD provides (the baseline)

- **Trust levels.** A pack's code runs in a strict frame (sandboxed `allow-scripts`, so an opaque origin, with no
  network), or in a permissive frame (only its pack's origins). Only the host's own `trusted` components run in the
  page.
- **Messages from a frame.** Each one is checked against one table before the page acts on it. A frame's `link` goes
  through `safeUrl`: relative links, fragments, `https:`, `http:`, `mailto:` and the host's own schemes, nothing else.
- **What the host page must allow.** `cspFor` gives the policy a host page needs. `runCheck` fails a host whose
  `frame-src` lets in a frame of another origin: CompMD relies on that to stop a frame that navigates itself from
  carrying data off in its URL. `runCheck` also fails a host where a strict frame can reach the host's API, or WebKit's
  `ipc` message handler, which no policy governs.
- **Embeds** (since 0.19.0). The host's page itself makes the provider's frame (`player.html`), "with the page's own
  origin and a fixed `sandbox`", never inside the component's frame. A permissive pack's provider page shows at once for
  an origin in its pack's `network`. A strict one shows on the reader's confirmation, `https:` only. Only a short list
  of features is passed on, never `autoplay`.
- **Remote images, data and files** go through CompMD's gate. An origin that is configured shows. Any other is asked
  about once per origin ("This document wants to show images from …"), and until it is allowed, its alt text or
  fallback shows. The fetches happen in the host's page, without credentials or a `Referer`.
- **Files.** A use's file is checked against its param's `accept`, and capped (`fileCap`, 25 MB by default).

The guards below are atm's own, on top of that.

## The guards, one by one

### 1. The app's navigation guard

**What it is.** `app/src-tauri/src/navigation.rs` (`may_load`, the `atm-navigation` plugin; ATM-677, audit A6). Every
navigation of the app's webview may go only to the app's page, `compmd:`, `atm:` or `about:`. That covers the
top-level window and every frame inside it. Each refusal is printed on stderr.

**What CompMD covers.** CompMD's frames are kept from navigating elsewhere by the page's `frame-src`, which `cspFor`
gives and `runCheck` requires. A provider's page loads inside `player.html`, under that frame's own policy
(`frame-src https: http:`), and nowhere else. The guard adds nothing for CompMD's own frames, and it is what refuses the
provider's page (ATM-1017, Finding 1).

**Why simply opening it is wrong (CR-433 c1).** The guard is also the only thing keeping the window itself on the
app's page. Allowing every `https:` page would let the window load any web page, which would look like part of the
app. The goal is: CompMD's frames load what CompMD's policy says they may, and the window loads nothing else.

**What the platforms let the app tell apart.** Checked against wry 0.57.1's source (the app's version) and the vendors'
docs:
- The handler (`on_navigation`, wry's `with_navigation_handler`) gets only the URL, never the frame, on every
  platform.
- **Windows:** it is wired to WebView2's `NavigationStarting`, which Microsoft documents as the main frame's only
  (frames raise `FrameNavigationStarting`, which wry doesn't use). So on Windows frames already pass, the window is
  guarded, and the players should draw today. That is still to be checked in the Windows VM.
- **Linux, and very likely macOS:** wry checks no frame, and a frame's navigation reaches the handler. ATM-1017 saw
  this on Linux: `atm-app: a webview's navigation to https://www.youtube-nocookie.com/… was refused`. On macOS, wry
  reads no `targetFrame` either.
- A main-frame-only rule can't be written with what Tauri gives. It would need a native policy per platform
  (`with_webview`, beside wry's own handlers), or a change to wry that passes the frame.

**The proper rule: CompMD's own policy decides where a frame goes.** The bundle the app ships says, in its
manifest's policy, which origins each pack's frames may reach: the `network` of each permissive pack. With atm's
`compmd.config.json`, those are the seven embed packs' providers:
- `https://www.youtube-nocookie.com`
- `https://player.vimeo.com`
- `https://open.spotify.com`
- `https://w.soundcloud.com`
- `https://embed.bsky.app`
- `https://platform.twitter.com`
- `https://www.instagram.com`

So the rule becomes: a navigation may go to the app's page, CompMD's frames, atm's files and `about:`, as now, **or
to an origin that CompMD's policy gives a pack**. Read from the bundle when the app is built, it is not a list of
atm's own: a pack added to `compmd.config.json`, or a CompMD release that changes a pack's providers, changes it with no
change in atm. Everything else stays refused, in frames and in the window:
- any other web page;
- `file:`, `data:`, `javascript:`, `blob:`.

**What this risks.**
- **The window** could go only to one of those providers' embed pages, and only if something navigates it:
  - pack code and provider pages can't, since their frames' sandboxes have no `allow-top-navigation`;
  - atm's own page script is the page's only script;
  - a link click goes to the browser (`external-links.ts`).
  
  An embed page in the window gets no commands: Tauri gives remote origins no capability, and guard 4 refuses any
  origin but the page's.
- **A provider page's own frames.** A provider page that frames another origin of its own (a sign-in, an ad) has that
  frame refused, as now. YouTube's and Spotify's players drew under atm serve. Whether they draw fully in the app with
  this rule is what ATM-1017's repeat checks.
- **A strict embed:** a use of an embed pack that isn't trusted, whose page CompMD shows on the reader's
  confirmation, for any `https:` page. It stays refused in the app: its origin is in no pack's `network`. That is the
  rule doing its job. CompMD's confirmation exists because such a page is arbitrary.

**What it takes.**
1. `app/src-tauri/build.rs` already hands the bundle to CompMD's plugin
   (`dashboard/dist/assets/compmd/<version>/compmd`). It also reads that bundle's `manifest.json` policy, and writes
   the packs' `network` origins into the generated code, beside the asset table.
2. In `navigation.rs`, `may_load` allows a URL whose origin (scheme, host and port) is one of them, exactly, after the
   app's own origins. Nothing else changes: the window, `about:` and the schemes refused stay as they are.
3. Update the tests:
   - `a_webview_loads_…`: a provider's embed URL allowed, `https://example.com/` still refused, and a look-alike
     host refused (`https://www.youtube-nocookie.com.example.com/`);
   - a test that the origins come from the bundle's policy, not from a list in atm's code.
4. `docs/security-architecture.md`: the navigation rule (audit A6) says frames and the window go where CompMD's policy
   allows, and nowhere else.
5. Test it in the Docker harness's app: ATM-1017's document, the players draw, and the log shows no refusal. Also check
   on Windows in the VM that nothing changed there.

**Later, if it is wanted: the main frame alone.** A rule for the main frame only would also keep the window off the
providers' pages. That needs a native navigation policy on Linux and macOS through `with_webview`, or a change to wry
that passes the frame. Windows has it already. It is a change of its own, and not needed for CompMD.

**Recommendation:** the proper rule above. CompMD's frames get everything its policy grants, and the window can't load
any other page.

### 2. The app window's own policy

**What it is.** `app/src-tauri/tauri.conf.json`, `csp` and `devCsp`, atm's own part:
- `default-src 'none'`;
- `script-src 'wasm-unsafe-eval'`, with atm's runtime by path added by `build.rs`;
- `style-src 'unsafe-inline'`;
- `img-src 'self' data: blob: https: http:`;
- `connect-src`: IPC, atm's CompMD assets and `https://registry.npmjs.org/`;
- `base-uri`, `form-action` and `frame-ancestors`, each `'none'`.

`build.rs` adds what CompMD's `cspFor` asks for the app's two CompMD origins (ATM-1029).

**What CompMD covers.** `cspFor` gives only what CompMD needs from the host page (its frames, its scripts, its
fetches). It says nothing about the rest of the page: it is not a page policy, and CompMD leaves that to the host.

**What removing it risks.**
- **`connect-src` is the one part that limits CompMD.** The page fetches remote data for CompMD (the gate asks the
  reader, then the page fetches), so a document's remote data from any origin but npm's is refused, despite
  `origins: "any"` (ATM-1062). Opening `connect-src` to `https:` and `http:`, as `img-src` already is, leaves the
  decision to CompMD's gate, as for images.
- **The rest limits nothing CompMD does.** It is the page's own protection: CompMD renders untrusted task text in host
  mode, in the app's page itself. If CompMD's renderer ever let script through, `script-src` (no inline script, no
  `'self'`, no `blob:`) is what stops it from running. Removing `default-src 'none'` and `script-src` would leave no
  backstop. In the app, a script that runs on the page can call every command (guard 4 lets the page through).
- Without `frame-ancestors`, `base-uri` and `form-action`, the window could be framed, could have its base changed, or
  could post a form elsewhere. None of these is needed by CompMD.

**What it takes (for `connect-src`).**
1. In `tauri.conf.json` `csp` and `devCsp`, `connect-src` adds `https: http:`. `registry.npmjs.org` is then covered by
   `https:`, but keep it listed if it reads better.
2. Update the tests:
   - `the_windows_csp_is_strict` (`app/src-tauri/src/tests.rs`): its expected `connect-src`;
   - the I26 row: says connections go to any web origin, CompMD's gate deciding.
3. `docs/security-architecture.md` I26 and its threat line for exfiltration. A page script could send data anywhere,
   but scripts on the page are only atm's own.
4. Test it: a document with `md.data` from a remote CSV draws in the app once the reader allows the origin.

**Recommendation:** open `connect-src` (it limits CompMD). Keep the rest: it limits nothing CompMD does, and it is the
page's only defense if a bug ever lets script into the page.

### 3. The app's external links through `open_url`

**What it is.** `app/src-tauri/src/external.rs` (`external_url`) and `dashboard/src/lib/external-links.ts` (T-551,
I25). The window opens no link itself. The page hands each external link to the `open_url` command, which opens only
`https:`, `http:` (with a host) and `mailto:` in the user's browser or mail app.

**What CompMD covers.** `safeUrl` already limits a rendered link to the same schemes, plus the host's own schemes.

**What removing it risks.** As a limit on CompMD's links, nothing: it allows exactly what `safeUrl` does. As an
operating-system boundary, it is what keeps any other caller of `open_url` (the page's own code, a bug) from handing
the system a `file:`, custom-scheme or `javascript:` URL, which the system would open with another app. Removing the
command entirely isn't possible: a link in the app has no other way to reach the browser, since the webview opens none.

**What it takes.** Nothing to remove for CompMD: the rule and `safeUrl` agree. If it is to go anyway, drop the scheme
check in `external_url` and its tests (`external.rs`), and I25's line.

**Recommendation:** keep. It doesn't limit CompMD, and it guards the app's boundary with the system.

### 4. Only the app's page calls the app's commands

**What it is.** `may_invoke` and `guarded` in `navigation.rs` (ATM-677, audit A10). A command is answered only for a
call whose `Origin` is the app's page. A call from a CompMD frame (`compmd:`) or from atm's files is refused.

**What CompMD covers.** `runCheck` checks that a strict frame can't reach the host's API or WebKit's `ipc` handler. This
guard is the app's own enforcement of exactly that, on the app's side.

**What removing it risks.** Tauri counts every scheme the app registers as local, so the window's capability covers
`compmd:` too. Without this guard, a pack's code in a CompMD frame that reached the IPC could call any of the app's
commands:
- read and write project files;
- add machines;
- open URLs;
- run anything the commands do.

That is the largest risk on this list.

**What it takes.** Nothing to remove for CompMD: it never needs a frame to call a command.

**Recommendation:** keep. It enforces what CompMD's own `runCheck` asks of a host.

### 5. atm serve's own page policy

**What it is.** `OWN_POLICY` in `crates/atm-common/src/dashboard.rs` (I13), the same parts as the app's (guard 2), with
`connect-src 'self'`. `page_csp` adds the page's inline scripts' hashes, atm's runtime by path, and CompMD's `cspFor`
sources for the bundle's origin.

**What CompMD covers.** As for guard 2.

**What removing it risks.** As for guard 2:
- `connect-src 'self'` is the one part that limits CompMD: remote data is refused, despite `origins: "any"`.
- The rest is the page's own backstop if script ever got into the page. Under atm serve, a script on the page can call
  every route on the server (the review, inbox, workspace and customization routes, I11).

**What it takes (for `connect-src`).**
1. `OWN_POLICY`'s `connect-src` becomes `'self' https: http:`.
2. Update the tests: `page_csp`'s tests in `dashboard.rs`, which have the expected policy written out.
3. Update the dev page's own part: `DEV_OWN` in `dashboard/build/security-headers.ts`, and
   `dashboard/tests/checks/security-headers.test.ts`, which holds the dev policy to the server's.
4. Update the e2e policy: `dashboard/tests/e2e/csp.mjs` builds the same policy.
5. `docs/security-architecture.md` I13: connections to any web origin, CompMD's gate deciding.
6. Test it: the remote-CSV document draws under atm serve once the origin is allowed.

**Recommendation:** as for guard 2. Open `connect-src`, and keep the rest.

### 6. Task text, notes and comments get no project files and no registry packs

**What it is.** `compmdRequest` (`dashboard/src/lib/compmd.ts`) gives CompMD only the text, behind the dashboard's
frontmatter. In `CompMd.svelte`, `withDocumentFiles` and `withRegistryPacks` run only for a document (`path`). So in a
task's text:
- an `md.import` of a project document, or `md.data` from a project file, shows its fallback;
- a pack that atm doesn't bundle (a chart, a data table) shows its fallback.

**What CompMD covers.** Everything a document can do, task text could do through CompMD as well: packs run in its
frames, and remote data passes its gate.

**What removing it risks.**
- **Security:** small. Task text is written by anyone who can change `tasks.json`. With files given, it could show the
  project's files in the details panel. The person reading can already read those files in the viewer, and nothing
  leaves the page without passing CompMD's gate. With registry packs, it could run any npm pack's code, but only in
  CompMD's frames, as a document can already.
- **Cost:** a review page renders hundreds of comments, and each one would do the second pass that resolving takes
  (`frontmatterOf`, then a registry lookup). The reason given in `CompMd.svelte` is speed, not safety.

**There is a second part to it.** Task text can't have a frontmatter of its own today. The dashboard puts its own in
front of every text (`frontmatter()`, with `host:task`), so a text starting with `---` shows that as text, and
`atm docs tasks` tells agents never to write one. An import or a data source needs a frontmatter. So giving task text
packs and files also means letting it write one, merged with the dashboard's.

**What it takes.**
1. In `compmd.ts`, `compmdRequest` reads a frontmatter at the start of the text (CompMD's `frontmatterOf`). It merges
   its `md.import` and `md.data` with the dashboard's `host:task` source, keeping the dashboard's `md.version` and
   its `task` name, so a text can't replace `md.data.task`. `FRONTMATTER_LINES` then counts the merged frontmatter.
2. In `CompMd.svelte`, run `withRegistryPacks` for every text, and `withDocumentFiles` for a project's text (a task's,
   a review's), with a `readText` for task text: the project's working copy, read through the same documents route.
   Task text's paths resolve from the project's root.
3. Skip both when the text has no frontmatter of its own. That is nearly every text, and it keeps a review's hundreds
   of comments as fast as now.
4. Make the details panel and the review page pass `readText`.
5. Update the tests:
   - `compmd.test.ts`: `compmdRequest` with and without a text's own frontmatter, the merge, and that `task` can't be
     replaced;
   - a `CompMd.component.test.ts` case: task text with a registry pack draws it.
6. Update `atm docs tasks` (`docs/agent/tasks.md`, "never write a frontmatter of your own") and the `atm-create-tasks`
   skill ("Imports, data files and URLs don't render"). This changes what agents write, so run the agent sandbox before
   the release.

**Recommendation:** remove, with step 3's shortcut. It is the largest of the four changes, because of the merge.

### 7. `withDocumentFiles`'s limits

**What it is.** `dashboard/src/lib/compmd.ts` (ATM-1070):
- at most 20 files beside the document (`DOCUMENT_FILES_MAX`);
- a source starting with `@` (a pack's file) or written with `{{ }}` isn't read;
- a path that resolves outside the project isn't read (`resolvePath`).

**What CompMD covers.** A pack's own files come from CompMD's registry resolution, not from the project. An expression
is resolved by the processor, which reports a file it wasn't given. CompMD has no cap on how many files a host gives it.

**What removing it risks.**
- **The project boundary** is atm serve's anyway: the documents route serves only the project's files (I12). Removing
  `resolvePath`'s check changes nothing a reader sees: the server refuses the file and the use shows its fallback.
- **`@` and `{{ }}`** aren't project files at all: reading them would only send requests that fail.
- **The cap of 20** guards against a document that imports itself in a long chain, or names thousands of files, which
  would make the page read them all.

**What it takes.**
1. Drop `projectSource`'s `@` check only if CompMD ever wants a host to give pack files (it doesn't today).
2. Raise or remove `DOCUMENT_FILES_MAX`, and update its test in `compmd.test.ts` ("the cap").
3. The `resolvePath` check can go: the server refuses the path anyway. Keeping it saves the request. If it goes,
   `documents.spec.ts`'s "a CSV it names renders its rows; one leaving the project is never asked for" becomes "is
   refused".

**Recommendation:** these are cost limits, not security guards. Keep the cap (perhaps raised), keep `@` and `{{ }}`
skipped since they aren't project files, and drop the project-boundary check only for tidiness, as the server holds
it.

### 8. Relative images, fonts and files outside the project load nothing

**What it is.** `documentFolder` (`compmd.ts`, ATM-898): a relative destination that resolves outside the project
loads `data:,` (`NOWHERE`), and shows its alt text.

**What CompMD covers.** CompMD asks the host's `resolve` for every relative destination, and leaves the answer to the
host.

**What removing it risks.** None: atm serve's files route refuses a path outside the project (I12), and so does the
app's command. Without it, the page asks and gets a 404, and the image shows its alt text, the same as now.

**What it takes.**
1. `resolve` returns `fileUrl(path)` for every path. For one outside the project, the route's URL with the `..` kept,
   which the server refuses.
2. Update the tests: `documentFolder`'s in `compmd.test.ts`, and `documents.spec.ts`'s test of a document's images
   outside the project (`../../x.png`), which then sees the request refused rather than never made.

**Recommendation:** optional. It costs a request that is refused, and protects nothing that the server doesn't.

### 9. Rendered external links open in a new tab without access to the page

**What it is.** `externalLinks` and `follow` (`compmd.ts`, `CompMd.svelte`): a rendered link that leads out of the
dashboard gets `target="_blank"` and `rel="noopener noreferrer"`. In the app it goes to the browser (guard 3).

**What CompMD covers.** CompMD renders the link with its URL checked by `safeUrl`. Where it opens is the host's choice.

**What removing it risks.**
- Without `target="_blank"`, a click leaves the dashboard, in the same tab: the reader loses their place. That is not a
  security matter.
- Without `noopener`, the opened page gets `window.opener` and can navigate the dashboard's tab to a page of its own
  (reverse tabnabbing: a fake atm sign-in, say). Modern browsers give a `target="_blank"` link `noopener` by default,
  so the attribute is mostly a statement.
- Without `noreferrer`, the dashboard's address (`http://localhost:8765/projects/<id>/…`) goes to the site as the
  `Referer`. It names a local port and project ID.

**What it takes.** Drop the two `setAttribute` pairs, and their tests in `compmd.test.ts` and `CompMd.component.test.ts`.

**Recommendation:** keep. It doesn't limit what CompMD renders, only how the dashboard opens a link, which CompMD
leaves to the host.

### 10. Help and What's new: relative links stay text

**What it is.** `CompMd.svelte`'s `docLink` is given only for a project's text. Help and What's new come with atm, so
their relative links aren't made links to a project's document.

**What CompMD covers.** Nothing to cover: these texts are atm's own.

**What removing it risks.** None, and nothing gained: there is no project for a relative link in Help to open.

**Recommendation:** not a guard. Keep it as it is.

### Also: CompMD's frames are on the dashboard's own origin under atm serve

**What it is.** atm serve serves CompMD's bundle at `<page origin>/assets/compmd/<version>/compmd/`. `player.html` is
sandboxed `allow-scripts allow-same-origin`, so it runs as the dashboard's own origin (ATM-1017, Finding 2).

**What CompMD covers.** This is CompMD's design: the provider's frame is made "with the page's own origin". What runs in
it is CompMD's own `player.js` (one message, from its parent, a URL framed), never a pack's code. The strict and
permissive frames are opaque whatever origin serves them.

**What removing it risks.** It isn't atm's guard. Changing it, by serving the bundle from another origin, would be atm
departing from CompMD's host model.

**Recommendation:** leave it. If it is a concern, it is CompMD's to change: raise it upstream.

## Summary

| # | Guard | Limits CompMD? | Risk if removed | Recommendation |
|---|---|---|---|---|
| 1 | App navigation guard | Yes: the players | Opened wide, the window could load any page | Allow the origins CompMD's policy gives packs, nothing else |
| 2 | App window policy | `connect-src`: remote data | `connect-src`: low. The rest: no backstop for script in the page | Open `connect-src`; keep the rest |
| 3 | `open_url` schemes | No (same as `safeUrl`) | Other schemes handed to the system | Keep |
| 4 | Only the page calls commands | No | A pack's code calling the app's commands (high) | Keep |
| 5 | atm serve page policy | `connect-src`: remote data | As 2, with the server's routes | Open `connect-src`; keep the rest |
| 6 | Task text: no files, no packs | Yes | Small; speed | Remove, skipping texts that import nothing |
| 7 | Document files' limits | The cap only | None (the server holds the boundary) | Keep the cap; tidy the rest |
| 8 | Paths outside the project | No | None (the server refuses) | Optional |
| 9 | External links: new tab, no opener | No | Reverse tabnabbing, Referer | Keep |
| 10 | Help's relative links | No | None | Not a guard |

So the guards that limit what CompMD does are 1, `connect-src` in 2 and 5, and 6. Replacing 1 with CompMD's own
policy, and opening or removing the others, gives CompMD everything it asks for. The others either repeat a CompMD rule on atm's side of a boundary CompMD doesn't own (3, 4),
or concern atm's own page rather than what CompMD renders (2 and 5's other parts, 9).

## Implementation, if all four go

The order matters only for the release notes. Each line is a task of its own, each `async` reviewed, with a test report
for the app's.

1. **The players in the app (guard 1):** `build.rs` reads the packs' `network` origins from the bundle's policy,
   `may_load` allows them, plus its tests and the security doc. Test it in the Docker harness's app (ATM-1017's
   document, the players draw), and in the Windows VM.
2. **Remote data (`connect-src`, guards 2 and 5):** `tauri.conf.json`, `OWN_POLICY`, `DEV_OWN`, `csp.mjs`, their
   tests, I13 and I26. Test it: a document with a remote CSV, under atm serve and in the app.
3. **Task text like documents (guard 6):** a text's own frontmatter merged with the dashboard's, its packs and files
   given; `CompMd.svelte`, `compmd.ts`, their tests, `atm docs tasks`, the `atm-create-tasks` skill. Also run the agent
   sandbox before release, since a skill and an agent doc change.
4. **ATM-1017 again:** the whole test, web page and app, local and remote, once 1 to 3 are in.

If Hakan decides to remove 3, 4, 9, or the rest of 2 and 5 as well, each is its own task, with the steps above.
