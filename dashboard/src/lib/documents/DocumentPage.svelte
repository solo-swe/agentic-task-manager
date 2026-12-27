<script lang="ts" module>
  /** What of a document a page shows: all of it, or (a review's rendered diff, ATM-591) its parts, each shown or folded */
  export interface PagePart {
    type: 'shown' | 'fold';
    from: number;
    to: number;
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';
  import { gutterRows, legibleRows, type DrawnLine, type GutterRow } from '../compmd';
  import type { DocumentRef } from '../documents';
  import LinePlus from '../ui/LinePlus.svelte';
  import CompMd from './CompMd.svelte';

  let {
    text,
    path,
    kind,
    lines,
    parts,
    marked,
    threaded,
    imageUrl,
    readText,
    onopen,
    onplaced,
    onunfold,
    onpress,
    onover,
    held = null,
    overlay,
    zoom = 100,
    page = $bindable(),
  }: {
    zoom?: number;
    onpress?: (lines: [number, number], extend: boolean) => void;
    onover?: (lines: [number, number]) => void;
    held?: [number, number] | null;
    text: string;
    path: string;
    kind: string;
    lines: number;
    parts?: readonly PagePart[] | null;
    marked?: (from: number, to: number) => boolean;
    /** Whether a row's lines start a thread, whose mark is beside them: its + only once picked, by its number */
    threaded?: (from: number, to: number) => boolean;
    imageUrl?: (path: string) => string | null;
    readText?: (path: string) => Promise<string | null>;
    onopen?: (ref: DocumentRef) => void;
    onplaced?: (placed: { drawn: DrawnLine[]; rows: GutterRow[] }) => void;
    onunfold?: (part: PagePart) => void;
    overlay?: Snippet;
    page?: HTMLElement;
  } = $props();

  const markdown = $derived(kind === 'markdown');
  const shown = $derived(parts ?? [{ type: 'shown' as const, from: 1, to: lines }]);
  const folded = $derived(shown.length > 1);

  let placed = $state.raw<Record<number, { drawn: DrawnLine[]; rows: GutterRow[] }>>({});
  const shownParts = $derived(shown.filter((p) => p.type === 'shown'));
  const within = (p: PagePart, line: number) => line >= p.from && line <= p.to;
  const drawn = $derived(shownParts.flatMap((p) => (placed[p.from]?.drawn ?? []).filter((l) => within(p, l.line))));
  const rows = $derived(shownParts.flatMap((p) => (placed[p.from]?.rows ?? []).filter((r) => within(p, r.from))));
  const legible = $derived(legibleRows(rows, 18));
  $effect(() => {
    onplaced?.({ drawn, rows });
  });
  $effect(() => {
    void path;
    placed = {};
    measured = {};
  });

  let measured: Record<number, { lines: DrawnLine[]; from: HTMLElement }> = {};
  const scale = $derived(zoom / 100);
  function measure(part: PagePart, lines: DrawnLine[], from: HTMLElement) {
    const s = scale;
    const own = s === 1 ? lines : lines.map((l) => ({ line: l.line, rects: l.rects.map((r) => unscaled(r, s)) }));
    measured = { ...measured, [part.from]: { lines: own, from } };
    place(part, own, from);
  }
  const unscaled = (r: DrawnLine['rects'][number], s: number) => ({
    x: r.x / s,
    y: r.y / s,
    width: r.width / s,
    height: r.height / s,
  });
  $effect(() => {
    const el = page;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const moved = new ResizeObserver(() => {
      for (const part of shownParts) {
        const m = measured[part.from];
        if (m?.from.isConnected) place(part, m.lines, m.from);
      }
    });
    moved.observe(el);
    return () => moved.disconnect();
  });

  function place(part: PagePart, lines: DrawnLine[], from: HTMLElement) {
    const el = page;
    if (!el || !markdown) return;
    const box = el.getBoundingClientRect();
    const at = from.getBoundingClientRect();
    const style = getComputedStyle(from);
    const s = scale;
    const dx = (at.left - box.left) / s + from.clientLeft + parseFloat(style.paddingLeft || '0');
    const dy = (at.top - box.top) / s + from.clientTop + parseFloat(style.paddingTop || '0');
    const round = (n: number) => Math.round(n * 10) / 10;
    const moved = lines.map((l) => ({
      line: l.line,
      rects: l.rects.map((r) => ({
        x: round(r.x + dx),
        y: round(r.y + dy),
        width: round(r.width),
        height: round(r.height),
      })),
    }));
    const whole = !folded && part.from === 1;
    const next = gutterRows(
      moved,
      part.to,
      whole
        ? { top: 0, bottom: el.clientHeight }
        : { top: (at.top - box.top) / s, bottom: (at.bottom - box.top) / s, first: part.from },
    ).map((r) => ({ ...r, top: round(r.top), height: round(r.height) }));
    const was = placed[part.from];
    if (JSON.stringify(was) === JSON.stringify({ drawn: moved, rows: next })) return;
    placed = { ...placed, [part.from]: { drawn: moved, rows: next } };
  }

  let hover = $state<number | null>(null);
  function rowAt(e: MouseEvent): GutterRow | null {
    const el = page;
    if (!el) return null;
    const y = (e.clientY - el.getBoundingClientRect().top) / scale;
    return rows.find((r) => r.drawn && y >= r.top && y < r.top + r.height) ?? null;
  }
  function move(e: MouseEvent) {
    if (!onpress) return;
    const row = rowAt(e);
    const at = row?.from ?? null;
    if (at !== hover) hover = at;
    if (row) onover?.([row.from, row.to]);
  }
  function press(e: MouseEvent, row: GutterRow) {
    if (e.button !== 0) return;
    e.preventDefault();
    onpress?.([row.from, row.to], e.shiftKey);
  }
  const isHeld = (row: GutterRow) => !!held && row.from <= held[1] && row.to >= held[0];
</script>

<!-- A page on the desk: each theme may give it its own paper (--doc-page-*, themes/*.css) -->
<!-- svelte-ignore a11y_no_static_element_interactions (the pointer over a line shows its +; the + is the button) -->
<article
  class="doc-page"
  class:folded
  class:pickable={!!onpress}
  data-kind={kind}
  bind:this={page}
  onmousemove={move}
  onmouseleave={() => (hover = null)}
>
  {#if markdown && rows.length}
    <!-- A Markdown document's line numbers (T-406): each line beside its text, where CompMD drew it; lines that draw
         nothing in the gaps. In a review, each row that draws text takes a + under the pointer (ATM-650) -->
    <div class="doc-gutter doc-gutter-lines" id="doc-gutter" aria-hidden={onpress ? undefined : 'true'}>
      {#each legible as row (row.from)}
        <!-- svelte-ignore a11y_no_static_element_interactions (pressing a number picks its lines, as its + does) -->
        <div
          class:marked={marked?.(row.from, row.to) ?? false}
          class:blank={!row.drawn}
          class:picked={isHeld(row)}
          data-line={row.from}
          style:top="{row.top}px"
          style:height="{row.height}px"
          onmousedown={onpress && row.drawn ? (e) => press(e, row) : undefined}
        >
          <!-- A row of several lines (a paragraph's, on one visual line) by its first: the range is the + 's to say -->
          {row.from}
          {#if onpress && row.drawn && (isHeld(row) || (hover === row.from && !threaded?.(row.from, row.to)))}
            <LinePlus
              line={row.from === row.to ? row.from : `${row.from}–${row.to}`}
              held={isHeld(row)}
              left="calc(100% + var(--space-2))"
              onpress={(e) => press(e, row)}
            />
          {/if}
        </div>
      {/each}
    </div>
  {/if}
  {@render overlay?.()}
  {#key path}
    {#each shown as part (part.from)}
      {#if part.type === 'shown'}
        <div class="doc-part" data-from={part.from} data-to={part.to}>
          <CompMd
            {text}
            {path}
            {imageUrl}
            {readText}
            {onopen}
            only={folded ? [part.from, part.to] : undefined}
            onlines={(drawnLines, from) => measure(part, drawnLines, from)}
          />
        </div>
      {:else}
        {@const count = part.to - part.from + 1}
        <button class="doc-fold" data-from={part.from} onclick={() => onunfold?.(part)}>
          Show {count} unchanged {count === 1 ? 'line' : 'lines'}
        </button>
      {/if}
    {/each}
  {/key}
</article>

<style>
  .doc-fold {
    display: block;
    position: relative;
    z-index: 1;
    width: 100%;
    margin: var(--space-4) 0;
    padding: var(--space-2) var(--space-6);
    border: none;
    border-top: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
    background: color-mix(in srgb, var(--accent) 6%, transparent);
    color: var(--accent);
    font: inherit;
    font-family: var(--font-sans);
    font-size: var(--text-xs);
    text-align: left;
    cursor: pointer;
  }
</style>
