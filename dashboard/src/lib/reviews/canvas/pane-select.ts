import type { PaneItem } from './pane-items';
import { lineLayout, type PaneMetrics } from './pane-metrics';

/** A place in the review's text: a row, by its ID, and an offset in its line's text */
export interface TextPoint {
  id: string;
  offset: number;
}

/** Text selected by a drag: where it began and where it reaches now */
export interface TextSelection {
  anchor: TextPoint;
  focus: TextPoint;
}

/** A stretch of a visual row that a selection covers, from the text's left */
export interface SelectedSpan {
  row: number;
  x: number;
  width: number;
}

type RowItem = Extract<PaneItem, { kind: 'row' }>;

const WORD = /[\p{L}\p{N}_]/u;

/** The word around `offset` in `text`, as a double click picks it: a run of letters, digits and underscores, else a
 * run of spaces, else the one character */
export function wordAt(text: string, offset: number): [number, number] {
  const at = Math.min(offset, Math.max(0, text.length - 1));
  const kind = (ch: string) => (WORD.test(ch) ? 'word' : /\s/.test(ch) ? 'space' : 'other');
  const here = text[at] === undefined ? null : kind(text[at]);
  if (here === null) return [offset, offset];
  if (here === 'other') return [at, at + 1];
  let [from, to] = [at, at + 1];
  while (from > 0 && kind(text[from - 1]) === here) from--;
  while (to < text.length && kind(text[to]) === here) to++;
  return [from, to];
}

/** Every line of `items` selected, the first's start to the last's end; none with no line */
export function allText(items: readonly PaneItem[]): TextSelection | null {
  const first = items.find((item): item is RowItem => item.kind === 'row');
  const last = [...items].reverse().find((item): item is RowItem => item.kind === 'row');
  if (!first || !last) return null;
  return { anchor: { id: first.id, offset: 0 }, focus: { id: last.id, offset: last.row.text.length } };
}

/** The offset in `text` nearest a press at (x, y), both from the top left of its text */
export function offsetAt(text: string, x: number, y: number, metrics: PaneMetrics): number {
  const rows = lineLayout(text, metrics);
  const row = rows[Math.min(rows.length - 1, Math.max(0, Math.floor(y / metrics.lineHeight)))];
  const hit = row.cells.find((c) => x < c.x + c.width / 2);
  return hit ? hit.from : (row.cells.at(-1)?.to ?? 0);
}

/** The point a press on the item at `index` stands for when it isn't a row: the start of the next row for a file's
 * head or lines not come yet, the end of the one before for anything else; null with no row that way */
export function pointNear(items: readonly PaneItem[], index: number): TextPoint | null {
  const item = items[index];
  if (item?.kind === 'row') return { id: item.id, offset: 0 };
  const forward = item?.kind === 'head' || item?.kind === 'pending';
  for (let i = index; i >= 0 && i < items.length; i += forward ? 1 : -1) {
    const found = items[i];
    if (found.kind === 'row') return { id: found.id, offset: forward ? 0 : found.row.text.length };
  }
  return null;
}

function ordered(items: readonly PaneItem[], s: TextSelection) {
  const at = (p: TextPoint) => items.findIndex((item) => item.id === p.id);
  const [a, b] = [at(s.anchor), at(s.focus)];
  if (a < 0 || b < 0) return null;
  const anchorFirst = a < b || (a === b && s.anchor.offset <= s.focus.offset);
  return anchorFirst
    ? { from: a, to: b, start: s.anchor.offset, end: s.focus.offset }
    : { from: b, to: a, start: s.focus.offset, end: s.anchor.offset };
}

/** The selection's text as the files have it: a line's wrapped rows are one line, a line ends with a line break,
 * heads and folds between the lines are left out */
export function selectedText(items: readonly PaneItem[], s: TextSelection | null): string {
  const range = s ? ordered(items, s) : null;
  if (!range) return '';
  const lines: string[] = [];
  for (let i = range.from; i <= range.to; i++) {
    const item = items[i];
    if (item.kind !== 'row') continue;
    const text = item.row.text;
    lines.push(text.slice(i === range.from ? range.start : 0, i === range.to ? range.end : text.length));
  }
  return lines.join('\n');
}

/** The stretches of `row`'s visual rows the selection covers; a line it runs on past gets a column more at its end,
 * for its line break */
export function selectedSpans(
  items: readonly PaneItem[],
  s: TextSelection | null,
  row: RowItem,
  metrics: PaneMetrics,
): SelectedSpan[] {
  const range = s ? ordered(items, s) : null;
  const i = range ? items.indexOf(row) : -1;
  if (!range || i < range.from || i > range.to) return [];
  const start = i === range.from ? range.start : 0;
  const end = i === range.to ? range.end : Infinity;
  return rangeSpans(row.row.text, start, end, metrics);
}

/** The stretches of a line's visual rows its characters `start` to `end` (exclusive) cover; an `end` of Infinity
 * runs on past the line, a column more at its end for its line break */
export function rangeSpans(text: string, start: number, end: number, metrics: PaneMetrics): SelectedSpan[] {
  const spans: SelectedSpan[] = [];
  const rows = lineLayout(text, metrics);
  rows.forEach((r, k) => {
    const cells = r.cells.filter((c) => c.from >= start && c.from < end);
    const last = k === rows.length - 1;
    const pastEnd = last && end === Infinity ? metrics.charWidth : 0;
    if (!cells.length && !pastEnd) return;
    const x = cells[0]?.x ?? (r.cells.at(-1) ? r.cells.at(-1)!.x + r.cells.at(-1)!.width : 0);
    const right = cells.length ? cells.at(-1)!.x + cells.at(-1)!.width : x;
    spans.push({ row: k, x, width: right - x + pastEnd });
  });
  return spans;
}
