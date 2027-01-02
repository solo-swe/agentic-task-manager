<script lang="ts">
  import { flushSync, tick, untrack } from 'svelte';
  import type { ProjectDocument, Side, ViewFile } from '$generated/api';
  import type { DocumentSource } from '../../documents/source';
  import {
    changedLines,
    CONTEXT,
    fenced,
    foldKey,
    parseHunks,
    renderedParts,
    type DiffMode,
    type RenderedPart,
  } from '../diff';
  import { isStop, itemLabel, rowsText, scrollToSee, stepStop } from './pane-access';
  import { runsOfLines, type ColorRun } from './pane-colors';
  import { drawPane, stickyHead, type PaneColors, type PaneFonts } from './pane-draw';
  import {
    columnRows,
    flatRows,
    keptPaneItems,
    placesOf,
    type PaneBlock,
    type PaneFile,
    type PaneItem,
    type PaneLayout,
    type RowItem,
  } from './pane-items';
  import { completeRequest, loadCompmd, processText, textBlocks, type TextBlock } from '../../compmd';
  import CompMd from '../../documents/CompMd.svelte';
  import { heightOf, measuredWidths, sideMetrics, sideways, sideX, type PaneMetrics } from './pane-metrics';
  import { flingStep, releaseSpeed } from './pane-fling';
  import { findMatches } from './pane-find';
  import { findAll, markMatches } from '../../find';
  import { pickAt, pickedRows, reach, selectionOf, type PanePick } from './pane-pick';
  import {
    allText,
    offsetAt,
    wordAt,
    pointNear,
    rangeSpans,
    selectedSpans,
    selectedText,
    type TextPoint,
    type TextSelection,
  } from './pane-select';
  import { PaneViewport, type PaneReading, type PlacedItem } from './pane-viewport';
  import type { Chain, LineSelection } from '../types';
  import { hasItems, lineItems, type FileAnnotator, type LineItems } from '../annotations';
  import LineMarks from '../LineMarks.svelte';
  import ThreadMark from '../ThreadMark.svelte';
  import ReviewImage, { isImage } from '../ReviewImage.svelte';
  import DiffView from '../DiffView.svelte';
  import { jumpTargets, nextTarget, runStarts, type JumpKind, type JumpTarget } from './pane-jump';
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
    docStyle = null,
    startAt = null,
  }: {
    startAt?: PaneReading | null;
    docStyle?: string | null;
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
    const targets = jumpTargets(items, kind, threaded, withThreads, changesIn);
    const at = jumped ? indexOf.get(jumped.id) : undefined;
    const reached = jumped && at !== undefined ? { at, line: jumped.line } : undefined;
    const top = viewport.at(metrics.headHeight);
    const from = reached ?? {
      at: top ? (indexOf.get(top.item.id) ?? 0) : 0,
      line: top?.item.kind === 'block' ? lineShownAt(top.item.id, metrics.headHeight) : 0,
    };
    const to = nextTarget(indexOf, targets, from, back, reached === undefined);
    if (to) landOn(to, back, kind);
  }

  function changesIn(block: Extract<PaneItem, { kind: 'block' }>): number[] {
    const patch = fileOf.get(block.path)?.patch;
    if (!patch) return [];
    return runStarts(changedLines(parseHunks(patch)).new).filter((line) => line >= block.from && line <= block.to);
  }

  function landOn(target: JumpTarget, back: boolean, kind: JumpKind) {
    const at = indexOf.get(target.id);
    if (at === undefined) return;
    const item = items[at];
    jumped = target;
    if (item.kind === 'pending') {
      jumpInto = { path: item.path, back, kind };
      return showFile(item.path);
    }
    viewport.setItems(items, heights);
    if (item.kind === 'block' && target.line > 0) {
      lineToShow = { id: target.id, line: target.line, tries: 0 };
      const guess = (heights[at] * (target.line - item.from)) / Math.max(1, item.to - item.from + 1);
      viewport.show(target.id, size.height / 3 - guess);
      return schedule();
    }
    viewport.show(target.id, Math.max(metrics.headHeight, (size.height - heights[at]) / 2));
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

  /** What the reader reads, for a pane made later to start from (`startAt`: a tab shown again) */
  export function reading(): PaneReading | null {
    return viewport.readingNow;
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
  let colored = $state.raw(
    new Map<string, { now: (ColorRun[] | undefined)[]; was: (ColorRun[] | undefined)[]; done: ReadonlySet<string> }>(),
  );
  let thumb = $state({ top: 0, height: 0, shown: false });
  let pick = $state.raw<PanePick | null>(null);
  let selection = $state.raw<TextSelection | null>(null);
  let open = $state.raw<ReadonlyMap<string, ReadonlySet<number>>>(new Map());
  let hovered = $state.raw<string | null>(null);
  let plus = $state.raw<{ id: string; top: number; height: number; left: number } | null>(null);
  interface DocumentText {
    lines: number;
    text: string;
    blocks: readonly TextBlock[] | null;
  }
  let documentTexts = $state.raw(new Map<string, DocumentText>());
  let shownParts = $state.raw(new Map<string, readonly RenderedPart[]>());
  let measured = $state.raw(new Map<string, number>());
  let shownBlocks = $state.raw<
    { item: Extract<PaneItem, { kind: 'block' | 'binary' }>; top: number; file: ViewFile }[]
  >([]);
  let blockClip = $state(0);

  const MARKDOWN = /\.(md|markdown)$/i;
  const rendersAsBlocks = (f: ViewFile) => view === 'rendered' && MARKDOWN.test(f.path) && !f.binary;
  const layout = $derived<PaneLayout>(mode === 'final' ? 'final' : mode === 'split' ? 'split' : 'unified');

  const partsKey = (f: ViewFile) => `${mode} ${textKey(f)}`;

  function partsOf(f: ViewFile, read: DocumentText, blocks: readonly TextBlock[]): readonly RenderedPart[] {
    if (mode === 'final') return [{ type: 'shown', from: 1, to: read.lines }];
    const changed = changedLines(parseHunks(f.patch ?? '')).new;
    return shownParts.get(partsKey(f)) ?? renderedParts(blocks, changed, read.lines, new Set(), CONTEXT);
  }

  function textShown(f: ViewFile, read: DocumentText): string {
    if (!read.blocks) return read.text;
    const shown = partsOf(f, read, read.blocks).filter((p) => p.type === 'shown');
    const inSight = (b: TextBlock) => shown.some((p) => b.from >= p.from && b.to <= p.to);
    return read.blocks
      .filter(inSight)
      .map((b) => b.text)
      .join(' ');
  }

  const blockLists = $derived(
    new Map(
      files.flatMap((f) => {
        const read = rendersAsBlocks(f) ? documentTexts.get(textKey(f)) : undefined;
        const whole: PaneBlock | null = read ? { from: 1, to: read.lines, text: textShown(f, read) } : null;
        return whole ? [[textKey(f), [whole] as readonly PaneBlock[]] as const] : [];
      }),
    ),
  );

  function noteParts(f: ViewFile, side: Side, parts: readonly RenderedPart[]) {
    const key = partsKey(f);
    if (side !== 'new' || JSON.stringify(shownParts.get(key)) === JSON.stringify(parts)) return;
    shownParts = new Map([...shownParts, [key, parts]]);
  }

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
  const itemsOf = keptPaneItems();
  const items = $derived(itemsOf(paneFiles, layout, open));
  const measuredHeights = $derived.by(() => {
    void metrics;
    return new WeakMap<PaneItem, number>();
  });
  const heights = $derived(
    items.map((item) => {
      const known = measured.get(item.id);
      if (known !== undefined) return known;
      let height = measuredHeights.get(item);
      if (height === undefined) measuredHeights.set(item, (height = heightOf(item, metrics)));
      return height;
    }),
  );
  const fileOf = $derived(new Map(files.map((f) => [f.path, f])));
  const rows = $derived(flatRows(items));
  let scrollX = $state(0);
  const lineWidths = $derived.by(() => {
    void metrics;
    return new WeakMap<RowItem, number>();
  });
  const maxX = $derived.by(() => {
    if (wrap) return 0;
    let most = 0;
    for (const item of rows) {
      if (item.kind !== 'row') continue;
      let past = lineWidths.get(item);
      if (past === undefined) lineWidths.set(item, (past = sideways([item.row.text], metricsOf(item))));
      most = Math.max(most, past);
    }
    return most;
  });
  const drawMetrics = $derived<PaneMetrics>({ ...metrics, scrollX: Math.min(scrollX, maxX) });
  function scrollSide(dx: number) {
    const next = Math.min(Math.max(scrollX + dx, 0), maxX);
    if (next === scrollX) return false;
    scrollX = next;
    schedule();
    return true;
  }
  const rowAt = $derived(new Map(rows.map((item, i) => [item.id, i])));
  const placeOf = $derived(placesOf(items));
  const oldRows = $derived(layout === 'split' ? columnRows(items, 'old') : rows);
  const newRows = $derived(layout === 'split' ? columnRows(items, 'new') : rows);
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
  let jumped = $state.raw<JumpTarget | null>(null);
  let lineToShow: { id: string; line: number; tries: number } | null = null;
  let jumpInto = $state.raw<{ path: string; back: boolean; kind: JumpKind } | null>(null);
  $effect(() => {
    const into = jumpInto;
    if (!into || items.some((i) => i.path === into.path && i.kind === 'pending')) return;
    jumpInto = null;
    untrack(() => {
      const threaded = new Set([...threads.starts.keys()].map(place));
      const inFile = jumpTargets(items, into.kind, threaded, new Set(), changesIn).filter(
        (target) => items[indexOf.get(target.id) ?? -1]?.path === into.path,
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
      const annotations = await annotator.load(line).catch(() => null);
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

  let nearPaths = $state.raw<readonly string[]>([]);
  type ColorSide = 'now' | 'was';
  let coloring = $state.raw<{
    id: string;
    key: string;
    side: ColorSide;
    start: number;
    skip: number;
    path: string;
    text: string;
  } | null>(null);
  let wantedParts = $state.raw<readonly string[]>([]);
  const PART = 60;
  const PART_CONTEXT = 20;
  const partId = (key: string, side: ColorSide, part: number) => `${key}\u0000${side}\u0000${part}`;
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

  /** Where a line's colors are: its file's text, the side's lines (the file's after the change, or its removed ones),
   * and its index there */
  function colorPlace(row: RowItem): { key: string; side: ColorSide; index: number } | null {
    const file = fileOf.get(row.path);
    if (!file) return null;
    if (row.row.kind === 'removed') {
      const index = removedOf[row.id]?.index;
      return index === undefined ? null : { key: textKey(file), side: 'was', index };
    }
    const line = row.row.new ?? (row.row.kind === 'context' ? (row.twin ?? null) : null);
    return line === null ? null : { key: textKey(file), side: 'now', index: line - 1 };
  }

  function noteWantedParts() {
    const wanted: string[] = [];
    for (const item of flatRows(drawn.map((p) => p.item))) {
      const at = item.kind === 'row' ? colorPlace(item) : null;
      const id = at ? partId(at.key, at.side, Math.floor(at.index / PART)) : null;
      if (id && !wanted.includes(id)) wanted.push(id);
    }
    if (wanted.length !== wantedParts.length || wanted.some((id, i) => id !== wantedParts[i])) wantedParts = wanted;
  }

  $effect(() => {
    if (coloring || scrolling) return;
    const id = wantedParts.find((part) => {
      const [key] = part.split('\u0000');
      return docs.get(key)?.kind === 'code' && !colored.get(key)?.done.has(part);
    });
    if (!id) return;
    const [key, side, part] = id.split('\u0000') as [string, ColorSide, string];
    const doc = docs.get(key)!;
    const path = doc.path;
    const lines =
      side === 'now'
        ? (doc.text ?? '').replace(/\n$/, '').split('\n')
        : rows.flatMap((i) => (i.path === path && i.kind === 'row' && i.row.kind === 'removed' ? [i.row.text] : []));
    const start = Number(part) * PART;
    const from = Math.max(0, start - PART_CONTEXT);
    const text = fenced(lines.slice(from, start + PART), doc.language);
    coloring = { id, key, side, start, skip: start - from, path, text };
    const giveUp = setTimeout(() => finishColoring(id, []), 3000);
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

  function tookColors(host: HTMLElement) {
    const job = coloring;
    if (!job) return;
    const colorful = (runs: ColorRun[][]) => new Set(runs.flat().map((r) => r.color)).size > 1;
    const take = (runs: ColorRun[][]) => {
      if (coloring !== job) return;
      finishColoring(job.id, runs.slice(job.skip));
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

  function finishColoring(id: string, runs: ColorRun[][]) {
    const job = coloring;
    if (job?.id !== id) return;
    const had = colored.get(job.key) ?? { now: [], was: [], done: new Set<string>() };
    const lines = [...had[job.side]];
    runs.slice(0, PART).forEach((line, i) => (lines[job.start + i] = line));
    colored = new Map([...colored, [job.key, { ...had, [job.side]: lines, done: new Set([...had.done, id]) }]]);
    coloring = null;
  }

  function colorsOf(row: RowItem): ColorRun[] | null {
    const at = colorPlace(row);
    return at ? (colored.get(at.key)?.[at.side][at.index] ?? null) : null;
  }

  function measureBlock(id: string, height: number) {
    if (height <= 0 || measured.get(id) === height) return;
    if (revealing < 0) holdLineRead(id);
    measured = new Map([...measured, [id, height]]);
  }

  $effect(() => {
    const wanted = files.filter((f) => rendersAsBlocks(f) && texts.has(textKey(f)) && !documentTexts.has(textKey(f)));
    if (!wanted.length) return;
    let gone = false;
    void loadCompmd().then(async (compmd) => {
      const found = await Promise.all(
        wanted.map(async (f) => {
          const text = untrack(() => texts).get(textKey(f)) ?? '';
          const request = await completeRequest(compmd, text, { path: f.path, readText: readerOf(f) }).catch(
            () => null,
          );
          const read: DocumentText = {
            lines: Math.max(1, text.split('\n').length),
            text,
            blocks: request ? textBlocks(processText(compmd, text, undefined, f.path, {}, false, request).tree) : null,
          };
          return [textKey(f), read] as const;
        }),
      );
      if (!gone) documentTexts = new Map([...untrack(() => documentTexts), ...found]);
    });
    return () => {
      gone = true;
    };
  });

  function readerOf(f: ViewFile) {
    return async (path: string) => {
      const result = await sideOf(f.after)
        ?.load(path)
        .catch(() => null);
      return result && 'document' in result ? result.document.text : null;
    };
  }
  const pending = $derived(
    items.filter((item) => item.kind === 'pending' && (!nearPaths.length || nearPaths.includes(item.path))).length,
  );
  let findQuery = $state('');
  let foundAt = $state(-1);
  let chasing = $state.raw<{ path: string; line: number } | null>(null);
  const matches = $derived(findQuery ? findMatches(rows, paneFiles, findQuery) : []);
  const foundOn = $derived.by(() => {
    const on: Record<string, { from: number; to: number; index: number }[]> = {};
    matches.forEach((m, index) => (on[m.id] ??= []).push({ from: m.from, to: m.to, index }));
    return on;
  });

  function showMatch(index: number): void {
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
    if (item?.kind === 'block') {
      revealing = index;
      revealTries = 0;
      if (top === null || top > size.height - 2 * lineHeight) viewport.show(place(m.id), size.height / 3);
      return schedule();
    }
    if (top === null || top < metrics.headHeight + 12 || top > size.height - 2 * lineHeight)
      viewport.show(place(m.id), size.height / 3);
    if (item?.kind === 'row') showSideways(item, m.from, m.to);
    schedule();
  }

  function showSideways(line: RowItem, from: number, to: number) {
    const m = metricsOf(line);
    const span = rangeSpans(line.row.text, from, to, m)[0];
    const x = drawMetrics.scrollX ?? 0;
    if (!span || (span.x >= x && span.x + span.width <= x + m.textWidth)) return;
    scrollX = Math.min(Math.max(span.x - m.textWidth / 3, 0), maxX);
  }

  function showLine(path: string, line: number, from = 0): void {
    const inBlock = matches.findIndex((m) => {
      const item = m.path === path ? lineOf(m.id) : null;
      return item?.kind === 'block' && item.from <= line && line <= item.to;
    });
    if (inBlock >= 0) {
      foundAt = inBlock;
      viewport.setItems(items, heights);
      return showMatch(inBlock);
    }
    const index = matches.findIndex((m) => m.path === path && m.line === line && m.from >= from);
    if (index >= 0) foundAt = index;
    const id = matches[index]?.id;
    viewport.setItems(items, heights);
    if (id) viewport.show(place(id), size.height / 3);
    const found = matches[index];
    const shown = found ? lineOf(found.id) : null;
    if (found && shown?.kind === 'row') showSideways(shown, found.from, found.to);
    schedule();
  }

  $effect(() => {
    const target = chasing;
    if (!target || !rows.some((i) => i.path === target.path && (i.kind === 'row' || i.kind === 'block'))) return;
    chasing = null;
    untrack(() => showLine(target.path, target.line));
  });

  $effect(() => {
    onfound?.(matches.length, foundAt);
  });

  let viewFound: typeof view | null = null;
  $effect(() => {
    const was = viewFound;
    viewFound = view;
    if (was === null || was === view) return;
    untrack(() => {
      if (findQuery) find(findQuery);
    });
  });

  let blocksBox = $state<HTMLElement>();
  let blocksMarked = false;
  let revealing = -1;
  let revealTries = 0;
  const REVEAL_TRIES = 4;

  function markBlocks() {
    placeLineToShow();
    const box = blocksBox;
    if (!box || !findQuery) {
      if (blocksMarked) markMatches([], -1);
      blocksMarked = false;
      return;
    }
    const current = matches[foundAt];
    const ranges: Range[] = [];
    let currentAt = -1;
    for (const el of box.querySelectorAll<HTMLElement>('[data-block]')) {
      const inBlock = findAll(el.querySelector('.diff-new .doc-page') ?? el, findQuery);
      if (current && current.id === el.dataset.block && inBlock.length) {
        const before = matches.slice(0, foundAt).filter((m) => m.id === current.id).length;
        currentAt = ranges.length + Math.min(before, inBlock.length - 1);
      }
      ranges.push(...inBlock);
    }
    markMatches(ranges, currentAt);
    blocksMarked = ranges.length > 0;
    if (revealing === foundAt && current && currentAt >= 0) revealMark(ranges[currentAt], current.id);
  }

  function revealMark(range: Range, id: string) {
    const block = blocksBox?.querySelector<HTMLElement>(`[data-block="${CSS.escape(id)}"]`);
    if (!canvas || !block) return;
    const [mark, pane, top] = [
      range.getBoundingClientRect(),
      canvas.getBoundingClientRect(),
      block.getBoundingClientRect().top,
    ];
    const at = mark.top - pane.top;
    revealTries += 1;
    if (
      revealTries > REVEAL_TRIES ||
      (at >= metrics.headHeight + 12 && mark.bottom - pane.top <= size.height - 2 * lineHeight)
    ) {
      revealing = -1;
      return;
    }
    viewport.show(place(id), size.height / 3 - (mark.top - top));
    schedule();
  }

  let marking = 0;
  const markSoon = () => (marking ||= requestAnimationFrame(() => ((marking = 0), markBlocks())));

  $effect(() => {
    void [matches, foundAt, shownBlocks, blocksBox];
    untrack(markSoon);
  });

  $effect(() => {
    const box = blocksBox;
    if (!box) return;
    const changes = new MutationObserver(markSoon);
    changes.observe(box, { childList: true, subtree: true, characterData: true });
    return () => changes.disconnect();
  });

  $effect(() => () => {
    if (marking) cancelAnimationFrame(marking);
    if (blocksMarked) markMatches([], -1);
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
  const startedAt = untrack(() => startAt);
  if (startedAt) viewport.readFrom(startedAt);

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
    drawPane(ctx, drawn, { width, height: size.height }, drawMetrics, colors(), fonts(), {
      picked: pickedIds,
      cursor: cursorShown ? cursor : null,
      current: jumped?.id ?? null,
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
    host?.setAttribute('data-scroll-x', `${Math.round(drawMetrics.scrollX ?? 0)} ${maxX}`);
    placeSideThumb();
    host?.setAttribute('data-current', jumped?.id ?? '');
    host?.setAttribute('data-current-line', String(jumped?.line ?? 0));
    const middle = viewport.at(size.height / 2);
    if (middle) host?.setAttribute('data-middle', `${middle.item.id} ${Math.round(middle.top)}`);
  }
  let reported: string | null = null;

  function notePaths() {
    const [from, to] = [viewport.at(-size.height), viewport.at(2 * size.height)];
    const [a, b] = [indexOf.get(from?.item.id ?? '') ?? 0, indexOf.get(to?.item.id ?? '') ?? items.length - 1];
    const paths = [...new Set(items.slice(a, b + 1).map((item) => item.path))];
    if (paths.length !== nearPaths.length || paths.some((p, i) => p !== nearPaths[i])) nearPaths = paths;
    noteWantedParts();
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
    noteLineRead();
  }
  let drawn: PlacedItem[] = [];

  let lineRead: { id: string; at: Element; offset: number } | null = null;

  function documentOf(id: string): HTMLElement | null {
    return blocksBox?.querySelector<HTMLElement>(`[data-block="${CSS.escape(id)}"]`) ?? null;
  }

  function offsetOf(block: HTMLElement, line: Element): number {
    return line.getBoundingClientRect().top - block.getBoundingClientRect().top;
  }

  function numberRows(block: HTMLElement): HTMLElement[] {
    return [...block.querySelectorAll<HTMLElement>('.diff-new .doc-gutter [data-line]')];
  }

  function lineShownAt(id: string, y: number): number {
    const block = documentOf(id);
    if (!block || !canvas) return 0;
    const at = canvas.getBoundingClientRect().top + y;
    const above = numberRows(block).filter((row) => row.getBoundingClientRect().top <= at);
    return Number(above.at(-1)?.dataset.line ?? 0);
  }

  const MOST_TRIES_TO_SHOW = 6;

  function placeLineToShow() {
    const wanted = lineToShow;
    const block = wanted ? documentOf(wanted.id) : null;
    if (!wanted || !block) return;
    const row = numberRows(block)
      .filter((r) => Number(r.dataset.line) <= wanted.line)
      .at(-1);
    if (!row) return;
    const where = size.height / 3;
    const offset = offsetOf(block, row);
    const top = viewport.topOf(wanted.id);
    wanted.tries += 1;
    if ((top !== null && Math.abs(top + offset - where) < 2) || wanted.tries > MOST_TRIES_TO_SHOW) {
      lineToShow = null;
      return;
    }
    viewport.show(wanted.id, where - offset);
    schedule();
  }

  function textAt(block: HTMLElement, y: number): Element | null {
    const spans = (el: Element) => {
      const box = el.getBoundingClientRect();
      return box.height > 0 && box.top <= y && box.bottom > y;
    };
    let found = [...block.querySelectorAll('.diff-new .doc-part, .diff-new .doc-fold')].find(spans) ?? null;
    for (let inside = found; inside;) {
      inside = [...inside.children].find(spans) ?? null;
      if (inside) found = inside;
    }
    return found;
  }

  function noteLineRead() {
    const read = viewport.at(metrics.headHeight);
    const block = read?.item.kind === 'block' ? documentOf(read.item.id) : null;
    if (!read || !block) return void (lineRead = null);
    if (block.offsetHeight !== measured.get(read.item.id)) return;
    const at = textAt(block, block.getBoundingClientRect().top + metrics.headHeight - read.top);
    lineRead = at ? { id: read.item.id, at, offset: offsetOf(block, at) } : null;
  }

  function holdLineRead(id: string) {
    const held = lineRead?.id === id ? lineRead : null;
    const block = held ? documentOf(id) : null;
    const top = held ? viewport.topOf(id) : null;
    if (!held || !block || !held.at.isConnected || top === null) return;
    const moved = offsetOf(block, held.at) - held.offset;
    held.offset += moved;
    void tick().then(() => {
      viewport.show(id, top - moved);
      draw();
      flushSync();
    });
  }

  function seenAt(y: number): PlacedItem | null {
    const head = stickyHead(drawn, metrics);
    if (head && y < head.top + metrics.headHeight) return null;
    return drawn.find((p) => y >= p.top && y < p.top + p.height) ?? viewport.at(y);
  }

  let sideThumb = $state.raw<{ left: number; width: number } | null>(null);
  function placeSideThumb() {
    const track = size.width - SCROLLBAR - gutterWidth;
    const width = maxX ? Math.max(24, (track * metrics.textWidth) / (metrics.textWidth + maxX)) : 0;
    const left = maxX ? gutterWidth + ((drawMetrics.scrollX ?? 0) / maxX) * (track - width) : 0;
    const next = maxX ? { left: Math.round(left), width: Math.round(width) } : null;
    if (next?.left !== sideThumb?.left || next?.width !== sideThumb?.width) sideThumb = next;
  }

  let sideDrag: { x: number } | null = null;
  function sideThumbDown(e: PointerEvent) {
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    sideDrag = { x: e.clientX };
  }
  function sideThumbMove(e: PointerEvent) {
    if (!sideDrag || !sideThumb) return;
    const dx = e.clientX - sideDrag.x;
    sideDrag = { x: e.clientX };
    const travel = size.width - SCROLLBAR - gutterWidth - sideThumb.width;
    if (travel > 0) scrollSide((dx * maxX) / travel);
  }

  $effect(() => {
    const redraw = () => {
      colored = new Map();
      coloring = null;
      schedule();
    };
    const root = document.documentElement;
    const themes = new MutationObserver(redraw);
    themes.observe(root, { attributes: true, attributeFilter: ['data-theme', 'data-mode', 'style', 'class'] });
    const system = window.matchMedia('(prefers-color-scheme: light)');
    system.addEventListener('change', redraw);
    return () => {
      themes.disconnect();
      system.removeEventListener('change', redraw);
    };
  });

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
    const near = new Set(nearPaths);
    const wantsAll = findQuery.trim() !== '';
    const unasked = files.filter((f) => f.patch === null && !f.binary && (wantsAll || near.has(f.path)));
    if (unasked.length) untrack(() => onwant?.(unasked));
  });

  const asking: Record<string, true> = {};
  $effect(() => {
    const near = new Set(nearPaths);
    const list = files.filter((f) => near.has(f.path));
    let stopped = false;
    void (async () => {
      const waiting = list.filter(
        (f) => !untrack(() => texts).has(textKey(f)) && !asking[textKey(f)] && f.patch !== null && !f.binary,
      );
      for (let at = 0; at < waiting.length && !stopped; at += LOAD_AT_ONCE) {
        const batch = waiting.slice(at, at + LOAD_AT_ONCE);
        for (const f of batch) asking[textKey(f)] = true;
        const loaded = await Promise.all(
          batch.map(async (f) => {
            const source = sideOf(f.after);
            const result = source ? await source.load(f.path).catch(() => null) : null;
            const doc = result && 'document' in result ? result.document : null;
            return { key: textKey(f), text: doc?.text ?? null, doc };
          }),
        );
        for (const f of batch) delete asking[textKey(f)];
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

  const SCROLL_ROOM = 2000;

  $effect(() => {
    const box = blocksBox;
    if (box) box.scrollTop = SCROLL_ROOM;
  });

  function tookScroll() {
    const box = blocksBox;
    if (!box) return;
    const moved = box.scrollTop - SCROLL_ROOM;
    if (!moved) return;
    box.scrollTop = SCROLL_ROOM;
    scroll(moved);
  }

  $effect(() => {
    const el = host;
    if (!el) return;
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      stopFling();
      const unit = e.deltaMode === 1 ? lineHeight : e.deltaMode === 2 ? size.height : 1;
      const across = Math.abs(e.deltaX) > Math.abs(e.deltaY);
      const side = e.shiftKey ? e.deltaY || e.deltaX : across ? e.deltaX : 0;
      if (side) scrollSide(side * unit);
      if (!e.shiftKey && !across) scroll(e.deltaY * unit);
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
    const side = { ArrowLeft: -8, ArrowRight: 8 }[e.key as string];
    if (side && !e.metaKey && !e.ctrlKey && !e.altKey) {
      e.preventDefault();
      scrollSide(side * metrics.charWidth);
      return;
    }
    if (isSelectAll(e)) {
      e.preventDefault();
      selectAll();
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
    const from = x - textLeft(line) + (drawMetrics.scrollX ?? 0);
    return { id: line.id, offset: offsetAt(line.row.text, from, y - at.top, metricsOf(line)) };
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

  const FRAME_MS = 1000 / 60;
  const MOST_FRAMES_A_STEP = 4;
  let edgeAt: number | null = null;

  function edgeScroll(now: number) {
    edgeFrame = 0;
    const frames = edgeAt === null ? 1 : Math.min((now - edgeAt) / FRAME_MS, MOST_FRAMES_A_STEP);
    edgeAt = now;
    if (!pressing) return void (edgeAt = null);
    const over = pointerY < 0 ? pointerY : pointerY > size.height ? pointerY - size.height : 0;
    const overX = pressing === 'text' ? sideOver() : 0;
    if (!over && !overX) return void (edgeAt = null);
    if (over) scroll((over / 2) * frames);
    if (overX) scrollSide((overX / 2) * frames);
    reachTo(pointerY);
    edgeFrame = requestAnimationFrame(edgeScroll);
  }

  /** How far the pointer is past the left or right edge of the text it selects in, sideways */
  function sideOver(): number {
    const line = lineOf(selection?.anchor.id);
    if (line?.kind !== 'row') return 0;
    const left = textLeft(line);
    const right = line.column === 'old' ? sideX(metrics, 'new') : size.width - SCROLLBAR;
    return pointerX < left ? pointerX - left : pointerX > right ? pointerX - right : 0;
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
    pointerX = paneX(e);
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
    const count = clickCount(e);
    const text = lineOf(point.id)?.kind === 'row' ? (lineOf(point.id) as RowItem).row.text : '';
    if (count >= 2 && !e.shiftKey) {
      const [from, to] = count === 2 ? wordAt(text, point.offset) : [0, text.length];
      selection = { anchor: { id: point.id, offset: from }, focus: { id: point.id, offset: to } };
      return;
    }
    selection = e.shiftKey && selection ? { ...selection, focus: point } : { anchor: point, focus: point };
    pressing = 'text';
  }

  const CLICK_MS = 500;
  const CLICK_SLOP = 4;
  let lastClick = { at: 0, x: 0, y: 0, count: 0 };
  function clickCount(e: PointerEvent): number {
    const near = Math.abs(e.clientX - lastClick.x) <= CLICK_SLOP && Math.abs(e.clientY - lastClick.y) <= CLICK_SLOP;
    const count = near && e.timeStamp - lastClick.at < CLICK_MS ? lastClick.count + 1 : 1;
    lastClick = { at: e.timeStamp, x: e.clientX, y: e.clientY, count };
    return count;
  }

  const isSelectAll = (e: KeyboardEvent) => (e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'a';

  function selectAll() {
    const column = columnOfLine(selection?.anchor.id) ?? (layout === 'split' ? 'new' : undefined);
    selection = allText(column === 'old' ? oldRows : column === 'new' ? newRows : rows);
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
    const outside = pointerY < 0 || pointerY > size.height || (pressing === 'text' && sideOver() !== 0);
    if (outside && !edgeFrame) edgeFrame = requestAnimationFrame(edgeScroll);
  }

  function pressUp(e: PointerEvent) {
    if (touch) return touchUp(e, touch);
    if (!pressing) return;
    pressing = null;
    if (edgeFrame) cancelAnimationFrame(edgeFrame);
    edgeFrame = 0;
    edgeAt = null;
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
      {#key job.id}
        <CompMd text={job.text} plain="" path={job.path} onlines={(_, host) => tookColors(host)} />
      {/key}
    </div>
  {/if}
  {#if shownBlocks.length}
    <div
      class="canvas-blocks"
      bind:this={blocksBox}
      style:clip-path="inset({blockClip}px 0 0 0)"
      style:right="{SCROLLBAR}px"
      onscroll={tookScroll}
    >
      <div class="canvas-scroll-room" style:height="{size.height + 2 * SCROLL_ROOM}px"></div>
      {#each shownBlocks as b (b.item.id)}
        <div
          class="canvas-block"
          class:doc-sheet={b.item.kind !== 'block'}
          class:canvas-document={b.item.kind === 'block'}
          data-block={b.item.id}
          style:top="{b.top + SCROLL_ROOM}px"
          style:left="{b.item.kind === 'block' ? 0 : metrics.gutterWidth}px"
          style:width="{b.item.kind === 'block' ? size.width - SCROLLBAR : metrics.textWidth}px"
          bind:offsetHeight={() => measured.get(b.item.id) ?? 0, (h) => measureBlock(b.item.id, h)}
        >
          {#if b.item.kind === 'block' && b.file.patch !== null}
            <DiffView
              path={b.file.path}
              oldPath={b.file.old_path}
              before={sideOf(b.file.before)}
              after={sideOf(b.file.after)}
              patch={b.file.patch}
              chains={chainsOf?.(b.file) ?? []}
              {mode}
              view="rendered"
              {zoom}
              header={false}
              keyboard={false}
              {docStyle}
              {onthread}
              onstart={onstart ? (picked) => onstart(b.file.path, picked) : undefined}
              onparts={(side, parts) => noteParts(b.file, side, parts)}
              {you}
            />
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
  {#if sideThumb}
    <div class="canvas-side-track" role="presentation" style:left="{gutterWidth}px" style:right="{SCROLLBAR}px">
      <div
        class="canvas-side-thumb"
        role="presentation"
        style:left="{sideThumb.left - gutterWidth}px"
        style:width="{sideThumb.width}px"
        onpointerdown={sideThumbDown}
        onpointermove={sideThumbMove}
        onpointerup={() => (sideDrag = null)}
        onpointercancel={() => (sideDrag = null)}
      ></div>
    </div>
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
    overflow-y: scroll;
    overflow-x: hidden;
    overscroll-behavior: contain;
    scrollbar-width: none;
  }
  .canvas-blocks::-webkit-scrollbar {
    display: none;
  }
  .canvas-scroll-room {
    width: 1px;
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
  .canvas-side-track {
    position: absolute;
    bottom: 0;
    height: var(--space-5);
  }
  .canvas-side-thumb {
    position: absolute;
    top: var(--space-1);
    bottom: var(--space-1);
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--text-muted) 45%, transparent);
  }
</style>
