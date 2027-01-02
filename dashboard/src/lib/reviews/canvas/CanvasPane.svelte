<script lang="ts">
  import { tick, untrack } from 'svelte';
  import type { ProjectDocument, Side, ViewFile } from '$generated/api';
  import type { DocumentSource } from '../../documents/source';
  import { fenced, foldKey, type DiffMode } from '../diff';
  import { isStop, itemLabel, rowsText, scrollToSee, stepStop } from './pane-access';
  import { runsOfLines, type ColorRun } from './pane-colors';
  import { drawPane, stickyHead, type PaneColors, type PaneFonts } from './pane-draw';
  import {
    columnRows,
    flatRows,
    paneItems,
    placesOf,
    type PaneBlock,
    type PaneFile,
    type PaneItem,
    type PaneLayout,
    type RowItem,
  } from './pane-items';
  import { completeRequest, loadCompmd, processText, topBlocks } from '../../compmd';
  import CompMd from '../../documents/CompMd.svelte';
  import { heightOf, measuredWidths, sideMetrics, sideX, type PaneMetrics } from './pane-metrics';
  import { flingStep, releaseSpeed } from './pane-fling';
  import { findMatches } from './pane-find';
  import { pickAt, pickedRows, reach, selectionOf, type PanePick } from './pane-pick';
  import {
    offsetAt,
    pointNear,
    rangeSpans,
    selectedSpans,
    selectedText,
    type TextPoint,
    type TextSelection,
  } from './pane-select';
  import { PaneViewport, type PlacedItem } from './pane-viewport';
  import type { Chain, LineSelection } from '../types';
  import { hasItems, lineItems, type FileAnnotator, type LineItems } from '../annotations';
  import LineMarks from '../LineMarks.svelte';
  import ThreadMark from '../ThreadMark.svelte';
  import ReviewImage, { isImage } from '../ReviewImage.svelte';
  import { jumpTargets, nextTarget, type JumpKind } from './pane-jump';
  import { chainRows, foldsOverThreads, threadPlaces } from './pane-threads';

  let {
    files,
    sideOf,
    mode,
    wrap,
    view = 'source',
    onwant,
    onstart,
    onat,
    onfound,
    chainsOf,
    you = '',
    onthread,
    annotators = null,
    zoom = 100,
    imageAt,
  }: {
    zoom?: number;
    imageAt?: (revision: string, path: string) => string;
    chainsOf?: (file: ViewFile) => Chain[];
    you?: string;
    onthread?: (chain: Chain) => void;
    annotators?: ReadonlyMap<string, FileAnnotator> | null;
    files: readonly ViewFile[];
    sideOf: (revision: string | null) => DocumentSource | null;
    mode: DiffMode;
    wrap: boolean;
    view?: 'source' | 'rendered';
    onwant?: (files: ViewFile[]) => void;
    onstart?: (path: string, at: LineSelection | null) => void;
    onat?: (path: string) => void;
    onfound?: (count: number, at: number) => void;
  } = $props();

  /** Find `query` in the review: its matches marked, the first from the pane's top shown */
  export function find(query: string) {
    findQuery = query;
    const top = viewport.at(0);
    const from = top ? items.indexOf(top.item) : 0;
    const first = matches.findIndex((m) => (indexOf.get(place(m.id)) ?? -1) >= from);
    foundAt = matches.length ? Math.max(0, first) : -1;
    showMatch(foundAt);
  }

  /** The next match (`by` 1) or the one before (-1), round the ends */
  export function step(by: 1 | -1) {
    if (!matches.length) return;
    foundAt = (foundAt + by + matches.length) % matches.length;
    showMatch(foundAt);
  }

  /** The next change or thread below the last one reached, or below the pane's top; the one before it going `back` */
  export function jump(back: boolean, kind: JumpKind) {
    const threaded = new Set([...threads.starts.keys()].map(place));
    const withThreads = new Set([...chainsByPath].flatMap(([path, list]) => (list.length ? [path] : [])));
    const targets = jumpTargets(items, kind, threaded, withThreads);
    const reached = jumped === null ? undefined : indexOf.get(jumped);
    const top = viewport.at(metrics.headHeight);
    const from = reached ?? (top ? (indexOf.get(top.item.id) ?? 0) : 0);
    const to = nextTarget(indexOf, targets, from, back, reached === undefined);
    if (to) landOn(to, back, kind);
  }

  function landOn(id: string, back: boolean, kind: JumpKind) {
    const at = indexOf.get(id);
    if (at === undefined) return;
    const item = items[at];
    jumped = id;
    if (item.kind === 'pending') {
      jumpInto = { path: item.path, back, kind };
      return showFile(item.path);
    }
    viewport.setItems(items, heights);
    viewport.show(id, Math.max(metrics.headHeight, (size.height - heights[at]) / 2));
    schedule();
    const chain = kind === 'comment' ? flatRows([item]).flatMap((line) => threads.starts.get(line.id) ?? [])[0] : null;
    if (chain) {
      keptChain = chain.id;
      onthread?.(chain);
    }
  }

  export function endFind() {
    findQuery = '';
    foundAt = -1;
    chasing = null;
  }

  /** The file's head shown `at` below the pane's top */
  export function showFile(path: string, at = 0) {
    viewport.show(`${path}#head`, at);
    schedule();
  }

  const LOAD_AT_ONCE = 6;
  const textKey = (f: ViewFile) => `${f.after ?? ''}:${f.path}`;
  const FONT_SIZE = 12;
  const LINE_HEIGHT = 20;
  const SCROLLBAR = 10;
  const scale = $derived(zoom / 100);
  const fontSize = $derived(FONT_SIZE * scale);
  const lineHeight = $derived(Math.round(LINE_HEIGHT * scale));

  let host = $state<HTMLElement>();
  let canvas = $state<HTMLCanvasElement>();
  let size = $state({ width: 0, height: 0 });
  let charWidth = $state(0);
  let widthOf = $state.raw((cluster: string) => [...cluster].length * (charWidth || FONT_SIZE * 0.6));
  let texts = $state.raw(new Map<string, string | null>());
  let docs = $state.raw(new Map<string, ProjectDocument>());
  let colored = $state.raw(new Map<string, { now: ColorRun[][]; was: ColorRun[][] }>());
  let thumb = $state({ top: 0, height: 0, shown: false });
  let pick = $state.raw<PanePick | null>(null);
  let selection = $state.raw<TextSelection | null>(null);
  let open = $state.raw<ReadonlyMap<string, ReadonlySet<number>>>(new Map());
  let hovered = $state.raw<string | null>(null);
  let plus = $state.raw<{ id: string; top: number; height: number; left: number } | null>(null);
  let blockLists = $state.raw(new Map<string, readonly PaneBlock[]>());
  let measured = $state.raw(new Map<string, number>());
  let shownBlocks = $state.raw<
    { item: Extract<PaneItem, { kind: 'block' | 'binary' }>; top: number; file: ViewFile }[]
  >([]);
  let blockClip = $state(0);

  const MARKDOWN = /\.(md|markdown)$/i;
  const rendersAsBlocks = (f: ViewFile) => view === 'rendered' && MARKDOWN.test(f.path) && !f.binary;
  const layout = $derived<PaneLayout>(mode === 'final' ? 'final' : mode === 'split' ? 'split' : 'unified');
  const paneFiles = $derived<PaneFile[]>(
    files.map((f) => {
      const key = textKey(f);
      const blocks = rendersAsBlocks(f) ? (blockLists.get(key) ?? null) : null;
      return {
        path: f.path,
        patch: f.binary ? null : f.patch,
        text: texts.get(key) ?? null,
        loaded: texts.has(key) && (!rendersAsBlocks(f) || blocks !== null),
        changed: f.added + f.removed,
        blocks,
        binary: f.binary ? (imageAt && isImage(f.path) && (f.before || f.after) ? 'image' : 'other') : undefined,
      };
    }),
  );
  const MARKS_ROOM = 96;
  const marksWidth = $derived(annotators ? MARKS_ROOM : 0);
  const gutterWidth = $derived(Math.round((charWidth || fontSize * 0.6) * 12 + 16) + marksWidth);
  const metrics = $derived<PaneMetrics>({
    lineHeight,
    charWidth: charWidth || fontSize * 0.6,
    headHeight: 36,
    foldHeight: 24,
    gapHeight: 16,
    gutterWidth,
    marksWidth,
    textWidth: Math.max(1, size.width - SCROLLBAR - gutterWidth - 8),
    wrap,
    tabSize: 4,
    widthOf,
  });
  const items = $derived(paneItems(paneFiles, layout, open));
  const heights = $derived(items.map((item) => measured.get(item.id) ?? heightOf(item, metrics)));
  const fileOf = $derived(new Map(files.map((f) => [f.path, f])));
  const rows = $derived(flatRows(items));
  const rowAt = $derived(new Map(rows.map((item, i) => [item.id, i])));
  const placeOf = $derived(placesOf(items));
  const oldRows = $derived(columnRows(items, 'old'));
  const newRows = $derived(columnRows(items, 'new'));
  const lineOf = (id: string | undefined) => {
    const at = id === undefined ? undefined : rowAt.get(id);
    return at === undefined ? null : rows[at];
  };
  const listFor = (id: string | undefined): readonly PaneItem[] => {
    const line = lineOf(id);
    const column = line?.kind === 'row' ? line.column : undefined;
    return column === 'old' ? oldRows : column === 'new' ? newRows : rows;
  };
  const place = (id: string) => placeOf.get(id) ?? id;
  const metricsOf = (row: RowItem) => (row.column ? sideMetrics(metrics) : metrics);

  const chainsByPath = $derived(new Map(files.map((f) => [f.path, chainsOf?.(f) ?? []])));
  const threads = $derived(threadPlaces(rows, chainsByPath));
  let jumped = $state<string | null>(null);
  let jumpInto = $state.raw<{ path: string; back: boolean; kind: JumpKind } | null>(null);
  $effect(() => {
    const into = jumpInto;
    if (!into || items.some((i) => i.path === into.path && i.kind === 'pending')) return;
    jumpInto = null;
    untrack(() => {
      const threaded = new Set([...threads.starts.keys()].map(place));
      const inFile = jumpTargets(items, into.kind, threaded, new Set()).filter(
        (id) => items[indexOf.get(id) ?? -1]?.path === into.path,
      );
      const to = into.back ? inFile.at(-1) : inFile[0];
      if (to) landOn(to, into.back, into.kind);
    });
  });
  let pointedChain = $state<string | null>(null);
  let keptChain = $state<string | null>(null);
  const shownChain = $derived.by(() => {
    const id = pointedChain ?? keptChain;
    return id === null ? null : ([...chainsByPath.values()].flat().find((c) => c.id === id) ?? null);
  });
  const markedRows = $derived(chainRows(rows, shownChain));
  let threadMarks = $state.raw<readonly { id: string; top: number; left: number; chains: readonly Chain[] }[]>([]);

  $effect.pre(() => {
    const more = foldsOverThreads(rows, chainsByPath);
    if (!more.size) return;
    untrack(() => {
      open = new Map([
        ...open,
        ...[...more].map(([path, keys]) => [path, new Set([...(open.get(path) ?? []), ...keys])] as const),
      ]);
    });
  });

  const ANNOTATE_AFTER_MS = 200;
  let behind = $state.raw<{ id: string; line: number; items: LineItems } | null>(null);
  let behindTop = $state<number | null>(null);
  let listing = $state(false);
  $effect(() => {
    const id = hovered;
    if (id === null || !annotators) return;
    const item = lineOf(id);
    const annotator = item ? annotators.get(item.path) : undefined;
    const line = item?.kind === 'row' ? item.row.new : null;
    if (!annotator || line === null || untrack(() => behind)?.id === id) return;
    const timer = setTimeout(async () => {
      const annotations = await annotator.load(line);
      if (hovered !== id) return;
      const found = annotations ? lineItems(annotations, line) : null;
      behind = found && hasItems(found) ? { id, line, items: found } : null;
    }, ANNOTATE_AFTER_MS);
    return () => clearTimeout(timer);
  });
  $effect(() => {
    if (!annotators) behind = null;
  });
  const showsBehind = $derived(!!behind && behindTop !== null && (hovered === behind.id || listing));

  let drawnPaths = $state.raw<readonly string[]>([]);
  let coloring = $state.raw<{ file: ViewFile; key: string; now: string; was: string | null } | null>(null);
  let took: { now?: ColorRun[][]; was?: ColorRun[][] } = {};
  const removedOf = $derived.by(() => {
    const at: Record<string, { index: number; path: string }> = {};
    const count: Record<string, number> = {};
    for (const item of rows)
      if (item.kind === 'row' && item.row.kind === 'removed')
        at[item.id] = { index: (count[item.path] = (count[item.path] ?? -1) + 1), path: item.path };
    return at;
  });

  const STILL_MS = 200;
  let scrolling = $state(false);
  let stillTimer = 0;
  function scrolled() {
    scrolling = true;
    clearTimeout(stillTimer);
    stillTimer = window.setTimeout(() => (scrolling = false), STILL_MS);
  }

  $effect(() => {
    if (coloring || scrolling) return;
    const next = files.find((f) => {
      const key = textKey(f);
      return drawnPaths.includes(f.path) && !colored.has(key) && docs.get(key)?.kind === 'code' && !f.binary;
    });
    if (!next) return;
    const key = textKey(next);
    const doc = docs.get(key)!;
    const removed = rows.flatMap((i) =>
      i.path === next.path && i.kind === 'row' && i.row.kind === 'removed' ? [i.row.text] : [],
    );
    took = removed.length ? {} : { was: [] };
    const lines = (doc.text ?? '').replace(/\n$/, '').split('\n');
    coloring = {
      file: next,
      key,
      now: fenced(lines, doc.language),
      was: removed.length ? fenced(removed, doc.language) : null,
    };
    const giveUp = setTimeout(() => finishColoring(key, true), 3000);
    return () => clearTimeout(giveUp);
  });

  function codeRuns(host: HTMLElement): ColorRun[][] {
    const code = host.querySelector('pre code');
    if (!code) return [];
    const computed = new WeakMap<Element, string>();
    const colorOf = (el: Element): string => {
      let color = computed.get(el);
      if (color === undefined) computed.set(el, (color = getComputedStyle(el).color));
      return color;
    };
    const piecesOf = (root: Element) => {
      const pieces: { text: string; color: string }[] = [];
      const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
      for (let node = walk.nextNode(); node; node = walk.nextNode())
        pieces.push({ text: node.textContent ?? '', color: colorOf(node.parentElement ?? root) });
      return pieces;
    };
    const lines = [...code.querySelectorAll(':scope > .compmd-line')];
    return lines.length
      ? lines.map((line) => runsOfLines(piecesOf(line).map((p) => ({ ...p, text: p.text.replace(/\n/g, '') })))[0])
      : runsOfLines(piecesOf(code));
  }

  function tookColors(which: 'now' | 'was', host: HTMLElement) {
    const job = coloring;
    if (!job) return;
    const colorful = (runs: ColorRun[][]) => new Set(runs.flat().map((r) => r.color)).size > 1;
    const take = (runs: ColorRun[][]) => {
      if (coloring !== job) return;
      took = { ...took, [which]: runs };
      if (took.now && took.was) finishColoring(job.key, false);
    };
    const first = codeRuns(host);
    if (colorful(first)) return take(first);
    let checking = 0;
    const watch = new MutationObserver(() => {
      checking ||= requestAnimationFrame(() => {
        checking = 0;
        const runs = codeRuns(host);
        if (!colorful(runs)) return;
        watch.disconnect();
        clearTimeout(enough);
        take(runs);
      });
    });
    watch.observe(host, { subtree: true, childList: true, attributes: true, characterData: true });
    const enough = setTimeout(() => {
      watch.disconnect();
      take(codeRuns(host));
    }, 1500);
  }

  function finishColoring(key: string, gaveUp: boolean) {
    if (coloring?.key !== key) return;
    const runs = gaveUp ? { now: [], was: [] } : { now: took.now ?? [], was: took.was ?? [] };
    colored = new Map([...colored, [key, runs]]);
    coloring = null;
  }

  function colorsOf(row: Extract<PaneItem, { kind: 'row' }>): ColorRun[] | null {
    const file = fileOf.get(row.path);
    const runs = file ? colored.get(textKey(file)) : undefined;
    if (!runs || (!runs.now.length && !runs.was.length)) return null;
    if (row.row.kind === 'removed') return runs.was[removedOf[row.id]?.index ?? -1] ?? null;
    const line = row.row.new ?? (row.row.kind === 'context' ? (row.twin ?? null) : null);
    return line === null ? null : (runs.now[line - 1] ?? null);
  }

  function measureBlock(id: string, height: number) {
    if (height > 0 && measured.get(id) !== height) measured = new Map([...measured, [id, height]]);
  }

  $effect(() => {
    const wanted = files.filter((f) => rendersAsBlocks(f) && texts.has(textKey(f)) && !blockLists.has(textKey(f)));
    if (!wanted.length) return;
    let gone = false;
    void loadCompmd().then(async (compmd) => {
      const found = await Promise.all(
        wanted.map(async (f) => {
          const text = untrack(() => texts).get(textKey(f)) ?? '';
          const request = await completeRequest(compmd, text, { path: f.path, readText: readerOf(f) }).catch(
            () => null,
          );
          const blocks = request
            ? topBlocks(processText(compmd, text, undefined, f.path, {}, false, request).tree)
            : [];
          return [textKey(f), blocks] as const;
        }),
      );
      if (!gone) blockLists = new Map([...untrack(() => blockLists), ...found]);
    });
    return () => {
      gone = true;
    };
  });

  const readers = $derived(new Map(files.map((f) => [f.path, readerOf(f)])));
  const images = $derived(
    new Map(
      files.map((f) => {
        const source = sideOf(f.after);
        return [f.path, source ? (path: string) => source.imageUrl(path) : undefined];
      }),
    ),
  );

  function readerOf(f: ViewFile) {
    return async (path: string) => {
      const result = await sideOf(f.after)
        ?.load(path)
        .catch(() => null);
      return result && 'document' in result ? result.document.text : null;
    };
  }
  const pending = $derived(items.filter((item) => item.kind === 'pending').length);
  let findQuery = $state('');
  let foundAt = $state(-1);
  let chasing = $state.raw<{ path: string; line: number } | null>(null);
  const matches = $derived(findQuery ? findMatches(rows, paneFiles, findQuery) : []);
  const foundOn = $derived.by(() => {
    const on: Record<string, { from: number; to: number; index: number }[]> = {};
    matches.forEach((m, index) => (on[m.id] ??= []).push({ from: m.from, to: m.to, index }));
    return on;
  });

  function showMatch(index: number) {
    const m = matches[index];
    if (!m) return;
    const item = lineOf(m.id);
    if (item?.kind === 'fold') {
      open = new Map([...open, [item.path, new Set([...(open.get(item.path) ?? []), foldKey(item.fold)])]]);
      viewport.setItems(items, heights);
      return showLine(m.path, m.line, m.from);
    }
    if (item?.kind === 'pending') {
      chasing = { path: m.path, line: m.line };
      return showFile(m.path);
    }
    const top = viewport.topOf(place(m.id));
    if (top === null || top < metrics.headHeight + 12 || top > size.height - 2 * lineHeight)
      viewport.show(place(m.id), size.height / 3);
    schedule();
  }

  function showLine(path: string, line: number, from = 0) {
    const index = matches.findIndex((m) => m.path === path && m.line === line && m.from >= from);
    if (index >= 0) foundAt = index;
    const id = matches[index]?.id;
    viewport.setItems(items, heights);
    if (id) viewport.show(place(id), size.height / 3);
    schedule();
  }

  $effect(() => {
    const target = chasing;
    if (!target || !rows.some((i) => i.path === target.path && i.kind === 'row')) return;
    chasing = null;
    untrack(() => showLine(target.path, target.line));
  });

  $effect(() => {
    onfound?.(matches.length, foundAt);
  });

  const picked = $derived(pickedRows(listFor(pick?.anchor), pick));
  const lines = $derived(selectionOf(picked));
  const pickedIds = $derived(new Set(picked.map((row) => row.id)));

  const indexOf = $derived(new Map(items.map((item, i) => [item.id, i])));
  const stops = $derived(rows.filter(isStop));
  const stopAt = $derived(new Map(stops.map((item, i) => [item.id, i])));
  let cursor = $state.raw<string | null>(null);
  let cursorShown = $state(false);
  let shownStops = $state.raw<readonly PaneItem[]>([]);
  const mirrored = $derived.by(() => {
    const at = cursor === null ? undefined : rowAt.get(cursor);
    if (at === undefined || shownStops.some((item) => item.id === cursor)) return shownStops;
    const after = shownStops.findIndex((item) => (rowAt.get(item.id) ?? 0) > at);
    const list = [...shownStops];
    list.splice(after < 0 ? list.length : after, 0, rows[at]);
    return list;
  });
  const tabStop = $derived(cursor !== null && rowAt.has(cursor) ? cursor : (mirrored[0]?.id ?? null));

  const viewport = new PaneViewport([], [], 0);

  function cssVar(name: string): string {
    return host ? getComputedStyle(host).getPropertyValue(name).trim() : '';
  }

  function fonts(): PaneFonts {
    return {
      code: `${fontSize}px ${cssVar('--font-mono') || 'monospace'}`,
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
      found: cssVar('--yellow'),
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
    drawn = viewport.visible();
    placeBlocks();
    notePaths();
    drawPane(ctx, drawn, { width, height: size.height }, metrics, colors(), fonts(), {
      picked: pickedIds,
      cursor: cursorShown ? cursor : null,
      current: jumped,
      anchored: threads.anchored,
      marked: markedRows,
      selected: (row) => selectedSpans(listFor(selection?.anchor.id), selection, row, metricsOf(row)),
      found: (row) =>
        (foundOn[row.id] ?? []).flatMap((m) =>
          rangeSpans(row.row.text, m.from, m.to, metricsOf(row)).map((span) => ({
            span,
            current: m.index === foundAt,
          })),
        ),
      colors: colorsOf,
    });
    const { above, total } = viewport.scrolled();
    const shown = total > size.height;
    const height = shown ? Math.max(24, (size.height * size.height) / total) : 0;
    const top = shown ? (above / (total - size.height)) * (size.height - height) : 0;
    thumb = { top, height, shown };
    placePlus();
    placeThreadMarks();
    const path = viewport.at(0)?.item.path;
    if (path && path !== reported) {
      reported = path;
      onat?.(path);
    }
    host?.setAttribute('data-place', `${viewport.place.id} ${Math.round(viewport.place.top)}`);
    host?.setAttribute('data-above', String(Math.round(above)));
    host?.setAttribute('data-pending', String(pending));
    host?.setAttribute('data-gutter', String(metrics.gutterWidth));
    host?.setAttribute('data-colored', String(colored.size));
    host?.setAttribute('data-current', jumped ?? '');
    const middle = viewport.at(size.height / 2);
    if (middle) host?.setAttribute('data-middle', `${middle.item.id} ${Math.round(middle.top)}`);
  }
  let reported: string | null = null;

  function notePaths() {
    const paths = [...new Set(drawn.map((p) => p.item.path))];
    if (paths.length !== drawnPaths.length || paths.some((p, i) => p !== drawnPaths[i])) drawnPaths = paths;
    const seen = flatRows(drawn.map((p) => p.item)).filter(isStop);
    if (seen.length !== shownStops.length || seen.some((item, i) => item !== shownStops[i])) shownStops = seen;
  }

  function placeBlocks() {
    const sticky = stickyHead(drawn, metrics);
    blockClip = sticky ? Math.max(0, sticky.top + metrics.headHeight) : 0;
    const next = drawn.flatMap((p) => {
      const file = fileOf.get(p.item.path);
      const laid = p.item.kind === 'block' || (p.item.kind === 'binary' && p.item.image);
      return laid && file && (p.item.kind === 'block' || p.item.kind === 'binary')
        ? [{ item: p.item, top: p.top, file }]
        : [];
    });
    const same =
      next.length === shownBlocks.length &&
      next.every((b, i) => b.item === shownBlocks[i].item && b.top === shownBlocks[i].top);
    if (!same) shownBlocks = next;
  }
  let drawn: PlacedItem[] = [];

  function seenAt(y: number): PlacedItem | null {
    const head = stickyHead(drawn, metrics);
    if (head && y < head.top + metrics.headHeight) return null;
    return drawn.find((p) => y >= p.top && y < p.top + p.height) ?? viewport.at(y);
  }

  function placeThreadMarks() {
    const sticky = stickyHead(drawn, metrics);
    const below = sticky ? sticky.top + metrics.headHeight : 0;
    const next = drawn.flatMap((p) =>
      flatRows([p.item]).flatMap((line) => {
        const chains = threads.starts.get(line.id);
        const left = leftOf(line.id);
        return chains && !pickedIds.has(line.id) && p.top + lineHeight / 2 > below
          ? [{ id: line.id, top: p.top + lineHeight / 2, left, chains }]
          : [];
      }),
    );
    const same =
      next.length === threadMarks.length &&
      next.every(
        (m, i) =>
          m.id === threadMarks[i].id &&
          m.top === threadMarks[i].top &&
          m.left === threadMarks[i].left &&
          m.chains === threadMarks[i].chains,
      );
    if (!same) threadMarks = next;
    const top = behind ? viewport.topOf(place(behind.id)) : null;
    behindTop = top === null ? null : top + lineHeight / 2;
  }

  function leftOf(id: string): number {
    const line = lineOf(id);
    return line?.kind === 'row' && line.column ? sideX(metrics, line.column) : 0;
  }

  function placePlus() {
    plus = null;
    const id = pressing ? null : (picked.at(-1)?.id ?? hovered);
    if (!id || (threads.starts.has(id) && !pickedIds.has(id))) return;
    const top = viewport.topOf(place(id));
    const height = heights[indexOf.get(place(id)) ?? -1];
    if (top !== null && top + height > 0 && top < size.height) plus = { id, top, height, left: leftOf(id) };
  }

  $effect(() => {
    void picked;
    void hovered;
    void selection;
    void foundOn;
    void foundAt;
    void colored;
    void cursor;
    void cursorShown;
    void jumped;
    void threads;
    void markedRows;
    void behind;
    schedule();
  });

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
    if (!canvas) return;
    const measure = () => {
      const ctx = document.createElement('canvas').getContext('2d');
      if (!ctx) return;
      ctx.font = fonts().code;
      charWidth = ctx.measureText('0'.repeat(100)).width / 100;
      widthOf = measuredWidths((cluster) => ctx.measureText(cluster).width);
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
      const waiting = list.filter((f) => !untrack(() => texts).has(textKey(f)) && f.patch !== null && !f.binary);
      for (let at = 0; at < waiting.length && !stopped; at += LOAD_AT_ONCE) {
        const batch = waiting.slice(at, at + LOAD_AT_ONCE);
        const loaded = await Promise.all(
          batch.map(async (f) => {
            const source = sideOf(f.after);
            const result = source ? await source.load(f.path).catch(() => null) : null;
            const doc = result && 'document' in result ? result.document : null;
            return { key: textKey(f), text: doc?.text ?? null, doc };
          }),
        );
        if (stopped) return;
        texts = new Map([...untrack(() => texts), ...loaded.map((l) => [l.key, l.text] as const)]);
        docs = new Map([...untrack(() => docs), ...loaded.flatMap((l) => (l.doc ? [[l.key, l.doc] as const] : []))]);
      }
    })();
    return () => {
      stopped = true;
    };
  });

  function scroll(dy: number) {
    if (!dy) return;
    viewport.scrollBy(dy);
    scrolled();
    schedule();
  }

  $effect(() => {
    const el = host;
    if (!el) return;
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      stopFling();
      const unit = e.deltaMode === 1 ? lineHeight : e.deltaMode === 2 ? size.height : 1;
      scroll(e.deltaY * unit);
    };
    el.addEventListener('wheel', wheel, { passive: false });
    return () => el.removeEventListener('wheel', wheel);
  });

  function moveCursor(id: string | null) {
    if (id === null) return;
    cursor = id;
    const at = indexOf.get(place(id));
    const top = viewport.topOf(place(id));
    if (at === undefined || top === null) return;
    const covered = items[at].kind === 'head' ? 0 : metrics.headHeight;
    stopFling();
    scroll(scrollToSee(top, heights[at], size.height, covered));
    void tick().then(() =>
      host?.querySelector<HTMLElement>(`[data-line="${CSS.escape(id)}"]`)?.focus({ preventScroll: true }),
    );
  }

  function lineKey(e: KeyboardEvent): boolean {
    const at = cursor === null ? undefined : rowAt.get(cursor);
    if (at === undefined) return false;
    const item = rows[at];
    const list = listFor(item.id);
    const page = Math.max(1, Math.floor((size.height * 0.9) / lineHeight));
    const by: Record<string, number> = {
      ArrowDown: 1,
      ArrowUp: -1,
      PageDown: page,
      PageUp: -page,
      End: list.length,
      Home: -list.length,
    };
    if (e.key in by) {
      const next = stepStop(list, item.id, by[e.key]);
      const base = e.shiftKey ? (pick?.path === item.path ? pick : pickAt(item)) : null;
      moveCursor(next);
      if (base && next) pick = reach(listFor(base.anchor), base, next);
      return true;
    }
    if (e.key === 'Enter' && item.kind === 'fold') {
      openFold(item);
      void tick().then(() => moveCursor(rows[at]?.id ?? null));
      return true;
    }
    if (e.key === 'Enter' && item.kind === 'row') {
      const lines = pickedIds.has(item.id) ? picked : pickedRows(list, pickAt(item));
      onstart?.(item.path, selectionOf(lines));
      return true;
    }
    if (e.key === ' ' && item.kind === 'row') {
      const alone = pick?.anchor === item.id && pick.focus === item.id;
      pick = alone ? null : pickAt(item);
      return true;
    }
    if (e.key === 'Escape') {
      if (selection) selection = null;
      else if (pick) pick = null;
      else host?.focus({ preventScroll: true });
      return true;
    }
    return false;
  }

  function onkeydown(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest('.canvas-lines') && lineKey(e)) {
      e.preventDefault();
      return;
    }
    const page = size.height * 0.9;
    const by: Record<string, number> = {
      ArrowDown: lineHeight * 3,
      ArrowUp: -lineHeight * 3,
      PageDown: page,
      PageUp: -page,
      ' ': e.shiftKey ? -page : page,
      End: viewport.total,
      Home: -viewport.total,
    };
    if (e.key === 'Escape' && selection) {
      selection = null;
      return;
    }
    if (!(e.key in by)) return;
    e.preventDefault();
    stopFling();
    scroll(by[e.key]);
  }

  function oncopy(e: ClipboardEvent) {
    const text = selectedText(listFor(selection?.anchor.id), selection) || rowsText(picked);
    if (!text || !e.clipboardData) return;
    e.clipboardData.setData('text/plain', text);
    e.preventDefault();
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

  let pressing: 'lines' | 'text' | null = null;
  let pointerY = 0;
  let pointerX = 0;
  let edgeFrame = 0;

  function paneY(e: PointerEvent): number {
    return e.clientY - (canvas?.getBoundingClientRect().top ?? 0);
  }

  function paneX(e: PointerEvent): number {
    return e.clientX - (canvas?.getBoundingClientRect().left ?? 0);
  }

  const columnAt = (x: number): Side => (x >= sideX(metrics, 'new') ? 'new' : 'old');

  /** The line of `item` at `x`: in a split row, its column's line (or the column given), when that side has one */
  function lineIn(item: PaneItem, x: number, column?: Side): PaneItem | null {
    return item.kind === 'pair' ? item[column ?? columnAt(x)] : item;
  }

  const textLeft = (line: RowItem) =>
    line.column ? sideX(metrics, line.column) + sideMetrics(metrics).gutterWidth : metrics.gutterWidth;

  const columnOfLine = (id: string | undefined) => {
    const line = lineOf(id);
    return line?.kind === 'row' ? line.column : undefined;
  };

  function pointAt(x: number, at: PlacedItem, y: number, column?: Side): TextPoint | null {
    const line = lineIn(at.item, x, column);
    if (!line) return null;
    if (line.kind !== 'row') {
      const list = listFor(selection?.anchor.id);
      return pointNear(list, list.indexOf(line));
    }
    return { id: line.id, offset: offsetAt(line.row.text, x - textLeft(line), y - at.top, metricsOf(line)) };
  }

  function reachTo(y: number) {
    const clamped = Math.min(Math.max(y, 0), size.height - 1);
    const at = viewport.at(clamped);
    if (!at) return;
    if (pressing === 'lines' && pick) {
      const line = lineIn(at.item, pointerX, columnOfLine(pick.anchor));
      if (line) pick = reach(listFor(pick.anchor), pick, line.id);
    }
    const column = columnOfLine(selection?.anchor.id);
    const focus = pressing === 'text' && selection ? pointAt(pointerX, at, clamped, column) : null;
    if (focus && selection) selection = { ...selection, focus };
  }

  function edgeScroll() {
    edgeFrame = 0;
    if (!pressing) return;
    const over = pointerY < 0 ? pointerY : pointerY > size.height ? pointerY - size.height : 0;
    if (!over) return;
    scroll(over / 2);
    reachTo(pointerY);
    edgeFrame = requestAnimationFrame(edgeScroll);
  }

  const TAP_SLOP = 8;
  let touch: { startY: number; lastY: number; moves: { dy: number; at: number }[]; moved: boolean } | null = null;
  let flingFrame = 0;

  function stopFling() {
    if (flingFrame) cancelAnimationFrame(flingFrame);
    flingFrame = 0;
  }

  function fling(speed: number) {
    let [v, last] = [speed, performance.now()];
    const frame = (now: number) => {
      const step = flingStep(v, now - last);
      last = now;
      if (!step) {
        flingFrame = 0;
        return;
      }
      v = step.v;
      scroll(step.dy);
      flingFrame = requestAnimationFrame(frame);
    };
    flingFrame = requestAnimationFrame(frame);
  }

  function touchDown(e: PointerEvent) {
    const y = paneY(e);
    canvas?.setPointerCapture(e.pointerId);
    touch = { startY: y, lastY: y, moves: [{ dy: 0, at: e.timeStamp }], moved: false };
  }

  function touchMove(e: PointerEvent, t: NonNullable<typeof touch>) {
    const y = paneY(e);
    const dy = t.lastY - y;
    t.lastY = y;
    t.moved ||= Math.abs(y - t.startY) > TAP_SLOP;
    if (!t.moved) return;
    t.moves.push({ dy, at: e.timeStamp });
    scroll(dy);
  }

  function touchUp(e: PointerEvent, t: NonNullable<typeof touch>) {
    touch = null;
    if (t.moved) return fling(releaseSpeed(t.moves, e.timeStamp));
    const at = seenAt(t.startY);
    if (at?.item.kind === 'fold') return openFold(at.item);
    const line = at ? lineIn(at.item, pointerX) : null;
    const started = line ? pickAt(line) : null;
    if (!at || !started) return;
    viewport.hold(at.item.id);
    pick = started;
  }

  function pressDown(e: PointerEvent) {
    stopFling();
    if (e.pointerType === 'touch') return touchDown(e);
    if (e.button !== 0) return;
    const at = seenAt(paneY(e));
    if (at?.item.kind === 'fold') {
      e.preventDefault();
      openFold(at.item);
      return;
    }
    if (!at) return;
    [pointerX, pointerY] = [paneX(e), paneY(e)];
    const line = lineIn(at.item, pointerX);
    if (!line) return;
    if (pointerX >= (line.kind === 'row' ? textLeft(line) : metrics.gutterWidth)) return selectFrom(e, at);
    const started = pickAt(line);
    if (!started) return;
    e.preventDefault();
    host?.focus({ preventScroll: true });
    canvas?.setPointerCapture(e.pointerId);
    viewport.hold(at.item.id);
    const same = pick?.path === started.path && columnOfLine(pick.anchor) === columnOfLine(line.id);
    pick = e.shiftKey && pick && same ? reach(listFor(pick.anchor), pick, started.focus) : started;
    pressing = 'lines';
    schedule();
  }

  function selectFrom(e: PointerEvent, at: PlacedItem) {
    const point = pointAt(pointerX, at, pointerY);
    if (!point) return;
    e.preventDefault();
    host?.focus({ preventScroll: true });
    canvas?.setPointerCapture(e.pointerId);
    selection = e.shiftKey && selection ? { ...selection, focus: point } : { anchor: point, focus: point };
    pressing = 'text';
  }

  function pressMove(e: PointerEvent) {
    if (touch) return touchMove(e, touch);
    [pointerX, pointerY] = [paneX(e), paneY(e)];
    if (!pressing) {
      const at = seenAt(pointerY);
      const line = at ? lineIn(at.item, pointerX) : null;
      hovered = line?.kind === 'row' ? line.id : null;
      if (canvas) canvas.style.cursor = line?.kind === 'row' && pointerX >= textLeft(line) ? 'text' : '';
      return;
    }
    reachTo(pointerY);
    if ((pointerY < 0 || pointerY > size.height) && !edgeFrame) edgeFrame = requestAnimationFrame(edgeScroll);
  }

  function pressUp(e: PointerEvent) {
    if (touch) return touchUp(e, touch);
    if (!pressing) return;
    pressing = null;
    if (edgeFrame) cancelAnimationFrame(edgeFrame);
    edgeFrame = 0;
    schedule();
  }

  function pressLeave(e: PointerEvent) {
    if (!pressing && !(e.relatedTarget as HTMLElement | null)?.closest('.canvas-plus, .canvas-marks')) hovered = null;
  }

  function startHere() {
    const p = plus;
    if (!p) return;
    const lines = picked.some((row) => row.id === p.id) ? picked : pickedRows(listFor(p.id), pickOf(p.id));
    const path = lines[0]?.path;
    if (path) onstart?.(path, selectionOf(lines));
  }

  function openFold(item: Extract<PaneItem, { kind: 'fold' }>) {
    viewport.holdAfter(item.id);
    const keys = new Set([...(open.get(item.path) ?? []), foldKey(item.fold)]);
    open = new Map([...open, [item.path, keys]]);
  }

  function pickOf(id: string): PanePick | null {
    const item = lineOf(id);
    return item ? pickAt(item) : null;
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (the pane scrolls with the
     keys, as a scrolled pane does) -->
<div
  class="canvas-pane"
  bind:this={host}
  tabindex="0"
  role="region"
  aria-label="Diffs"
  data-picked={lines ? `${lines.side} ${lines.lines[0]}-${lines.lines[1]}` : undefined}
  {onkeydown}
  {oncopy}
>
  <canvas
    bind:this={canvas}
    style:width="{size.width}px"
    style:height="{size.height}px"
    onpointerdown={pressDown}
    onpointermove={pressMove}
    onpointerup={pressUp}
    onpointercancel={pressUp}
    onpointerleave={pressLeave}
  ></canvas>
  <div
    class="canvas-lines"
    role="listbox"
    aria-label="Lines shown"
    aria-multiselectable="true"
    onfocusin={() => (cursorShown = true)}
    onfocusout={() => (cursorShown = false)}
  >
    {#each mirrored as item (item.id)}
      <div
        role="option"
        data-line={item.id}
        tabindex={item.id === tabStop ? 0 : -1}
        aria-selected={pickedIds.has(item.id)}
        aria-posinset={(stopAt.get(item.id) ?? 0) + 1}
        aria-setsize={stops.length}
        onfocus={() => (cursor = item.id)}
      >
        {itemLabel(item)}
      </div>
    {/each}
  </div>
  {#if coloring}
    {@const job = coloring}
    <div class="canvas-coloring" aria-hidden="true">
      <CompMd text={job.now} plain="" path={job.file.path} onlines={(_, host) => tookColors('now', host)} />
      {#if job.was !== null}
        <CompMd text={job.was} plain="" path={job.file.path} onlines={(_, host) => tookColors('was', host)} />
      {/if}
    </div>
  {/if}
  {#if shownBlocks.length}
    <div class="canvas-blocks" style:clip-path="inset({blockClip}px 0 0 0)" style:right="{SCROLLBAR}px">
      {#each shownBlocks as b (b.item.id)}
        <div
          class="canvas-block doc-sheet"
          data-block={b.item.id}
          style:top="{b.top}px"
          style:left="{metrics.gutterWidth}px"
          style:width="{metrics.textWidth}px"
          bind:offsetHeight={() => measured.get(b.item.id) ?? 0, (h) => measureBlock(b.item.id, h)}
        >
          {#if b.item.kind === 'block'}
            <div class="canvas-zoomed" style:zoom={scale} style:width="{metrics.textWidth / scale}px">
              <CompMd
                text={texts.get(textKey(b.file)) ?? ''}
                path={b.file.path}
                only={[b.item.from, b.item.to]}
                imageUrl={images.get(b.file.path)}
                readText={readers.get(b.file.path)}
              />
            </div>
          {:else if imageAt}
            <div class="canvas-images">
              {#if b.file.before}<ReviewImage url={imageAt(b.file.before, b.file.old_path)} label="Before" />{/if}
              {#if b.file.after}<ReviewImage url={imageAt(b.file.after, b.file.path)} label="After" />{/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
  {#if threadMarks.length || showsBehind}
    <div class="canvas-marks" style:right="{SCROLLBAR}px">
      {#each threadMarks as m (m.id)}
        <div class="canvas-thread-marks" style:top="{m.top}px" style:margin-left="{m.left}px">
          {#each m.chains as chain (chain.id)}
            <ThreadMark
              {chain}
              {you}
              selected={shownChain?.id === chain.id}
              onopen={() => {
                keptChain = chain.id;
                onthread?.(chain);
              }}
              onselect={(on) => (pointedChain = on ? chain.id : pointedChain === chain.id ? null : pointedChain)}
            />
          {/each}
        </div>
      {/each}
      {#if behind && showsBehind && behindTop !== null}
        {@const shown = behind}
        <LineMarks
          items={shown.items}
          line={shown.line}
          left="{gutterWidth - marksWidth + 2}px"
          top="{behindTop}px"
          onopen={(target) => annotators?.get(lineOf(shown.id)?.path ?? '')?.open(target)}
          onlist={(open) => (listing = open)}
        />
      {/if}
    </div>
  {/if}
  {#if plus && onstart}
    <button
      class="canvas-plus"
      type="button"
      aria-label="Comment on these lines"
      style:top="{plus.top + Math.min(plus.height, lineHeight) / 2}px"
      style:margin-left="{plus.left}px"
      onclick={startHere}>+</button
    >
  {/if}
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
    touch-action: none;
  }
  .canvas-lines {
    position: absolute;
    top: 0;
    left: 0;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .canvas-coloring {
    position: fixed;
    top: 0;
    left: 0;
    width: 1200px;
    opacity: 0;
    z-index: -1;
    pointer-events: none;
  }
  .canvas-blocks {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    pointer-events: none;
  }
  .canvas-block {
    position: absolute;
    display: flow-root;
    pointer-events: auto;
  }
  .canvas-images {
    display: flex;
    gap: var(--space-6);
    padding: var(--space-4) 0;
  }
  .canvas-marks {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    overflow: hidden;
    pointer-events: none;
  }
  .canvas-thread-marks {
    position: absolute;
    left: var(--space-1);
    display: flex;
    translate: 0 -50%;
  }
  .canvas-thread-marks :global(.thread-mark + .thread-mark) {
    margin-left: calc(var(--space-6) * -1);
  }
  .canvas-plus {
    position: absolute;
    left: var(--space-1);
    width: 18px;
    height: 18px;
    transform: translateY(-50%);
    display: grid;
    place-items: center;
    padding: 0;
    border: none;
    border-radius: var(--radius-sm);
    background: var(--accent);
    color: var(--bg);
    font: 600 var(--text-sm) / 1 var(--font-sans);
    cursor: pointer;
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
