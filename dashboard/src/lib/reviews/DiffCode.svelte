<script lang="ts" module>
  /** A line of a run: its text, its number on each side shown (none: a padding line, where the other side has one),
   * and what changed */
  export interface CodeLine {
    text: string;
    old: number | null;
    new: number | null;
    kind: 'context' | 'removed' | 'added' | 'changed' | 'pad';
    /** The line's place in the file, the same in every layout and however its blocks are cut (`lineKey`) */
    at?: string;
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';
  import { FRONTMATTER_LINES, type DrawnLine } from '../compmd';
  import CompMd from '../documents/CompMd.svelte';
  import LinePlus from '../ui/LinePlus.svelte';
  import { type FileAnnotator, type LineItems, hasItems, lineItems } from './annotations';
  import { fenced } from './diff';
  import LineMarks from './LineMarks.svelte';

  let {
    lines,
    language,
    numbers = 'new',
    keys = [],
    changes = [],
    picked = null,
    marked = null,
    others,
    wrap = false,
    heights = null,
    onwrapped,
    onpick,
    onover,
    annotate,
    anchored,
    threadsAt,
    threadMarks,
  }: {
    anchored?: ReadonlySet<number>;
    threadsAt?: ReadonlySet<number>;
    threadMarks?: Snippet<[number]>;
    annotate?: FileAnnotator;
    wrap?: boolean;
    heights?: readonly number[] | null;
    onwrapped?: (natural: number[]) => void;
    marked?: [number, number] | null;
    others?: ReadonlySet<number>;
    lines: CodeLine[];
    language: string | null;
    keys?: string[];
    changes?: number[];
    numbers?: 'old' | 'new' | 'both';
    picked?: [number, number] | null;
    onpick?: (index: number, extend: boolean) => void;
    onover?: (index: number) => void;
  } = $props();

  const source = $derived(lines.map((l) => l.text).join('\n'));
  const blank = $derived(lines.every((l) => l.kind === 'pad' || l.text.trim() === ''));
  const text = $derived(
    fenced(
      lines.map((l) => l.text),
      language,
    ),
  );

  let el = $state<HTMLElement>();
  let layout = $state<{ top: number; lineHeight: number } | null>(null);
  let hover = $state<number | null>(null);

  let behind = $state.raw<{ index: number; items: LineItems } | null>(null);
  let asking = $state.raw<{ index: number; failed: string | null } | null>(null);
  let listing = $state(false);
  const ANNOTATE_AFTER_MS = 200;
  $effect(() => {
    const [i, annotator] = [hover, annotate];
    if (i === null || !annotator) return;
    const number = lines[i]?.new;
    if (number === null || number === undefined || behind?.index === i) return;
    const timer = setTimeout(async () => {
      asking = { index: i, failed: null };
      try {
        const annotations = await annotator.load(number);
        if (hover !== i) return;
        const items = annotations ? lineItems(annotations, number) : null;
        behind = items && hasItems(items) ? { index: i, items } : null;
        if (asking?.index === i) asking = null;
      } catch (e) {
        if (hover === i) asking = { index: i, failed: e instanceof Error ? e.message : String(e) };
      }
    }, ANNOTATE_AFTER_MS);
    return () => clearTimeout(timer);
  });
  $effect(() => {
    if (!annotate) [behind, asking] = [null, null];
  });
  const showsBehind = (i: number) => !!behind && behind.index === i && (hover === i || listing);

  const FALLBACK_LINE = 20;

  function measure() {
    if (!el) return;
    const code = el.querySelector<HTMLElement>('.compmd-page pre > code');
    if (!code) {
      const state = el.querySelector('.compmd')?.getAttribute('data-compmd');
      if (state === 'failed' && layout?.lineHeight !== FALLBACK_LINE) layout = { top: 0, lineHeight: FALLBACK_LINE };
      return;
    }
    const drawnHeight = code.getBoundingClientRect().height;
    const styled = () => {
      const style = getComputedStyle(code);
      return parseFloat(style.lineHeight) || parseFloat(style.fontSize) * 1.6 || 20;
    };
    const lineHeight = !wrap && lines.length && drawnHeight > 0 ? drawnHeight / lines.length : styled();
    const top = code.getBoundingClientRect().top - el.getBoundingClientRect().top;
    if (layout?.top !== top || layout.lineHeight !== lineHeight) layout = { top, lineHeight };
  }
  $effect(() => {
    void wrap;
    requestAnimationFrame(() => measure());
  });

  $effect(() => {
    const target = el;
    if (!target) return;
    measure();
    const resize = new ResizeObserver(measure);
    resize.observe(target);
    const drawn = target.querySelector('.compmd') ?? target;
    const rendered = new MutationObserver(measure);
    rendered.observe(drawn, { childList: true, subtree: true, attributes: true, attributeFilter: ['data-compmd'] });
    return () => {
      resize.disconnect();
      rendered.disconnect();
    };
  });

  let wrapped = $state.raw<{ top: number; height: number }[] | null>(null);
  let natural: number[] = [];
  const FIRST_LINE = FRONTMATTER_LINES + 2;
  function wrappedFrom(drawn: readonly DrawnLine[], from: HTMLElement) {
    if (!el || !wrap) return;
    const lineHeight = layout?.lineHeight ?? FALLBACK_LINE;
    const shift = from.getBoundingClientRect().top - el.getBoundingClientRect().top;
    const boxes = new Map(drawn.map((d) => [d.line, d.rects.filter((r) => r.height > 0)]));
    const measured = lines.map((_, i) => {
      const rects = boxes.get(i + FIRST_LINE) ?? [];
      const middles = rects.map((r) => r.y + r.height / 2).sort((a, b) => a - b);
      const rows = middles.filter((m, k) => k === 0 || m - middles[k - 1] > lineHeight / 2);
      return rows.length ? { top: rows[0] - lineHeight / 2 + shift, count: rows.length } : null;
    });
    const own = measured.map((m) => (m ? m.count : 1) * lineHeight);
    if (JSON.stringify(own) !== JSON.stringify(natural)) {
      natural = own;
      onwrapped?.(own);
    }
    const tops: number[] = [];
    measured.forEach((m, i) => {
      tops.push(m ? m.top : i === 0 ? (layout?.top ?? 0) : tops[i - 1] + Math.max(own[i - 1], heights?.[i - 1] ?? 0));
    });
    const rows = lines.map((_, i) => {
      const height = Math.max(own[i], heights?.[i] ?? 0);
      const next = i + 1 < lines.length ? tops[i + 1] - tops[i] : null;
      return { top: tops[i], height: next === null ? height : next > 0 ? next : lineHeight };
    });
    if (JSON.stringify(rows) !== JSON.stringify(wrapped)) wrapped = rows;
  }
  $effect(() => {
    if (!wrap) {
      wrapped = null;
      natural = [];
    }
  });
  const lineHeights = $derived.by(() => {
    if (!wrap || !heights || !layout) return null;
    const one = layout.lineHeight;
    return new Map(
      heights.flatMap((h, i) => (h > one + 0.5 ? [[i + FIRST_LINE, Math.round(h * 100) / 100] as const] : [])),
    );
  });
  const rowOf = (i: number) => {
    const row =
      wrap && wrapped?.[i]
        ? wrapped[i]
        : layout
          ? { top: layout.top + i * layout.lineHeight, height: layout.lineHeight }
          : null;
    if (!row) return null;
    const top = Math.round(row.top);
    return { top, height: Math.round(row.top + row.height) - top, shift: row.top - top };
  };

  function lineAt(e: MouseEvent): number | null {
    if (!el || !layout) return null;
    const y = e.clientY - el.getBoundingClientRect().top;
    let i: number;
    if (wrap && wrapped) i = wrapped.findIndex((r) => y >= r.top && y < r.top + r.height);
    else i = Math.floor((y - layout.top) / layout.lineHeight);
    return i >= 0 && i < lines.length && lines[i].kind !== 'pad' ? i : null;
  }

  function move(e: MouseEvent) {
    const i = lineAt(e);
    if (i !== hover) hover = i;
    if (i !== null) onover?.(i);
  }

  function press(e: MouseEvent, i: number) {
    if (e.button !== 0) return;
    e.preventDefault();
    onpick?.(i, e.shiftKey);
  }

  const isPicked = (i: number) => !!picked && i >= picked[0] && i <= picked[1];
  const isMarked = (i: number) => !!marked && i >= marked[0] && i <= marked[1];
  const tints = $derived.by(() => {
    if (!layout) return [];
    const runs: {
      kind: string;
      commented: boolean;
      anchored: boolean;
      picked: boolean;
      other: boolean;
      top: number;
      bottom: number;
      end: number;
    }[] = [];
    lines.forEach((line, i) => {
      const row = rowOf(i);
      if (!row) return;
      const [kind, commented, picked, other] = [line.kind, isMarked(i), isPicked(i), !!others?.has(i)];
      const onThread = !!anchored?.has(i);
      if (kind === 'context' && !commented && !picked && !onThread) return;
      const last = runs.at(-1);
      if (
        last &&
        last.end === i - 1 &&
        last.kind === kind &&
        last.commented === commented &&
        last.anchored === onThread &&
        last.picked === picked &&
        last.other === other
      ) {
        last.bottom = Math.max(last.bottom, row.top + row.height);
        last.end = i;
      } else
        runs.push({
          kind,
          commented,
          anchored: onThread,
          picked,
          other,
          top: row.top,
          bottom: row.top + row.height,
          end: i,
        });
    });
    return runs;
  });
  const label = (l: CodeLine) =>
    numbers === 'both' ? [l.old ?? '', l.new ?? ''] : [(numbers === 'old' ? l.old : l.new) ?? ''];
  const starts = $derived(new Set(changes));
</script>

<!-- svelte-ignore a11y_no_static_element_interactions (the pointer over a line shows its +; the + is the button) -->
<div
  class="diff-code"
  class:wrap
  class:both={numbers === 'both'}
  class:pickable={!!onpick}
  class:annotating={!!annotate}
  bind:this={el}
  data-lines={lines.length}
  onmousemove={move}
  onmouseleave={() => (hover = null)}
>
  {#if layout}
    {#each tints as tint (tint.top)}
      <div
        class="diff-tint diff-{tint.kind}"
        class:commented={tint.commented}
        class:anchored={tint.anchored}
        class:picked={tint.picked}
        class:other={tint.other}
        style:top="{tint.top}px"
        style:height="{tint.bottom - tint.top}px"
      ></div>
    {/each}
    {#each lines as line, i (i)}
      {@const row = rowOf(i)!}
      <div
        class="diff-line diff-{line.kind}"
        class:picked={isPicked(i)}
        class:commented={isMarked(i)}
        class:other={others?.has(i)}
        data-row={keys[i]}
        data-at={line.kind === 'pad' ? undefined : line.at}
        data-change={starts.has(i) ? '' : undefined}
        style:top="{row.top}px"
        style:height="{row.height}px"
        style:--line-height="{layout.lineHeight}px"
        style:--number-shift="{row.shift}px"
      >
        {#if line.kind !== 'pad'}
          <button
            class="diff-number"
            tabindex="-1"
            aria-label="Line {line.new ?? line.old}"
            onmousedown={(e) => press(e, i)}
            >{#each label(line) as n, k (k)}<span>{n}</span>{/each}</button
          >
          {#if behind && showsBehind(i)}
            <LineMarks
              items={behind.items}
              line={line.new ?? 0}
              left="calc(var(--gutter) + var(--space-1))"
              top={wrap ? 'calc(var(--line-height) / 2)' : '50%'}
              onopen={(target) => annotate?.open(target)}
              onlist={(open) => (listing = open)}
            />
          {:else if asking?.index === i && hover === i}
            <span
              class="diff-asking"
              class:failed={asking.failed !== null}
              style:left="calc(var(--gutter) + var(--space-1))"
              style:top={wrap ? 'calc(var(--line-height) / 2)' : '50%'}
              role="status"
              title={asking.failed ?? undefined}
              aria-label={asking.failed === null
                ? `Reading what is behind line ${line.new}`
                : `What is behind line ${line.new} can't be read: ${asking.failed}`}
              >{asking.failed === null ? '…' : '!'}</span
            >
          {/if}
          {#if threadMarks && threadsAt?.has(i) && !isPicked(i)}
            <div class="diff-thread-marks" style:top={wrap ? 'calc(var(--line-height) / 2)' : '50%'}>
              {@render threadMarks(i)}
            </div>
          {:else if onpick && (hover === i || isPicked(i))}
            <LinePlus
              line={line.new ?? line.old ?? ''}
              held={isPicked(i)}
              left="calc(var(--gutter) + var(--marks) + var(--space-1))"
              top={wrap ? 'calc(var(--line-height) / 2)' : '50%'}
              onpress={(e) => press(e, i)}
            />
          {/if}
        {/if}
      </div>
    {/each}
  {/if}
  {#if blank}
    <!-- Nothing to highlight (a side of added or removed lines only: its padding rows, ATM-646): no CompMD page, whose
         opening and closing each restyle the whole page; the text as written, as a run waits for its turn below -->
    <div class="compmd" data-compmd="ready">
      <div class="compmd-page compmd-waiting"><pre><code>{source}</code></pre></div>
    </div>
  {:else}
    <!-- Plain until its turn: the page's runs are highlighted one at a time, nearest the view first (ATM-587) -->
    <CompMd {text} plain={source} onlines={wrap ? wrappedFrom : undefined} {lineHeights} />
  {/if}
</div>

<style>
  .diff-code {
    /* The diffs' zoom (ATM-978): the code's text size, and its gutter with it, so the numbers keep their room. The rows
       follow, as they are measured from the text drawn */
    --zoom: var(--diff-zoom, 1);
    --gutter: calc(var(--space-10) * var(--zoom));
    --plus: var(--space-8);
    /* The room for what is behind a line (ATM-1133): its three buttons, left of the +, with Annotations on */
    --marks: 0px;
    position: relative;
    padding-left: calc(var(--gutter) + var(--marks) + var(--plus));
    /* Nothing of a run is drawn past it (ATM-590): a scroll bar the system lays over the content (macOS's), or a row
       of its gutter, stays inside the run, off the fold row after it */
    overflow: clip;
    overflow-clip-margin: 2px;
    /* Never the pane's scroll anchor (ATM-655): a run's text is replaced when its turn to be highlighted comes, and
       WebKit, anchored on that text, scrolled the pane by the whole run's height (1,600 px after a comment box opened) */
    overflow-anchor: none;
  }
  .diff-code.both {
    --gutter: calc(var(--space-10) * 2 * var(--zoom));
  }
  .diff-code.annotating {
    --marks: calc(var(--space-10) * 3);
  }
  .diff-code :global(.compmd-page code),
  .diff-code :global(.compmd-plain) {
    font-size: calc(var(--text-sm) * var(--zoom));
  }
  .diff-code :global(.compmd-page pre) {
    margin: 0;
    white-space: pre;
    overflow-x: auto;
    background: transparent;
    /* Room under the last line for a scroll bar laid over the content (ATM-590), so it covers neither that line nor
       what comes after the run; a classic scroll bar takes its own room below it */
    padding-bottom: var(--space-4);
  }
  .diff-code :global(.compmd-page pre > code) {
    display: block;
  }
  /* A run's code frame (ATM-1025): the bar over its lines, without the box a code block has in a text, as the run fills
     its column edge to edge; the bar's line under it is the code's top */
  .diff-code :global(.compmd-page .compmd-code) {
    margin: 0;
    border: 0;
    border-radius: 0;
  }
  .diff-code :global(.compmd-code-bar) {
    background: transparent;
    border-bottom: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
  }
  .diff-code :global(.compmd-page .compmd-code > pre) {
    border-top: 0;
  }
  /* Wrapped (ATM-588): long lines break at the column's width, anywhere if they must; no sideways scroll */
  .diff-code.wrap :global(.compmd-page pre),
  .diff-code.wrap :global(.compmd-plain) {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    overflow-x: hidden;
  }
  /* The gutter, one strip down the run's left (the numbers' column and its line): drawn per row, its rows' edges
     showed as pale lines too */
  .diff-code::before {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: var(--gutter);
    border-right: 1px solid var(--border);
    background: color-mix(in srgb, var(--surface) 60%, transparent);
    pointer-events: none;
  }
  .diff-line,
  .diff-tint {
    position: absolute;
    left: 0;
    right: 0;
    pointer-events: none;
  }
  /* The tints: a box per run of lines tinted alike (the rows themselves draw none) */
  .diff-tint.diff-removed {
    background-color: color-mix(in srgb, var(--red) 16%, transparent);
  }
  .diff-tint.diff-added {
    background-color: color-mix(in srgb, var(--green) 16%, transparent);
  }
  .diff-tint.diff-changed {
    background-color: color-mix(in srgb, var(--yellow) 14%, transparent);
  }
  /* Another task's change, colored apart from the review's (ATM-1129): gray, whatever its kind */
  .diff-tint.other {
    background-color: color-mix(in srgb, var(--text-muted) 14%, transparent);
  }
  .diff-tint.diff-pad {
    background-image: repeating-linear-gradient(
      135deg,
      transparent 0 4px,
      color-mix(in srgb, var(--border) 40%, transparent) 4px 5px
    );
  }
  /* The lines of the chain selected */
  .diff-tint.commented {
    box-shadow: inset 3px 0 0 var(--yellow);
    background-image: linear-gradient(
      color-mix(in srgb, var(--yellow) 22%, transparent),
      color-mix(in srgb, var(--yellow) 22%, transparent)
    );
  }
  /* Lines a thread is on (ATM-1375): faintly, with the gutter's edge, as the rendered view marks them */
  .diff-tint.anchored {
    box-shadow: inset 2px 0 0 color-mix(in srgb, var(--yellow) 70%, transparent);
    background-image: linear-gradient(
      color-mix(in srgb, var(--yellow) 10%, transparent),
      color-mix(in srgb, var(--yellow) 10%, transparent)
    );
  }
  /* A thread's marks, in the +'s room beside the line numbers: no room of their own */
  .diff-thread-marks {
    position: absolute;
    left: calc(var(--gutter) + var(--marks) + var(--space-1));
    display: flex;
    translate: 0 -50%;
    z-index: 1;
  }
  /* Several threads on one line overlap, as stacked avatars, within the +'s room */
  .diff-thread-marks :global(.thread-mark + .thread-mark) {
    margin-left: calc(var(--space-6) * -1);
  }
  .diff-thread-marks :global(.thread-mark:hover) {
    z-index: 1;
  }
  .diff-tint.picked {
    box-shadow: inset 3px 0 0 var(--accent);
    background-color: color-mix(in srgb, var(--accent) 14%, transparent);
  }
  .diff-number {
    pointer-events: auto;
    display: flex;
    gap: var(--space-2);
    justify-content: flex-end;
    height: 100%;
    width: var(--gutter);
    padding: 0 var(--space-2) 0 0;
    border: none;
    background: none;
    color: var(--text-muted);
    font: inherit;
    font-family: var(--font-mono);
    font-size: calc(var(--text-xs) * var(--zoom));
    user-select: none;
    /* Its text centered in one line of the code, as the code's text is in its line (ATM-652): level with it, and on a
       wrapped line's first visual line, so Wrap moves no number */
    align-items: flex-start;
    line-height: var(--line-height);
  }
  .pickable .diff-number {
    cursor: pointer;
  }
  .diff-number span {
    min-width: var(--space-9);
    text-align: right;
    /* Where its line's text is, less a whole-pixel row edge's rounding (rowOf) */
    translate: 0 var(--number-shift, 0px);
  }
  .diff-number:hover,
  .picked .diff-number {
    color: var(--accent);
  }
  .diff-asking {
    position: absolute;
    translate: 0 -50%;
    padding: 0 var(--space-1);
    color: var(--text-muted);
    font-size: calc(var(--text-xs) * var(--zoom));
    pointer-events: auto;
  }
  .diff-asking.failed {
    color: var(--red);
    font-weight: 600;
  }
</style>
