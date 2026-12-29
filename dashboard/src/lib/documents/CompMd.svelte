<script lang="ts">
  import { onDestroy } from 'svelte';
  import {
    blocksIn,
    completeRequest,
    dashboardAddress,
    documentFolder,
    externalLinks,
    hrefOf,
    linkAt,
    loadCompmd,
    processText,
    safeDecode,
    slug,
    taskData,
    taskOfHref,
    type CompmdModule,
    type textRequest,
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

  type TextData = Parameters<typeof processText>[2];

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
    readText?: (path: string) => Promise<string | null>;
    inline?: boolean;
    plain?: string;
    only?: readonly [number, number];
    tasks?: TaskLinks;
    onlines?: (lines: DrawnLine[], from: HTMLElement) => void;
    lineHeights?: ReadonlyMap<number, number> | null;
    onopen?: (ref: DocumentRef) => void;
  } = $props();

  let cancelTurn: (() => void) | null = null;
  let turnDone: (() => void) | null = null;
  const TURN_LIMIT_MS = 3000;

  const docLink = $derived(
    task || path || onopen
      ? (url: string) => {
          const ref = referenceTo(url, path);
          return ref ? viewerLink(ref) : null;
        }
      : undefined,
  );

  type View = ReturnType<ReturnType<CompmdModule['createSandbox']>['open']>;

  function folderOptions(): Partial<ViewFolder> {
    if (!imageUrl) return {};
    const fileUrl = (file: string) => imageUrl?.(file) ?? null;
    return {
      resolve: (destination: string, kind: DestinationKind) => documentFolder(fileUrl, path).resolve(destination, kind),
      ...(inApp ? { files: appFile } : {}),
    };
  }

  let host: HTMLElement | undefined = $state();
  let failed = $state(false);
  let loadError = $state('');
  let undrawn = $state<string[]>([]);
  let drawn = $state(false);
  let stale = $state(false);
  let view: View | null = null;
  let opened = $state(false);
  let heightsGiven = false;
  $effect(() => {
    const heights = lineHeights;
    if (!opened || !view || (!heights?.size && !heightsGiven)) return;
    view.lineHeights(heights ?? new Map());
    heightsGiven = !!heights?.size;
  });
  let unfollow: (() => void) | null = null;
  let destroyed = false;
  let rendered = '';
  let measuring = 0;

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

  const key = $derived(
    text +
      '\u0000' +
      JSON.stringify(task ? taskData(task) : null) +
      '\u0000' +
      (path ?? '') +
      '\u0000' +
      (only?.join('-') ?? '') +
      (onlines ? '\u0000lines' : ''),
  );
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
        if (key !== rendered) return;
        const request = await completeRequest(compmd, text, { task, path, origins: !!onlines, readText });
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
      const processed = processText(compmd, text, task, path, { docLink, taskKnown: tasks?.known }, !!onlines, request);
      const tree = only ? blocksIn(processed.tree, only) : processed.tree;
      const components = processed.components;
      if (!view) {
        view = sandboxOf(compmd).open(target, { components, ...folderOptions() });
        opened = true;
        view.on('rendered', () => {
          externalLinks(target);
          drawn = true;
          stale = false;
          turnDone?.();
          turnDone = null;
        });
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
        view.on('layout', () => void measureLines(shown, target));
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

  function follow(e: MouseEvent) {
    const a = linkAt(e.target);
    if (!a || !host?.contains(a)) return;
    const href = hrefOf(a);
    if (href.startsWith('#')) {
      e.preventDefault();
      const key = taskOfHref(href);
      if (key) {
        tasks?.open(key, e.metaKey || e.ctrlKey || e.button === 1);
        return;
      }
      const doc = docOf(href);
      if (doc) {
        onopen?.(doc);
        return;
      }
      const wanted = safeDecode(href.slice(1));
      if (wanted === null) return;
      const heading = [...host.querySelectorAll('h1, h2, h3, h4, h5, h6')].find(
        (h) => slug(h.textContent ?? '') === wanted,
      );
      heading?.scrollIntoView({ behavior: scrollBehavior(), block: 'start' });
      return;
    }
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
