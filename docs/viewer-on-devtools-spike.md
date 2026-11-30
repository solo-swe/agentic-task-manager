# Spike: the document viewer on @compmd/devtools' page (ATM-800)

**The goal** (inbox IN-17, CR-199): the document viewer renders through the same part as CompMD's editor preview,
`@compmd/devtools`, instead of atm's own setup, and loses nothing: the gutter's line numbers, the contents, find,
links into the viewer and to tasks, themes, document styles and fonts, the review page's rendered side, both hosts.
That way a fix or an improvement to the page, made once in CompMD, reaches the playground, the editor preview and atm
alike.

**What it takes:** `@compmd/devtools` 0.14.0 doesn't offer its page as a part a host can build on. Its three mounts
are the editor, the inspector and the preview, each complete. What atm needs is the page alone, with the hooks below.
That's CompMD's work, so it's a request for CompMD's inbox (below). Once it ships, atm moves to it in one task, keeping
every feature, and drops its own processing and rendering code.

Read from the published package (README, `package.json`, `dist/*.d.ts`), against
`dashboard/src/lib/documents/CompMd.svelte`, `DocumentViewer.svelte` and `lib/compmd.ts`.

## The two setups today

**CompMD's page** (devtools' editor and preview): the request goes to a worker, which processes it with the
processor's `OpenDocumentJson` and sends splices. Each edit is processed only in the blocks it changed. The page
applies the splices to a `@compmd/sandbox` view, in frame mode by default, in a shadow root. The preview is fed by a
language server's events and gives back only `destroy()`.

**atm's setup** (`CompMd.svelte`, `lib/compmd.ts`): the page loads `compmd.js` from the asset folder and processes the
whole text on the main thread (`OpenDocument`). It makes the tree safe (`safeTree`) and renders it into a view of the
same sandbox, in host mode, so the page is part of atm's DOM.

So both already end in `@compmd/sandbox`'s view. What differs, and what a fix in one doesn't reach in the other, is
everything before it: processing (worker or main thread, incremental or whole), how a document is opened and kept
current, packs and registries, and the page's own handling (scrolling to a line, splices, settling).

## What atm builds on the page, and what CompMD's page would have to offer

| atm keeps | Built on, today | What CompMD's page has to offer |
|---|---|---|
| Opening a file, again when it changes (a 304 while unchanged) | `processText` + `view.render` | **Opened by the host:** `open(request)` and `update(text)`, no language server or events. The preview's `follow.ts` already turns a text into an edit |
| The gutter's line numbers | `view.lines()`, the `layout` event | **The view:** the handle gives the `View` (`lines`, `scrollToLine`, `lineHeights`, `scheme`, `settled`), or forwards them |
| Links to a line (`#L40`), the contents, find (ATM-794) | The rendered page in atm's DOM | **Host mode, in the host's DOM:** no shadow root around the page, as `page: 'host'` is today |
| Themes, document styles, fonts | atm's CSS reaching the page (host styles are atm's) | The same: host mode, no shadow root |
| Images atm serves, other images as their text; relative links opening the viewer; task keys as links; raw HTML kept to a few tags | `safeTree` between processing and rendering | **A tree hook:** `transform(tree)`, run in the page on each expanded tree, or on each splice's new blocks, before it renders. The rules stay atm's (docs/security-architecture.md) |
| A click on a link: a task, a document, a heading, an outside link | atm's `follow` on the page's element | Host mode is enough: the click reaches atm's handler |
| The review page's rendered side: only some blocks (`blocksIn`), lines made as tall as the other side's (`lineHeights`) | The tree, and the view | The tree hook (`blocksIn` is a transform), and the view |
| Many texts on one page drawn in turns (ATM-587, ATM-789) | `takeTurn`, `plain` | **Cheap to make and destroy:** one worker shared by all the page's documents. Destroying one drops its work, including a highlight under way (CompMD's IN-8) |
| Diagnostics never shown with the text (R2a) | None asked for | **No editor parts:** no text, hint line, diagnostics or Inspector unless asked. The Inspector, if asked, behind atm's own button |
| Both hosts: `atm serve`, and the app's `atm:` and `compmd:` schemes | `compmd.js` from the asset folder, the sandbox's frames on the bundle's origin | **Its worker served where the host says:** a URL option, not only `new URL("./worker.js", import.meta.url)`, since atm's page is one self-contained HTML file with CompMD in the asset folder |
| Size | `compmd.js` 135 KB and its 3.9 MB WebAssembly, loaded once | **The page alone, as its own entry** (say `@compmd/devtools/page`), without the editor's and the Inspector's Svelte (346 KB for the whole package now) |

## What atm gains

- Processing off the main thread, and only the blocks that changed when a file changes: a large document no longer
  holds the page (the cause of ATM-789, for documents).
- Every fix and feature of CompMD's page: scrolling to a line, settling, splices that keep components' state, packs
  from a registry, whatever the preview gets next.
- Less code in atm: `processText` and the view handling in `CompMd.svelte` go. `safeTree`, the gutter, the contents,
  find and the viewer's window stay atm's.

## What it costs atm

- **A worker:** `worker-src` for the asset folder in `atm serve`'s policy and the app's, and a security doc entry
  (the worker processes untrusted documents, as the page does now).
- **The app:** a module worker from the `atm:` scheme in WebKit and WebView2 is unproven. The first atm task checks it
  before anything else.
- **Two processors while task text stays on the page's:** task descriptions, notes and comments could move to the same
  page later, or stay on `compmd.js`. Their WebAssembly is the same file, cached, but compiled once per worker.

## The request for CompMD's inbox

> **The page of devtools' preview as a part a host builds on** (atm's document viewer, atm's IN-17). A mount of the
> page alone, `@compmd/devtools/page` or similar, which:
> 1. is opened and updated by the host (`open(request)`, `update(text)`), with no language server;
> 2. renders in the host's DOM in host mode, with no shadow root, so the host's styles, find and contents reach it;
> 3. gives the host its `View` (`lines`, `scrollToLine`, `lineHeights`, `scheme`, `settled`, the events);
> 4. runs a host's `transform(tree)` on what it renders, before rendering (atm's link, image and task-key rules);
> 5. shows nothing of the editor or the Inspector unless asked;
> 6. starts its worker from a URL the host gives, shares it between the page's documents, and on `destroy()` drops a
>    document's work, its highlighting too (IN-8);
> 7. ships as its own entry, without the editor's and the Inspector's code.

## Proposed

1. **The request above in CompMD's inbox**, on your word.
2. **atm, once CompMD ships it:** the document viewer on the page part, every feature kept and checked by the
   existing viewer, document and review specs, in both hosts; the worker's policy and the security doc; first, a check
   that the app runs the worker from its scheme. Review async.
3. Later, task text and the review's comments on the same part, once the viewer runs on it.
