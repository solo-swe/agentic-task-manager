# Spike: the document viewer on @compmd/devtools' page (ATM-800)

**The question** (inbox IN-17): should the document viewer render through the same part as CompMD's editor preview
(`@compmd/devtools`), keeping what atm built on top of it (the gutter's line numbers, the contents, links into the
viewer, themes and fonts, the review page's rendered side), so that the rendering of CompMD documents is one and the
same?

**The answer:** it already is. Both render through `@compmd/sandbox`'s `View`. What devtools adds on top of that view
can't be reused as a page: the package doesn't export its page on its own. Switching to its preview would cost most of
what atm built, and gain nothing in the rendering. Two pieces of it are worth taking, as their own tasks (below).

Read from the published package, `@compmd/devtools` 0.14.0 (its README, `package.json` and `dist/*.d.ts`), against
`dashboard/src/lib/documents/CompMd.svelte`, `DocumentViewer.svelte` and `lib/compmd.ts`.

## What @compmd/devtools is

One package, three ways in, each mounted in a shadow root it makes:

| Mount | What it is | What it takes |
|---|---|---|
| `mountDevtools(el, { sandbox, document })` | **The editor:** the text on the left, its page on the right, the CompMD Inspector behind a tab, a hint line and the diagnostics | Its own sandbox (`SandboxOptions`, frame mode by default), a processor request; its workers |
| `mountDevtools(el, { view, document })` | **The inspector:** the Inspector's tabs (Components, Data, Plain Markdown, the trees, Sandbox, Messages, the Console), attached to a view the host already renders | The host's `View` and the request it rendered |
| `mountPreview(el, { sandbox, events, request })` | **The preview:** a document edited elsewhere, full window, the Inspector behind a tab | A language server: an `EventSource` URL sending each change, a function fetching the request |

How its page renders (README, *How it works*): processing runs in a worker with `@compmd/processor`'s
`OpenDocumentJson`, which processes only the block an edit changed. Splices cross to the page, and
`@compmd/sandbox` renders them, one view per document. The page itself is a `View` from
`createSandbox(…).open(…)`: `render`, `splice`, `scrollToLine`, `lines`, `observe`.

## What atm does now

`CompMd.svelte` processes the text in the page (`OpenDocument`, the whole document), makes the tree safe (`safeTree`:
images not served by atm shown as their text, relative links made viewer links, task keys made links, raw HTML
checked), and renders it into a `View` of the same sandbox, **in host mode**: the document is part of atm's page, and
only a pack's component (a diagram) runs in a strict frame. The viewer builds on that view and on the page it draws:

| What atm built | What it needs |
|---|---|
| The gutter's line numbers | `view.lines()` and its `layout` event |
| The contents (h1–h3), find in the document (ATM-794) | The rendered headings and text, in atm's DOM |
| Links into the viewer, task links, a link to a line (`#L40`) | `safeTree` before rendering; the click on a link, in atm's page |
| Themes, document styles, fonts | atm's CSS reaching the rendered page (host mode); `view.scheme()` |
| The review page's rendered side | `blocksIn` on the tree, `lineHeights`, `plain` and turns (ATM-587, ATM-789) |
| Both hosts | `atm serve`'s asset folder, and the app's `atm:` and `compmd:` schemes |

## Switching to the preview: what it would take

- **No page to mount on its own.** The package exports the editor, the inspector and the preview, not the page. The
  preview is full window, fed by a language server's events. In the app there is no server to send them, and under
  `atm serve` it would need a new route that serves a file as a stream of changes.
- **No handle on its view.** The preview gives back only `destroy()`. Without the view there is no `lines()` for the
  gutter, no `scrollToLine` for a link to a line, no `lineHeights` for the diff.
- **A shadow root and frame mode.** atm's styles don't reach a shadow root, or a frame, by design. Themes and document
  styles would have to be stylesheets served from the frames' origin. The contents and find, which read the rendered
  page, would have nothing to read.
- **No `safeTree`.** Its worker processes the request and renders the result. atm has no step between processing and
  rendering to keep the rules on images, links and raw HTML (docs/security-architecture.md, the rendering
  invariants). Its frame mode would contain a document's own code, but the link and image rules are atm's, not the
  sandbox's.
- **Cost:** `dist/index.js` is 346 KB (Svelte compiled in), and its workers come beside it, each loading the
  processor's WebAssembly (3.9 MB) a second time, next to the page's own. The dashboard is one self-contained HTML
  file, so the workers would be served from the asset folder like `compmd.js`, with the page's policy allowing them
  (`worker-src`) in `atm serve`'s headers and the app's.

## What is worth taking

1. **The CompMD Inspector in the document viewer.** `mountDevtools(panel, { view, document: { request } })` attaches
   to the view atm already renders, with no page of its own. A button in the viewer's title bar would open it in a
   panel under the page: the document's diagnostics, the components it uses, its data, the frames and their messages.
   That's what a writer needs when a document doesn't draw as expected, and atm shows none of it today (R2a: CompMD's
   diagnostics are never shown with the text). The inspector would show them only when asked. Loaded only when
   opened, from the asset folder, as its own build entry beside `compmd.js`: 346 KB and its views worker. The viewer
   keeps everything it has.
2. **Processing in a worker, for large documents.** The editor processes off the main thread, and an edit only the
   block it changed. atm processes on the main thread, so a large document, or many texts at once, holds the page (the
   cause of ATM-789). It's worth measuring the largest documents the viewer opens first. If one holds the page for
   more than a frame or two, process it in a worker (`@compmd/processor` there, its WebAssembly from the asset folder),
   keeping `safeTree` on the result before it renders.

There's no request for CompMD's inbox: what atm would reuse is already public (the sandbox's `View`, the inspector).
CompMD exporting its page on its own wouldn't help, since atm's gutter, contents, find and styles need the page in
atm's DOM, which is host mode.

## Proposed tasks

- **The CompMD Inspector in the document viewer:** a title-bar button opens the inspector on the viewer's view, in a
  panel under the page, loaded on demand. Its own build entry in `vite.compmd.config.ts`; `worker-src` for the asset
  folder in `atm serve`'s policy and the app's (a security doc entry); tests in both hosts. Review async.
- **Measure, then maybe move, document processing off the main thread:** the viewer's largest documents timed from
  open to drawn; if one is over budget, a worker processes them, `safeTree` kept. Review async.
