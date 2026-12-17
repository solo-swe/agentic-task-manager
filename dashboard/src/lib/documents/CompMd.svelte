<script lang="ts">
  import { onDestroy } from 'svelte';
  import {
    blocksIn,
    dashboardAddress,
    documentFolder,
    externalLinks,
    hrefOf,
    linkAt,
    loadCompmd,
    ownFrontmatter,
    processText,
    safeDecode,
    textRequest,
    withDocumentFiles,
    withRemoteData,
    withRegistryPacks,
    slug,
    taskData,
    taskOfHref,
    type CompmdModule,
    type DestinationKind,
    type TaskLinks,
    type ViewFolder,
    type DrawnLine,
  } from '../compmd';
  import { followScheme, sandboxOf } from '../compmd-runtime';
  import { inApp } from '../api/http';
  import { appFile } from '../api/images';
  import { docOf, referenceTo, viewerLink, type DocumentRef } from '../documents';
  import { navigate } from '../navigation';
  import { takeTurn } from '../render-turns';
  import { scrollBehavior } from '../scroll';

  /** The data a task text is rendered with, as CompMD's processing takes it (the viewer knows no task model) */
  type TextData = Parameters<typeof processText>[2];

  // Markdown rendered with CompMD (docs/compmd-rendering-design.md): a task text (description, note, question), which
  // is untrusted, or a text that comes with the plugin (Help, What's new; no `task`). Processed with the dashboard's
  // frontmatter and the task's own data, rendered in the dashboard's page by CompMD's sandbox in host mode. Until
  // CompMD has loaded the place is empty; if it can't load or the text can't be processed, the text shows as written
  // (R2). CompMD's diagnostics are never shown here (R2a). With `path`, `text` is a file of the project in the document
  // viewer: a document of its own, under that path, with its own frontmatter (docs/compmd-viewer-design.md §5).
  // `imageUrl`, in the document viewer, a review's rendered side and a task's text: a project file's address, from its
  // path, which the text's relative images (resolved from the document's folder, task text's from the project's root)
  // load from (null: shown as its alt text; ATM-898).
  // `onlines`, in the document viewer: each time the page's layout moved, where each line of the text was drawn
  // (CompMD's origins and its view's lines(), CompMD 0.5.0; T-406), for the viewer's line numbers, with the element the
  // lines' boxes are measured from. `onopen`: what a link to a document of the project does (the page showing the
  // text says: the task manager opens its document viewer); without it, such a link does nothing (ATM-571).
  let {
    text,
    task,
    path,
    imageUrl,
    readText,
    inline = false,
    plain,
    only,
    tasks,
    onlines,
    lineHeights = null,
    onopen,
  }: {
    text: string;
    task?: TextData;
    path?: string;
    imageUrl?: (path: string) => string | null;
    /** A file of the project as text, by its path from the root, or null when it can't be read: in the document
     * viewer its source, at its revision; for a task's text the project's working copy (ATM-1102). The files a text's
     * frontmatter names are read with it and given to CompMD (its data, the documents it imports; ATM-1070), task
     * text's resolved from the project's root; without it, a text has its own only */
    readText?: (path: string) => Promise<string | null>;
    inline?: boolean;
    /** Code shown as written until CompMD has drawn the text, which then waits its turn among the page's other such
     * renders, the one nearest the view first (ATM-587: a review's runs of code, `render-turns.ts`) */
    plain?: string;
    /** A document's top-level blocks reaching into these source lines only, the whole text processed (ATM-591: a
     * rendered diff's part, its references and data the document's) */
    only?: readonly [number, number];
    /** Task keys written in the text (ATM-593: a review's description and comments): those `known` link to their
     * task, which `open` opens (`newTab`: ⌘, Ctrl or a middle click); without it, keys stay text */
    tasks?: TaskLinks;
    onlines?: (lines: DrawnLine[], from: HTMLElement) => void;
    /** Code lines, by their line in the text, made at least that tall (CompMD 0.8.0's `lineHeights`): a wrapped line's
     * counterpart on a diff's other side as tall as it (ATM-616) */
    lineHeights?: ReadonlyMap<number, number> | null;
    onopen?: (ref: DocumentRef) => void;
  } = $props();

  /** The turn this render waits for, canceled when the text changes or it is gone */
  let cancelTurn: (() => void) | null = null;
  /** The turn's render, done once CompMD has drawn */
  let turnDone: (() => void) | null = null;
  /** How long a turn waits for CompMD to say it has drawn before the next one goes anyway */
  const TURN_LIMIT_MS = 3000;

  /** A project's text (a task's, a document's, or one given `onopen`: a code review's summary and comments, ATM-586): a
   * relative link in it opens the document viewer (V1a–V1c), resolved from the project's root, or from the document's
   * folder in a document. Help and What's new come with the plugin, not the project: their relative links stay text. */
  const docLink = $derived(
    task || path || onopen
      ? (url: string) => {
          const ref = referenceTo(url, path);
          return ref ? viewerLink(ref) : null;
        }
      : undefined,
  );

  type View = ReturnType<ReturnType<CompmdModule['createSandbox']>['open']>;

  /** The view's folder (ATM-898): its document's relative images, fonts and files load from `imageUrl`'s addresses,
   * resolved from the document's folder; the props read each time CompMD asks, so a view kept for another document
   * resolves from that one's. In the app, which has no server, the page reads each through the app's commands */
  function folderOptions(): Partial<ViewFolder> {
    if (!imageUrl) return {};
    const fileUrl = (file: string) => imageUrl?.(file) ?? null;
    return {
      resolve: (destination: string, kind: DestinationKind) => documentFolder(fileUrl, path).resolve(destination, kind),
      ...(inApp ? { files: appFile } : {}),
    };
  }

  /** CompMD's own element: the sandbox's page owns it, Svelte never renders into it */
  let host: HTMLElement | undefined = $state();
  let failed = $state(false);
  /** Why CompMD couldn't load, shown over the text as written (T-503: it was only in the console) */
  let loadError = $state('');
  /** Components that drew nothing, not even their fallback (a frame that never answered, a missing module): one note
   * each, by component, so the reader knows something is missing (the sandbox's `error`, T-503) */
  let undrawn = $state<string[]>([]);
  /** Whether CompMD has drawn this text yet: `data-compmd` says so, for what measures the panel once it has */
  let drawn = $state(false);
  /** Drawn, but for an earlier text: hidden, the new text as written shown in its place until its turn (ATM-625) */
  let stale = $state(false);
  let view: View | null = null;
  /** The view is open: the lines' heights can be given to it */
  let opened = $state(false);
  /** Heights were given to the view: none asked for any more clears them */
  let heightsGiven = false;
  // The heights asked for, given to the view as they change; it keeps them through its later renders. A text no one
  // sizes lines of (most: a task's, a document) never calls it
  $effect(() => {
    const heights = lineHeights;
    if (!opened || !view || (!heights?.size && !heightsGiven)) return;
    view.lineHeights(heights ?? new Map());
    heightsGiven = !!heights?.size;
  });
  /** Stops this view following the dashboard's theme (the document's one observer, compmd-runtime) */
  let unfollow: (() => void) | null = null;
  /** Destroyed (ATM-620): nothing is drawn any more. A draw after it made a view nothing would destroy, whose listeners
   * held the text's element and the card around it */
  let destroyed = false;
  /** What was last rendered: the text and the task's data, so an unchanged text is never processed again (R8) */
  let rendered = '';
  /** The last measurement of the lines asked for: an older one that ends after it is dropped */
  let measuring = 0;

  /** Where each line is, read to the end (a document has a size limit, so all of it), then given to `onlines` */
  async function measureLines(shown: View, target: HTMLElement) {
    if (!onlines) return;
    const asked = ++measuring;
    const lines: DrawnLine[] = [];
    for await (const line of shown.lines()) {
      if (asked !== measuring) return;
      lines.push(line);
    }
    if (asked === measuring && shown === view) onlines(lines, target);
  }

  /** What is drawn, as one text: an unchanged one is never processed again (R8) */
  const key = $derived(
    text +
      '\u0000' +
      JSON.stringify(task ? taskData(task) : null) +
      '\u0000' +
      (path ?? '') +
      '\u0000' +
      (only?.join('-') ?? '') +
      // Its lines read or not: a text processed without origins has no lines to give (a run wrapped, ATM-616)
      (onlines ? '\u0000lines' : ''),
  );
  // A drawn text that changed waits for its turn as the new text, as written (ATM-625): the old drawing, kept until
  // then, had the old lines, so a run cut in two by a comment stood as tall as before it was cut, and the comment box
  // under its first half was far below, where focusing it scrolled the pane. Before the page is updated, so nothing
  // measures or focuses against the old drawing
  $effect.pre(() => {
    if (plain !== undefined && view && key !== rendered) {
      stale = true;
      drawn = false;
    }
  });

  $effect(() => {
    const target = host;
    if (!target || key === rendered) return;
    rendered = key;
    cancelTurn?.();
    cancelTurn = null;
    const paced = plain !== undefined;
    loadCompmd()
      .then(async (compmd) => {
        if (key !== rendered) return; // a newer text came in while CompMD loaded
        // A project's document's packs that atm doesn't bundle, from the registries (ATM-897): fetched before its turn.
        // Its own files too: its data and the documents it imports, from the project (ATM-1070), and its remote data,
        // from the web (ATM-1101). Task text, notes and comments the same, once they have a frontmatter of their own
        // to name them (ATM-1102); those without one, nearly all, skip the second pass resolving takes (a review
        // renders hundreds of them)
        const asked = textRequest(compmd, text, task, path, !!onlines);
        const request =
          path !== undefined || ownFrontmatter(text)
            ? await withRemoteData(
                compmd,
                await withRegistryPacks(compmd, readText ? await withDocumentFiles(compmd, asked, readText) : asked),
              )
            : asked;
        if (key !== rendered) return;
        if (!paced) return draw(compmd, target, request);
        cancelTurn = takeTurn(
          () => target,
          () =>
            new Promise<void>((done) => {
              if (key !== rendered) return done();
              turnDone = done;
              setTimeout(done, TURN_LIMIT_MS);
              try {
                draw(compmd, target, request);
              } catch (e) {
                fail(e);
                done();
              }
            }),
        );
      })
      .catch(fail);

    function fail(e: unknown) {
      console.error('CompMD could not render a text:', e);
      loadError = e instanceof Error ? e.message : String(e);
      failed = true;
    }

    function draw(compmd: CompmdModule, target: HTMLElement, request: ReturnType<typeof textRequest>) {
      if (destroyed) {
        turnDone?.();
        turnDone = null;
        return;
      }
      // Read for its lines (onlines): each node keeps where it came from, so the view can place every line
      const processed = processText(compmd, text, task, path, { docLink, taskKnown: tasks?.known }, !!onlines, request);
      const tree = only ? blocksIn(processed.tree, only) : processed.tree;
      const components = processed.components;
      if (!view) {
        // Host mode: the text renders here, in the page; a pack's component (a Mermaid diagram) in a strict frame
        // of its own. Where the frames and the packs' modules are, with their hashes: sandboxOptions (§3c; in the
        // app, under the origin CompMD's plugin gives the page, ADR-006). The document's one sandbox (ATM-646)
        view = sandboxOf(compmd).open(target, { components, ...folderOptions() });
        opened = true;
        view.on('rendered', () => {
          externalLinks(target);
          drawn = true;
          stale = false;
          turnDone?.();
          turnDone = null;
        });
        // A component that shows its fallback says why. One that threw shows its code in its frame; one whose frame
        // never answered, or whose module is missing, shows nothing at all, so the text says so (T-503)
        view.on('error', ({ component, reason, message }) => {
          const nothing = reason === 'failed' || reason === 'missing';
          const log = nothing ? console.error : console.warn;
          log(
            `CompMD: ${component} shows ${nothing ? 'nothing' : 'its fallback'} (${reason}): ${message}` +
              (reason === 'failed'
                ? '. A frame that never answers is almost always refused by a policy: are the frames’ origin ' +
                  'and folder allowed in the page’s script-src, frame-src and connect-src, and the frames served ' +
                  'with no policy but their own?'
                : ''),
          );
          if (nothing && !undrawn.includes(component)) undrawn = [...undrawn, component];
        });
        const shown = view;
        // After a render is painted, when the page or a block in it changes size, when fonts load
        view.on('layout', () => void measureLines(shown, target));
        // The dashboard switches theme and mode by attributes on <html> (its color-scheme follows): the frames,
        // and a diagram's light or dark theme, follow when told; one observer for every view (ATM-646)
        unfollow = followScheme(shown);
      }
      view.render(tree);
      failed = false;
    }
  });

  onDestroy(() => {
    destroyed = true;
    cancelTurn?.();
    turnDone?.();
    unfollow?.();
    view?.destroy();
  });

  /** Links CompMD rendered open as the dashboard's always have (§3): `#` ones scroll to the heading in this text (or,
   * a viewer link, open the document); a link to the dashboard itself here; any other in a new tab without access to
   * this page */
  function follow(e: MouseEvent) {
    // An image map's area and a diagram's SVG link too (ATM-676)
    const a = linkAt(e.target);
    if (!a || !host?.contains(a)) return;
    const href = hrefOf(a);
    if (href.startsWith('#')) {
      e.preventDefault();
      // A task named in the text (ATM-593): the page showing it says where it opens; ⌘-click, Ctrl-click or a middle
      // click asks for a tab of its own
      const key = taskOfHref(href);
      if (key) {
        tasks?.open(key, e.metaKey || e.ctrlKey || e.button === 1);
        return;
      }
      // A document of the project (a relative link, made a viewer link by projectTree): the viewer opens it
      const doc = docOf(href);
      if (doc) {
        onopen?.(doc);
        return;
      }
      // A malformed `%` is no heading's (ATM-676, audit D9: it threw here)
      const wanted = safeDecode(href.slice(1));
      if (wanted === null) return;
      const heading = [...host.querySelectorAll('h1, h2, h3, h4, h5, h6')].find(
        (h) => slug(h.textContent ?? '') === wanted,
      );
      heading?.scrollIntoView({ behavior: scrollBehavior(), block: 'start' });
      return;
    }
    // A link to the dashboard itself (a task's or a document's URL) opens here, a new history entry for Back
    const address = dashboardAddress(href);
    if (address !== null) {
      e.preventDefault();
      navigate(address);
      return;
    }
    a.setAttribute('target', '_blank');
    a.setAttribute('rel', 'noopener noreferrer');
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div
  class="compmd"
  class:compmd-inline={inline}
  class:compmd-stale={stale}
  data-compmd={failed ? 'failed' : drawn ? 'ready' : 'loading'}
  onclick={follow}
  onauxclick={(e) => {
    // A middle click on a task's key: its tab of its own (other links: the browser's own)
    const a = (e.target as Element | null)?.closest('a[href^="#task="]');
    if (a && e.button === 1) follow(e);
  }}
>
  {#if failed}
    <p class="compmd-note" role="note">Shown as written: the formatting couldn’t load ({loadError}).</p>
  {/if}
  <div class="compmd-page" hidden={failed || stale} bind:this={host}></div>
  {#if plain !== undefined && !drawn && !failed}
    <!-- Its turn not come yet: the code as written, where CompMD will draw it (ATM-587). Hidden by the style below as
         soon as CompMD has drawn anything, before it says so: both at once made the run twice as tall for a moment -->
    <div class="compmd-page compmd-waiting"><pre><code>{plain}</code></pre></div>
  {/if}
  {#if failed}<div class="compmd-plain">{text}</div>{/if}
  {#each undrawn as component (component)}
    <p class="compmd-note" role="note">A {component} here couldn’t be drawn; the console says why.</p>
  {/each}
</div>

<style>
  /* The code as written gives way the moment CompMD has drawn the text (ATM-587); not to a drawing of an earlier text
     (ATM-625) */
  .compmd:not(.compmd-stale) > .compmd-page:not(:empty) + .compmd-waiting {
    display: none;
  }
</style>
