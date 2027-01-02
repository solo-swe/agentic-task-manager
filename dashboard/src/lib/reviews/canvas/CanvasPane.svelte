<script lang="ts">
  import { untrack } from 'svelte';
  import type { ViewFile } from '$generated/api';
  import type { DocumentSource } from '../../documents/source';
  import type { DiffMode } from '../diff';
  import { drawPane, type PaneColors, type PaneFonts } from './pane-draw';
  import { paneItems, type PaneFile, type PaneLayout } from './pane-items';
  import { heightOf, type PaneMetrics } from './pane-metrics';
  import { PaneViewport } from './pane-viewport';

  let {
    files,
    sideOf,
    mode,
    wrap,
    onwant,
  }: {
    files: readonly ViewFile[];
    sideOf: (revision: string | null) => DocumentSource | null;
    mode: DiffMode;
    wrap: boolean;
    onwant?: (files: ViewFile[]) => void;
  } = $props();

  const LOAD_AT_ONCE = 6;
  const FONT_SIZE = 12;
  const LINE_HEIGHT = 20;
  const SCROLLBAR = 10;

  let host = $state<HTMLElement>();
  let canvas = $state<HTMLCanvasElement>();
  let size = $state({ width: 0, height: 0 });
  let charWidth = $state(0);
  let texts = $state.raw(new Map<string, string | null>());
  let thumb = $state({ top: 0, height: 0, shown: false });

  const layout = $derived<PaneLayout>(mode === 'final' ? 'final' : 'unified');
  const paneFiles = $derived<PaneFile[]>(
    files.map((f) => ({
      path: f.path,
      patch: f.binary ? null : f.patch,
      text: texts.get(f.path) ?? null,
      loaded: texts.has(f.path),
      changed: f.added + f.removed,
    })),
  );
  const metrics = $derived<PaneMetrics>({
    lineHeight: LINE_HEIGHT,
    charWidth: charWidth || FONT_SIZE * 0.6,
    headHeight: 36,
    foldHeight: 24,
    gapHeight: 16,
    gutterWidth: Math.round((charWidth || FONT_SIZE * 0.6) * 12 + 16),
    textWidth: Math.max(1, size.width - SCROLLBAR - Math.round((charWidth || FONT_SIZE * 0.6) * 12 + 16) - 8),
    wrap,
    tabSize: 4,
  });
  const items = $derived(paneItems(paneFiles, layout));
  const heights = $derived(items.map((item) => heightOf(item, metrics)));

  const viewport = new PaneViewport([], [], 0);

  function cssVar(name: string): string {
    return host ? getComputedStyle(host).getPropertyValue(name).trim() : '';
  }

  function fonts(): PaneFonts {
    return {
      code: `${FONT_SIZE}px ${cssVar('--font-mono') || 'monospace'}`,
      head: `600 13px ${cssVar('--font-sans') || 'sans-serif'}`,
    };
  }

  function colors(): PaneColors {
    return {
      bg: cssVar('--bg'),
      text: cssVar('--text'),
      muted: cssVar('--text-muted'),
      border: cssVar('--border'),
      surface: cssVar('--surface'),
      surface2: cssVar('--surface2'),
      added: cssVar('--green'),
      removed: cssVar('--red'),
      accent: cssVar('--accent'),
    };
  }

  let frame = 0;
  function schedule() {
    if (frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      draw();
    });
  }

  function draw() {
    const el = canvas;
    if (!el || !size.width || !size.height) return;
    const ratio = window.devicePixelRatio || 1;
    const [w, h] = [Math.round(size.width * ratio), Math.round(size.height * ratio)];
    if (el.width !== w || el.height !== h) [el.width, el.height] = [w, h];
    const ctx = el.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    const width = size.width - SCROLLBAR;
    drawPane(ctx, viewport.visible(), { width, height: size.height }, metrics, colors(), fonts(), {
      picked: new Set(),
    });
    const { above, total } = viewport.scrolled();
    const shown = total > size.height;
    const height = shown ? Math.max(24, (size.height * size.height) / total) : 0;
    const top = shown ? (above / (total - size.height)) * (size.height - height) : 0;
    thumb = { top, height, shown };
    host?.setAttribute('data-place', `${viewport.place.id} ${Math.round(viewport.place.top)}`);
  }

  $effect(() => {
    const el = host;
    if (!el) return;
    const observer = new ResizeObserver(([entry]) => {
      size = { width: entry.contentRect.width, height: entry.contentRect.height };
    });
    observer.observe(el);
    return () => observer.disconnect();
  });

  $effect(() => {
    const el = canvas;
    if (!el) return;
    const measure = () => {
      const ctx = el.getContext('2d');
      if (!ctx) return;
      ctx.font = fonts().code;
      charWidth = ctx.measureText('0'.repeat(100)).width / 100;
    };
    measure();
    void document.fonts?.ready.then(measure);
  });

  $effect(() => {
    viewport.resize(size.height);
    viewport.setItems(items, heights);
    schedule();
  });

  $effect(() => {
    const unasked = files.filter((f) => f.patch === null && !f.binary);
    if (unasked.length) untrack(() => onwant?.(unasked));
  });

  $effect(() => {
    const list = files;
    let stopped = false;
    void (async () => {
      const waiting = list.filter((f) => !untrack(() => texts).has(f.path) && f.patch !== null && !f.binary);
      for (let at = 0; at < waiting.length && !stopped; at += LOAD_AT_ONCE) {
        const batch = waiting.slice(at, at + LOAD_AT_ONCE);
        const loaded = await Promise.all(
          batch.map(async (f) => {
            const source = sideOf(f.after);
            if (!source) return [f.path, null] as const;
            const result = await source.load(f.path).catch(() => null);
            return [f.path, result && 'document' in result ? result.document.text : null] as const;
          }),
        );
        if (stopped) return;
        texts = new Map([...untrack(() => texts), ...loaded]);
      }
    })();
    return () => {
      stopped = true;
    };
  });

  function scroll(dy: number) {
    if (!dy) return;
    viewport.scrollBy(dy);
    schedule();
  }

  $effect(() => {
    const el = host;
    if (!el) return;
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      const unit = e.deltaMode === 1 ? LINE_HEIGHT : e.deltaMode === 2 ? size.height : 1;
      scroll(e.deltaY * unit);
    };
    el.addEventListener('wheel', wheel, { passive: false });
    return () => el.removeEventListener('wheel', wheel);
  });

  function onkeydown(e: KeyboardEvent) {
    const page = size.height * 0.9;
    const by: Record<string, number> = {
      ArrowDown: LINE_HEIGHT * 3,
      ArrowUp: -LINE_HEIGHT * 3,
      PageDown: page,
      PageUp: -page,
      ' ': e.shiftKey ? -page : page,
      End: viewport.total,
      Home: -viewport.total,
    };
    if (!(e.key in by)) return;
    e.preventDefault();
    scroll(by[e.key]);
  }

  let dragging: { y: number } | null = null;
  function thumbDown(e: PointerEvent) {
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    dragging = { y: e.clientY };
  }
  function thumbMove(e: PointerEvent) {
    if (!dragging) return;
    const dy = e.clientY - dragging.y;
    dragging = { y: e.clientY };
    const { total } = viewport.scrolled();
    const travel = size.height - thumb.height;
    if (travel > 0) scroll((dy * (total - size.height)) / travel);
  }
  function thumbUp() {
    dragging = null;
  }
  function trackDown(e: PointerEvent) {
    if (e.target !== e.currentTarget) return;
    const y = e.clientY - (e.currentTarget as HTMLElement).getBoundingClientRect().top;
    scroll(y < thumb.top ? -size.height * 0.9 : size.height * 0.9);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (the pane scrolls with the
     keys, as a scrolled pane does) -->
<div class="canvas-pane" bind:this={host} tabindex="0" role="region" aria-label="Diffs" {onkeydown}>
  <canvas bind:this={canvas} style:width="{size.width}px" style:height="{size.height}px"></canvas>
  {#if thumb.shown}
    <div class="canvas-track" role="presentation" onpointerdown={trackDown}>
      <div
        class="canvas-thumb"
        role="presentation"
        style:top="{thumb.top}px"
        style:height="{thumb.height}px"
        onpointerdown={thumbDown}
        onpointermove={thumbMove}
        onpointerup={thumbUp}
        onpointercancel={thumbUp}
      ></div>
    </div>
  {/if}
</div>

<style>
  .canvas-pane {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
    outline: none;
    background: var(--bg);
  }
  canvas {
    position: absolute;
    inset: 0;
    display: block;
  }
  .canvas-track {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    width: var(--space-5);
  }
  .canvas-thumb {
    position: absolute;
    left: var(--space-1);
    right: var(--space-1);
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--text-muted) 45%, transparent);
  }
</style>
