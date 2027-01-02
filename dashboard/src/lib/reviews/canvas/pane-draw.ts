import type { PaneItem } from './pane-items';
import { colorAt, type ColorRun } from './pane-colors';
import { lineLayout, sideMetrics, sideX, type PaneMetrics } from './pane-metrics';
import type { SelectedSpan } from './pane-select';
import type { PlacedItem } from './pane-viewport';

/** The theme's colors the pane draws with, read from the page's tokens */
export interface PaneColors {
  bg: string;
  text: string;
  muted: string;
  border: string;
  surface: string;
  surface2: string;
  added: string;
  removed: string;
  accent: string;
  found: string;
}

/** The pane's fonts: the code's, and the heads' */
export interface PaneFonts {
  code: string;
  head: string;
}

/** What is drawn on top of the rows: the lines picked, by item id, the keyboard's line cursor while it has the focus,
 * and the text selected on a row */
export interface PaneMarks {
  picked: ReadonlySet<string>;
  cursor: string | null;
  /** The item the last jump between changes or threads landed on */
  current?: string | null;
  /** The rows a thread is on, and those of the thread pointed at */
  anchored: ReadonlySet<string>;
  marked: ReadonlySet<string>;
  selected: (row: Extract<PaneItem, { kind: 'row' }>) => readonly SelectedSpan[];
  found: (row: Extract<PaneItem, { kind: 'row' }>) => readonly { span: SelectedSpan; current: boolean }[];
  colors: (row: Extract<PaneItem, { kind: 'row' }>) => readonly ColorRun[] | null;
}

type Painter = Pick<
  CanvasRenderingContext2D,
  | 'fillRect'
  | 'fillText'
  | 'fillStyle'
  | 'font'
  | 'textBaseline'
  | 'textAlign'
  | 'globalAlpha'
  | 'save'
  | 'restore'
  | 'beginPath'
  | 'rect'
  | 'clip'
  | 'translate'
>;

const TINT = 0.16;
const PICKED = 0.14;
const SELECTED = 0.35;
const FOUND = 0.3;
const FOUND_CURRENT = 0.75;
const ANCHORED = 0.1;
const ANCHORED_EDGE = 0.7;
const MARKED = 0.22;
const EMPTY_SIDE = 0.18;
const CURRENT = 0.9;
const CURRENT_WIDTH = 4;
const PAD = 8;

function tint(ctx: Painter, color: string, alpha: number, x: number, y: number, w: number, h: number) {
  ctx.save();
  ctx.globalAlpha = alpha;
  ctx.fillStyle = color;
  ctx.fillRect(x, y, w, h);
  ctx.restore();
}

function drawRow(
  ctx: Painter,
  item: Extract<PaneItem, { kind: 'row' }>,
  top: number,
  height: number,
  width: number,
  m: PaneMetrics,
  c: PaneColors,
  fonts: PaneFonts,
  marks: PaneMarks,
) {
  const { row } = item;
  if (row.kind === 'added') tint(ctx, c.added, TINT, 0, top, width, height);
  if (row.kind === 'removed') tint(ctx, c.removed, TINT, 0, top, width, height);
  if (marks.marked.has(item.id)) {
    tint(ctx, c.found, MARKED, 0, top, width, height);
    ctx.fillStyle = c.found;
    ctx.fillRect(0, top, 3, height);
  } else if (marks.anchored.has(item.id)) {
    tint(ctx, c.found, ANCHORED, 0, top, width, height);
    tint(ctx, c.found, ANCHORED_EDGE, 0, top, 2, height);
  }
  if (marks.picked.has(item.id)) {
    tint(ctx, c.accent, PICKED, 0, top, width, height);
    ctx.fillStyle = c.accent;
    ctx.fillRect(0, top, 3, height);
  }
  const middle = top + m.lineHeight / 2;
  ctx.font = fonts.code;
  ctx.textBaseline = 'middle';
  ctx.fillStyle = c.muted;
  ctx.textAlign = 'right';
  const column = (m.gutterWidth - (m.marksWidth ?? 0) - PAD) / 2;
  if (item.column) ctx.fillText(String(row.new ?? row.old), m.gutterWidth - PAD, middle);
  else {
    if (row.old !== null) ctx.fillText(String(row.old), column, middle);
    if (row.new !== null) ctx.fillText(String(row.new), column * 2, middle);
  }
  ctx.textAlign = 'left';
  ctx.save();
  ctx.beginPath();
  ctx.rect(m.gutterWidth, top, Math.max(0, width - m.gutterWidth), height);
  ctx.clip();
  ctx.translate(-(m.scrollX ?? 0), 0);
  drawText(ctx, item, top, m, c, marks);
  ctx.restore();
}

function drawText(
  ctx: Painter,
  item: Extract<PaneItem, { kind: 'row' }>,
  top: number,
  m: PaneMetrics,
  c: PaneColors,
  marks: PaneMarks,
) {
  const { row } = item;
  const middle = top + m.lineHeight / 2;
  for (const { span, current } of marks.found(item)) {
    const alpha = current ? FOUND_CURRENT : FOUND;
    tint(ctx, c.found, alpha, m.gutterWidth + span.x, top + span.row * m.lineHeight, span.width, m.lineHeight);
  }
  for (const span of marks.selected(item))
    tint(ctx, c.accent, SELECTED, m.gutterWidth + span.x, top + span.row * m.lineHeight, span.width, m.lineHeight);
  const runs = marks.colors(item);
  lineLayout(row.text, m).forEach((r, k) => {
    const y = middle + k * m.lineHeight;
    if (!runs) {
      ctx.fillStyle = c.text;
      ctx.fillText(r.text, m.gutterWidth, y);
      return;
    }
    const colorOf = (i: number) => colorAt(runs, r.cells[i].from) ?? c.text;
    for (let start = 0; start < r.cells.length;) {
      const color = colorOf(start);
      let end = start + 1;
      while (end < r.cells.length && colorOf(end) === color) end++;
      ctx.fillStyle = color;
      ctx.fillText(
        r.cells
          .slice(start, end)
          .map((cell) => cell.text)
          .join(''),
        m.gutterWidth + r.cells[start].x,
        y,
      );
      start = end;
    }
  });
}

function drawHead(
  ctx: Painter,
  path: string,
  top: number,
  width: number,
  m: PaneMetrics,
  c: PaneColors,
  fonts: PaneFonts,
) {
  ctx.fillStyle = c.surface;
  ctx.fillRect(0, top, width, m.headHeight);
  ctx.fillStyle = c.border;
  ctx.fillRect(0, top + m.headHeight - 1, width, 1);
  ctx.font = fonts.head;
  ctx.textBaseline = 'middle';
  ctx.textAlign = 'left';
  ctx.fillStyle = c.text;
  ctx.fillText(path, PAD * 2, top + m.headHeight / 2);
}

function drawItem(
  ctx: Painter,
  placed: PlacedItem,
  width: number,
  m: PaneMetrics,
  c: PaneColors,
  fonts: PaneFonts,
  marks: PaneMarks,
) {
  const { item, top, height } = placed;
  switch (item.kind) {
    case 'head':
      return drawHead(ctx, item.path, top, width, m, c, fonts);
    case 'row':
      return drawRow(ctx, item, top, height, width, m, c, fonts, marks);
    case 'pair': {
      const side = sideMetrics(m);
      const half = sideX(m, 'new');
      for (const column of ['old', 'new'] as const) {
        const x = sideX(m, column);
        const w = column === 'old' ? half : width - half;
        ctx.save();
        ctx.translate(x, 0);
        ctx.beginPath();
        ctx.rect(0, top, w, height);
        ctx.clip();
        const row = item[column];
        if (row) drawRow(ctx, row, top, height, w, side, c, fonts, marks);
        else tint(ctx, c.border, EMPTY_SIDE, 0, top, w, height);
        ctx.restore();
      }
      ctx.fillStyle = c.border;
      ctx.fillRect(half, top, 1, height);
      return;
    }
    case 'fold':
      ctx.fillStyle = c.surface2;
      ctx.fillRect(0, top, width, height);
      ctx.font = fonts.head;
      ctx.textBaseline = 'middle';
      ctx.textAlign = 'left';
      ctx.fillStyle = c.muted;
      ctx.fillText(
        `⋯ ${item.fold.count} unchanged ${item.fold.count === 1 ? 'line' : 'lines'}`,
        m.gutterWidth,
        top + height / 2,
      );
      return;
    case 'pending':
      ctx.font = fonts.head;
      ctx.textBaseline = 'middle';
      ctx.textAlign = 'left';
      ctx.fillStyle = c.muted;
      ctx.fillText('Loading…', m.gutterWidth, top + m.lineHeight / 2);
      return;
    case 'block':
      if (item.changed) {
        ctx.fillStyle = c.added;
        ctx.fillRect(m.gutterWidth - PAD, top, 3, height);
      }
      return;
    case 'binary':
      if (item.image) return;
      ctx.font = fonts.head;
      ctx.textBaseline = 'middle';
      ctx.textAlign = 'left';
      ctx.fillStyle = c.muted;
      ctx.fillText('A binary file: listed, not shown.', m.gutterWidth, top + height / 2);
      return;
    case 'gap':
      return;
  }
}

const RING = 2;

function drawRing(ctx: Painter, color: string, x: number, top: number, height: number, width: number) {
  ctx.fillStyle = color;
  ctx.fillRect(x, top, width, RING);
  ctx.fillRect(x, top + height - RING, width, RING);
  ctx.fillRect(x, top, RING, height);
  ctx.fillRect(x + width - RING, top, RING, height);
}

/** The head to keep at the pane's top: the file the top item is in, when its own head has gone above; pushed up by
 * the next file's head as that comes to the top */
export function stickyHead(placed: readonly PlacedItem[], m: PaneMetrics): { path: string; top: number } | null {
  const first = placed[0];
  if (!first || (first.item.kind === 'head' && first.top >= 0)) return null;
  const next = placed.find((p, i) => i > 0 && p.item.kind === 'head');
  const top = next ? Math.min(0, next.top - m.headHeight) : 0;
  return { path: first.item.path, top };
}

/** The pane drawn: its background, the items shown, and the head of the file at the top kept there */
export function drawPane(
  ctx: Painter,
  placed: readonly PlacedItem[],
  size: { width: number; height: number },
  m: PaneMetrics,
  c: PaneColors,
  fonts: PaneFonts,
  marks: PaneMarks,
) {
  ctx.save();
  ctx.beginPath();
  ctx.rect(0, 0, size.width, size.height);
  ctx.clip();
  ctx.fillStyle = c.bg;
  ctx.fillRect(0, 0, size.width, size.height);
  for (const p of placed) drawItem(ctx, p, size.width, m, c, fonts, marks);
  const sticky = stickyHead(placed, m);
  if (sticky) drawHead(ctx, sticky.path, sticky.top, size.width, m, c, fonts);
  for (const p of placed) {
    if (p.item.id === marks.current) tint(ctx, c.accent, CURRENT, 0, p.top, CURRENT_WIDTH, p.height);
    if (p.item.id === marks.cursor) drawRing(ctx, c.accent, 0, p.top, p.height, size.width);
    if (p.item.kind !== 'pair') continue;
    const half = sideX(m, 'new');
    if (p.item.old?.id === marks.cursor) drawRing(ctx, c.accent, 0, p.top, p.height, half);
    if (p.item.new?.id === marks.cursor) drawRing(ctx, c.accent, half, p.top, p.height, size.width - half);
  }
  ctx.restore();
}
