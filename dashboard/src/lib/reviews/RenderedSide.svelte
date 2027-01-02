<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { ProjectDocument } from '$generated/api';
  import {
    completeRequest,
    loadCompmd,
    processText,
    topBlocks,
    type Block,
    type DrawnLine,
    type GutterRow,
  } from '../compmd';
  import DocumentPage from '../documents/DocumentPage.svelte';
  import { CONTEXT, linesUnder, renderedParts, type RenderedPart } from './diff';
  import { documentLinks } from './links';
  import type { Side } from '$generated/api';
  import type { Chain, LineSelection } from './types';

  let {
    doc,
    side,
    changed,
    selected = null,
    selectedChain = null,
    picking = null,
    label,
    docStyle = null,
    zoom = 100,
    whole = false,
    chains = [],
    chainBox,
    threadMark,
    composer,
    imageUrl,
    readText,
    onpick,
    onparts,
  }: {
    whole?: boolean;
    chains?: readonly Chain[];
    chainBox?: Snippet<[Chain]>;
    threadMark?: Snippet<[Chain]>;
    composer?: Snippet;
    doc: ProjectDocument;
    side: Side;
    changed: ReadonlySet<number>;
    selected?: [number, number] | null;
    selectedChain?: string | null;
    picking?: [number, number] | null;
    label: string;
    docStyle?: string | null;
    zoom?: number;
    imageUrl?: (path: string) => string | null;
    readText?: (path: string) => Promise<string | null>;
    onpick?: (picked: LineSelection, below: number) => void;
    /** The parts of the document shown and folded, each time they change */
    onparts?: (parts: readonly RenderedPart[]) => void;
  } = $props();

  let pageEl = $state<HTMLElement>();
  const openLink = documentLinks();

  const text = $derived(doc.text ?? doc.document);
  let blocks = $state.raw<Block[] | null>(null);
  $effect(() => {
    const [source, path, read] = [text, doc.path, readText];
    let gone = false;
    loadCompmd()
      .then(async (compmd) => {
        const request = await completeRequest(compmd, source, { path, readText: read });
        if (!gone) blocks = topBlocks(processText(compmd, source, undefined, path, {}, false, request).tree);
      })
      .catch(() => {
        if (!gone) blocks = [];
      });
    return () => {
      gone = true;
    };
  });
  let opened = $state.raw<ReadonlySet<number>>(new Set());
  const commented = $derived([
    ...chains.flatMap((c) => (c.anchor.lines ? [c.anchor.lines] : [])),
    ...(picking ? [picking] : []),
  ]);
  const range = (r: [number, number]) => Array.from({ length: r[1] - r[0] + 1 }, (_, i) => r[0] + i);
  const near = $derived.by((): ReadonlySet<number> => {
    return new Set([...changed, ...(selected ? range(selected) : []), ...commented.flatMap(range)]);
  });
  const parts = $derived(
    !blocks
      ? null
      : whole
        ? [{ type: 'shown' as const, from: 1, to: Math.max(doc.lines, 1) }]
        : renderedParts(blocks, near, doc.lines, opened, CONTEXT),
  );
  $effect(() => {
    if (parts) onparts?.(parts);
  });

  let drawn = $state.raw<DrawnLine[]>([]);
  function placedOn({ drawn: lines }: { drawn: DrawnLine[]; rows: GutterRow[] }) {
    if (JSON.stringify(lines) !== JSON.stringify(drawn)) drawn = lines;
  }

  function unfold(fold: RenderedPart) {
    opened = new Set([...opened, fold.from]);
  }

  let dragged = $state<{ at: [number, number]; lines: [number, number] } | null>(null);
  function press(lines: [number, number], extend: boolean) {
    window.getSelection()?.removeAllRanges();
    const from = extend && picking ? picking : lines;
    dragged = { at: from, lines: [Math.min(from[0], lines[0]), Math.max(from[1], lines[1])] };
  }
  function over(lines: [number, number]) {
    const d = dragged;
    if (!d) return;
    const next: [number, number] = [Math.min(d.at[0], lines[0]), Math.max(d.at[1], lines[1])];
    if (next[0] !== d.lines[0] || next[1] !== d.lines[1]) dragged = { ...d, lines: next };
  }
  function letGo() {
    const d = dragged;
    if (!d) return;
    dragged = null;
    const el = pageEl;
    if (!el || !onpick) return;
    const [from, to] = d.lines;
    const quote = text
      .split('\n')
      .slice(from - 1, to)
      .join('\n');
    const boxes = drawn.filter((l) => l.line >= from && l.line <= to).flatMap((l) => l.rects);
    const bottom = boxes.length ? Math.max(...boxes.map((r) => r.y + r.height)) : 0;
    onpick({ side, lines: [from, to], quote }, el.getBoundingClientRect().top + bottom * scale);
  }
  const held = $derived(dragged?.lines ?? picking);

  const within = (r: [number, number] | null, n: number) => !!r && n >= r[0] && n <= r[1];
  const inSelected = (n: number) => within(selected, n);
  const inAnyChain = (n: number) => chains.some((c) => within(c.anchor.lines, n));
  const marks = $derived(
    drawn
      .filter((l) => changed.has(l.line) || inSelected(l.line) || within(held, l.line) || inAnyChain(l.line))
      .flatMap((l) =>
        l.rects.map((rect, i) => ({
          rect,
          kind: within(held, l.line)
            ? 'picked'
            : inSelected(l.line)
              ? 'commented'
              : changed.has(l.line)
                ? side === 'old'
                  ? 'removed'
                  : 'added'
                : 'anchored',
          start: changed.has(l.line) && i === 0 && !changed.has(l.line - 1),
        })),
      ),
  );
  function rowMarked(from: number, to: number) {
    for (let n = from; n <= to; n++) if (changed.has(n) || inSelected(n)) return true;
    return false;
  }

  function select() {
    const el = pageEl;
    const selection = window.getSelection();
    if (!el || !selection || selection.isCollapsed || !onpick) return;
    const box = el.getBoundingClientRect();
    const range = selection.getRangeAt(0);
    const rects = [...range.getClientRects()].map((r) => ({
      top: (r.top - box.top) / scale,
      bottom: (r.bottom - box.top) / scale,
    }));
    const lines = linesUnder(drawn, rects);
    if (lines) onpick({ side, lines, quote: selection.toString() }, range.getBoundingClientRect().bottom);
  }

  const NEW = '\u0000new';
  let rowEl = $state<HTMLElement>();
  let marginEl = $state<HTMLElement>();
  let geometry = $state<{ left: number; top: number; right: number; margin: number } | null>(null);
  function measureRow() {
    const page = pageEl;
    const margin = marginEl;
    const row = rowEl;
    if (!page || !margin || !row) return;
    const at = row.getBoundingClientRect();
    const p = page.getBoundingClientRect();
    const next = {
      left: (p.left - at.left) / scale,
      top: (p.top - at.top) / scale,
      right: (p.right - at.left) / scale,
      margin: (margin.getBoundingClientRect().left - at.left) / scale,
    };
    if (JSON.stringify(next) !== JSON.stringify(geometry)) geometry = next;
  }
  $effect(() => {
    const row = rowEl;
    if (!row || typeof ResizeObserver === 'undefined') return;
    const sized = new ResizeObserver(() => measureRow());
    for (const el of [row, pageEl, marginEl]) if (el) sized.observe(el);
    measureRow();
    return () => sized.disconnect();
  });
  $effect(() => {
    void drawn;
    measureRow();
  });

  function anchorOf(lines: [number, number]): { x: number; y: number } | null {
    const rects = drawn.filter((l) => l.line >= lines[0] && l.line <= lines[1]).flatMap((l) => l.rects);
    if (!rects.length) return null;
    const top = Math.min(...rects.map((r) => r.y));
    const first = rects.filter((r) => r.y < top + 2);
    const height = Math.max(...first.map((r) => r.height));
    return { x: Math.max(...first.map((r) => r.x + r.width)), y: top + height / 2 };
  }
  let heights = $state<Record<string, number>>({});
  const GAP = 8;
  const balloons = $derived.by(() => {
    if (!geometry) return [];
    const g = geometry;
    const entries = [
      ...chains.flatMap((c) => (c.anchor.lines ? [{ id: c.id, chain: c as Chain | null, lines: c.anchor.lines }] : [])),
      ...(picking && composer ? [{ id: NEW, chain: null, lines: picking }] : []),
    ]
      .map((e) => ({ ...e, anchor: anchorOf(e.lines) }))
      .filter((e): e is typeof e & { anchor: { x: number; y: number } } => e.anchor !== null)
      .sort((a, b) => a.anchor.y - b.anchor.y || (a.id === NEW ? 1 : b.id === NEW ? -1 : 0));
    let bottom = -Infinity;
    return entries.map((e) => {
      const y = g.top + e.anchor.y;
      const top = Math.max(y - 16, bottom + GAP);
      bottom = top + (heights[e.id] ?? 64);
      return { ...e, top, from: { x: g.left + e.anchor.x + 4, y } };
    });
  });
  const marginHeight = $derived(balloons.length ? Math.max(...balloons.map((b) => b.top + (heights[b.id] ?? 64))) : 0);
  const hasMargin = $derived((!!chainBox && chains.length > 0) || (!!picking && !!composer));
  const threadMarks = $derived.by(() => {
    if (!threadMark) return [];
    const starts = chains
      .flatMap((c) => (c.anchor.lines ? [c.anchor.lines[0]] : []))
      .filter((line, i, all) => all.indexOf(line) === i);
    return starts.flatMap((line) => {
      const rects = drawn.filter((l) => l.line === line).flatMap((l) => l.rects);
      if (!rects.length) return [];
      const first = rects.reduce((a, r) => (r.y < a.y ? r : a));
      return [
        {
          line,
          chains: chains.filter((c) => c.anchor.lines?.[0] === line),
          x: Math.min(...rects.filter((r) => r.y < first.y + 2).map((r) => r.x)),
          y: first.y,
        },
      ];
    });
  });

  const scale = $derived(zoom / 100);
  let natural = $state({ width: 0, height: 0 });
  const scaled = $derived(zoom !== 100 && natural.width > 0);
  $effect(() => {
    const row = rowEl;
    if (!row || typeof ResizeObserver === 'undefined') return;
    const measure = () => {
      const next = { width: row.offsetWidth, height: row.offsetHeight };
      if (next.width !== natural.width || next.height !== natural.height) natural = next;
    };
    measure();
    const sized = new ResizeObserver(measure);
    sized.observe(row);
    return () => sized.disconnect();
  });
</script>

<svelte:window onmouseup={letGo} />

<!-- svelte-ignore a11y_no_static_element_interactions (a selection, made with the mouse, offers a comment) -->
<div
  class="diff-pane diff-{side} doc-sheet"
  class:with-margin={hasMargin}
  class:zoomed={scaled}
  data-doc-style={docStyle}
  data-zoom={zoom}
  onmouseup={select}
>
  <div class="diff-pane-label">{label}</div>
  {#if parts}
    <!-- Zoomed (ATM-978), the row is laid out at its width at 100% and drawn larger or smaller as a whole, in a frame of
         the size it is drawn at; at 100% the frame takes no part in the layout -->
    <div
      class="diff-zoom-frame"
      style:width={scaled ? `${natural.width * scale}px` : null}
      style:height={scaled ? `${natural.height * scale}px` : null}
    >
      <div class="doc-margined" bind:this={rowEl} style:transform={scaled ? `scale(${scale})` : null}>
        <DocumentPage
          {zoom}
          {text}
          path={doc.path}
          {imageUrl}
          {readText}
          onopen={openLink}
          kind="markdown"
          lines={doc.lines}
          {parts}
          marked={rowMarked}
          threaded={threadMark
            ? (from, to) => chains.some((c) => !!c.anchor.lines && c.anchor.lines[0] >= from && c.anchor.lines[0] <= to)
            : undefined}
          onplaced={placedOn}
          onunfold={unfold}
          onpress={onpick ? press : undefined}
          onover={over}
          {held}
          bind:page={pageEl}
        >
          {#snippet overlay()}
            {#each marks as mark, i (i)}
              <div
                class="diff-block-mark diff-{mark.kind}"
                data-change={mark.start ? '' : undefined}
                style:left="{mark.rect.x - 4}px"
                style:top="{mark.rect.y}px"
                style:width="{mark.rect.width + 8}px"
                style:height="{mark.rect.height}px"
              ></div>
            {/each}
            {#each threadMarks as m (m.line)}
              <div class="doc-thread-mark" style:left="{m.x}px" style:top="{m.y}px">
                {#each m.chains as chain (chain.id)}{@render threadMark?.(chain)}{/each}
              </div>
            {/each}
          {/snippet}
        </DocumentPage>
        {#if hasMargin}
          <!-- The comments, each in a balloon beside the text it is on, as Word's margin -->
          <div class="doc-margin" bind:this={marginEl} style:min-height="{marginHeight}px">
            {#each balloons as b (b.id)}
              <div
                class="doc-balloon"
                class:selected={b.chain !== null && b.chain.id === selectedChain}
                class:writing={b.id === NEW}
                data-balloon={b.chain?.id ?? 'new'}
                style:top="{b.top}px"
                bind:offsetHeight={heights[b.id]}
              >
                {#if b.chain}{@render chainBox?.(b.chain)}{:else}{@render composer?.()}{/if}
              </div>
            {/each}
          </div>
          <!-- Callouts: from the text, along to the page's edge, then to its balloon -->
          {#if geometry}
            <svg class="doc-callouts" aria-hidden="true">
              {#each balloons as b (b.id)}
                <polyline
                  class:selected={b.chain !== null && b.chain.id === selectedChain}
                  class:writing={b.id === NEW}
                  points="{b.from.x},{b.from.y} {geometry.right},{b.from.y} {geometry.margin},{b.top + 16}"
                />
              {/each}
            </svg>
          {/if}
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  /* The desk the page lies on: the viewer's, in the document style or the theme's page (Auto) as the viewer draws it
     (app.css, doc-styles.css, themes/*.css), so the two never differ */
  /* Narrower than its page, or zoomed wider than the side (ATM-983, ATM-978): the side scrolls sideways, the page whole,
     as a word processor's or a PDF's */
  .diff-pane {
    min-width: 0;
    overflow-x: auto;
    padding: var(--space-6) var(--space-8) var(--space-9);
    background: var(--doc-desk);
  }
  .diff-pane-label {
    max-width: 820px;
    margin: 0 auto var(--space-4);
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }
  /* The page is the viewer's (ATM-645): as tall as its document, its width and margin the viewer's. Out of a scroller
     of its own, the viewer's "fill the window" height is nothing here */
  .diff-pane :global(.doc-page) {
    min-height: 0;
  }
  /* The page and its comments' margin, side by side (ATM-651), as wide as the two (the page's width is its paper's,
     app.css); in the middle of a wider side, at its left in a narrower one; the callouts over both */
  .doc-margined {
    position: relative;
    display: flex;
    align-items: flex-start;
    gap: var(--space-8);
    width: max-content;
    margin: 0 auto;
    transform-origin: 0 0;
  }
  /* Zoomed: the frame is the row's size as drawn, in the middle of the side as the row is at 100% */
  .diff-zoom-frame {
    margin: 0 auto;
  }
  /* Inside it, the row at its corner: the scale draws it from there to the frame's size */
  .diff-pane.zoomed .doc-margined {
    margin: 0;
  }
  /* The margin's width, and the room it takes beside the page (the split gives a side with one that much more) */
  .diff-pane {
    --doc-margin-width: 280px;
    --doc-margin-room: calc(var(--doc-margin-width) + var(--space-8));
  }
  .doc-margin {
    position: relative;
    flex: 0 0 var(--doc-margin-width);
    width: var(--doc-margin-width);
  }
  .doc-balloon {
    position: absolute;
    left: 0;
    right: 0;
    z-index: 2;
    font-family: var(--font-sans);
  }
  /* A chain, or the comment being written, fitted to the balloon: no margin of its own (the callout ends at its edge),
     less padding, its text not indented under the author's avatar; the hint on a line of its own */
  .doc-balloon :global(.chain),
  .doc-balloon :global(.diff-composer) {
    margin: 0;
    padding: var(--space-4) var(--space-5);
    font-size: var(--text-sm);
  }
  .doc-balloon :global(.chain-body),
  .doc-balloon :global(.chain-reply),
  .doc-balloon :global(.chain-reply-button) {
    margin-left: 0;
  }
  .doc-balloon :global(.diff-composer-hint) {
    flex-basis: 100%;
    margin-right: 0;
  }
  .doc-callouts {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
    pointer-events: none;
    z-index: 1;
  }
  .doc-callouts polyline {
    fill: none;
    stroke: color-mix(in srgb, var(--yellow) 70%, var(--text-muted));
    stroke-width: 1;
    stroke-dasharray: 3 3;
  }
  .doc-callouts polyline.selected {
    stroke: var(--yellow);
    stroke-width: 1.5;
    stroke-dasharray: none;
  }
  .doc-callouts polyline.writing {
    stroke: var(--accent);
    stroke-dasharray: none;
  }
  /* A thread's mark (ATM-1375), in the page's own margin left of its text's first line: no room taken beside the page */
  .doc-thread-mark {
    position: absolute;
    z-index: 2;
    display: flex;
    gap: var(--space-1);
    translate: calc(-100% - var(--space-5)) 0;
    font-family: var(--font-sans);
  }
  .diff-block-mark {
    position: absolute;
    pointer-events: none;
    border-radius: var(--radius-sm);
  }
  .diff-removed {
    background: color-mix(in srgb, var(--red) 16%, transparent);
  }
  .diff-added {
    background: color-mix(in srgb, var(--green) 16%, transparent);
  }
  .diff-picked {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    box-shadow: inset 3px 0 0 var(--accent);
  }
  .diff-commented {
    background: color-mix(in srgb, var(--yellow) 24%, transparent);
    box-shadow: inset 3px 0 0 var(--yellow);
  }
  /* Text a comment is on, as Word marks it: faintly, until its chain is selected */
  .diff-anchored {
    background: color-mix(in srgb, var(--yellow) 12%, transparent);
  }
</style>
