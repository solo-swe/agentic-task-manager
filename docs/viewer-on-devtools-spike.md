# Spike: the document viewer on @compmd/devtools' page (ATM-800)

**The goal** (inbox IN-17, CR-199): the document viewer renders through `@compmd/devtools`, the same part as CompMD's
editor and preview, instead of atm's own setup, and loses nothing: the gutter's line numbers, the contents, find,
links into the viewer and to tasks, themes, document styles and fonts, the review page's rendered side, both hosts.
A fix to the page, made once in CompMD, then reaches the playground, the editor preview and atm alike. The Inspector
is welcome, behind a right-click item rather than a tab (Hakan, CR-199).

## How the spike was run

`@compmd/devtools` 0.14.0 was added to the dashboard and exported from atm's CompMD bundle (`compmd/entry.ts`, built by
`vite.compmd.config.ts` into the asset folder), then mounted in atm's real page by a Playwright test. That's the
dashboard as the e2e suite serves it, under atm serve's Content-Security-Policy, which fails the test on any
violation. The document: two headings, an outside link, a relative link, a Mermaid diagram and a TypeScript block,
processed with atm's request (`documentRequest`: atm's packs and policy, origins on). It was mounted as the editor
(`mountDevtools(el, { sandbox, document })`) in the sandbox's frame mode and in host mode. The spike's changes were
not kept; this document is its result.

## What it proved

**Works as is**

| | Result |
|---|---|
| Building it into atm | Vite builds devtools and its two workers into the asset folder beside `compmd.js`, with no change to the build |
| atm serve's policy | No violation. Its workers start from the asset folder (`script-src` allows it, with no `worker-src`), and load their WebAssembly |
| Processing in a worker | The document processed off the main thread in 22–27 ms, and the first paint 57–63 ms after mounting |
| Host mode | `page: 'host'` is taken: the page renders in atm's document, inside an **open** shadow root, so atm can read it: both headings were found there (the contents and find can work on it) |
| Highlighting | The TypeScript block highlighted |

**Fails, or is missing**

| | Result | What's required |
|---|---|---|
| **Mermaid** | Doesn't draw: W121, "`mermaid`'s module has no default export to mount", in both modes. atm's own setup draws it from the same bundle and module | A fix in CompMD: devtools hands the sandbox the pack's module in a form the frame's loader can't mount (the loader wants a default export). For CompMD's inbox |
| **The gutter** (`#L40`, line numbers) | The handle has `open`, `styles`, `state` and `destroy` only, with no view, so no `lines()`, `scrollToLine` or `lineHeights` | The handle gives the page's `View` |
| **atm's styles** (themes, document styles, fonts) | The page wears devtools' own look (`Avenir Next`), and atm's CSS doesn't cross the shadow root. `styles(urls)` takes stylesheet URLs, but atm's styles are inline in its one-file page | Rendering without a shadow root, or a way to give the page inline styles |
| **atm's rules on what renders** (`safeTree`) | The relative link is drawn as `docs/x.md`: a click would take atm's page to `/docs/x.md`, not open the viewer. The outside link has no `target`. Images and raw HTML would render by CompMD's rules alone | A hook to transform the tree before it renders. Clicks alone atm could catch on the host element, but not images or raw HTML |
| **Only the page** | The editor always shows the text pane, the diagnostics and the Page / Inspector tabs. There's no option to show only the page | A page-only mount, the Inspector reachable when the host asks (atm's right-click item) |
| **Opened by atm** | `open(document)` opens a document in a new page; the preview needs a language server's events | Fine for the viewer: `open` on each change of the file. Whether it keeps the scroll on reopening is untested |

**Not tested**

- **The app:** workers from the `atm:` scheme under WebKit (and WebView2). The page ran in Chromium under http only.
- **The review page's rendered side** (`blocksIn`, `lineHeights`, turns): it needs the view and the tree hook first.

**Cost measured:** `compmd.js` grows from 135 KB to 330 KB. The asset folder gains the workers (40 KB), a second copy
of the processor's WebAssembly for them (3.9 MB), and two more WebAssembly files (0.5 MB and 0.9 MB). That's about
5.3 MB more, all embedded in the atm binary and the app.

## What's required, in short

For the viewer to render through devtools with nothing lost, CompMD's side needs:
1. **Mermaid (pack modules) to draw** under devtools as they do in the sandbox alone (a bug, W121).
2. **A page-only mount**, with the Inspector only when the host asks.
3. **The page's `View` on the handle** (the gutter, links to a line, the diff's line heights).
4. **atm's styles reaching the page:** no shadow root in host mode, or inline styles accepted.
5. **A tree hook before rendering** (atm's link, image and raw-HTML rules).

atm's side, after that: the viewer on the new mount, the Inspector behind a right-click item, the worker in the app
(the one thing still unproven), and the size of the bundle.

## Proposed

1. **CompMD's inbox:** one item with the five requirements above and this spike's measurements, the Mermaid bug
   first. On your word.
2. **atm, once CompMD ships them:** the document viewer on devtools' page, every feature checked by the existing
   viewer, document and review specs; the Inspector on a right-click item; the app's worker checked first. Review
   async.
