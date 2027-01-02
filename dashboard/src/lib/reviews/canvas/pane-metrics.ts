import type { Side } from '$generated/api';
import type { PaneItem } from './pane-items';

/** The pane's sizes, in CSS pixels: every height comes from these, so none depends on what the browser drew */
export interface PaneMetrics {
  lineHeight: number;
  charWidth: number;
  headHeight: number;
  foldHeight: number;
  gapHeight: number;
  gutterWidth: number;
  /** The room at the gutter's right for what is behind a line (Annotations' buttons), in the gutter's width */
  marksWidth?: number;
  textWidth: number;
  /** How far the lines are scrolled sideways, unwrapped: the text drawn that much to the left, the gutter staying */
  scrollX?: number;
  wrap: boolean;
  tabSize: number;
  /** How wide one character as seen (a grapheme: an emoji, a letter with its accents) is drawn, in CSS pixels */
  widthOf: (cluster: string) => number;
}

/** `measure`, asked once for each cluster */
export function measuredWidths(measure: (cluster: string) => number): (cluster: string) => number {
  const known = new Map<string, number>();
  return (cluster) => {
    const width = known.get(cluster) ?? measure(cluster);
    known.set(cluster, width);
    return width;
  };
}

const PLAIN = /^[\x20-\x7e\t]*$/;
const graphemes = new Intl.Segmenter(undefined, { granularity: 'grapheme' });
/** Room for the sums of widths that aren't whole pixels, so a row of full columns doesn't tip over */
const SLACK = 0.01;

/** One thing drawn on a row: a grapheme, or one space of a tab; where it is in the line's text, and on the row */
export interface PaneCell {
  text: string;
  from: number;
  to: number;
  x: number;
  width: number;
}

/** A visual row of a line: what it draws, and its cells */
export interface PaneRow {
  text: string;
  cells: PaneCell[];
}

function* clusters(text: string): Generator<{ segment: string; index: number }> {
  if (PLAIN.test(text)) for (let i = 0; i < text.length; i++) yield { segment: text[i], index: i };
  else yield* graphemes.segment(text);
}

function cut(text: string, metrics: PaneMetrics, cell: (row: number, c: PaneCell) => void): number {
  let [row, x, column] = [0, 0, 0];
  for (const { segment, index } of clusters(text)) {
    const spaces = segment === '\t' ? metrics.tabSize - (column % metrics.tabSize) : 0;
    const parts = spaces ? Array<string>(spaces).fill(' ') : [segment];
    for (const part of parts) {
      const width = spaces || PLAIN.test(part) ? metrics.charWidth : metrics.widthOf(part);
      if (metrics.wrap && x > 0 && x + width > metrics.textWidth + SLACK) [row, x] = [row + 1, 0];
      cell(row, { text: part, from: index, to: index + segment.length, x, width });
      x += width;
      column += Math.max(1, Math.round(width / metrics.charWidth));
    }
  }
  return row + 1;
}

/** A line as drawn, row by row, each with its cells: its tabs spaces to the next stop, cut between graphemes wherever
 * the next would pass the text's width (one row, whole, unwrapped); the one place a line is cut, for its height,
 * its drawing and what a press or a selection finds in it */
export function lineLayout(text: string, metrics: PaneMetrics): PaneRow[] {
  const rows: PaneRow[] = [{ text: '', cells: [] }];
  cut(text, metrics, (row, c) => {
    rows[row] ??= { text: '', cells: [] };
    rows[row].text += c.text;
    rows[row].cells.push(c);
  });
  return rows;
}

/** How wide a line is drawn unwrapped, its tabs and graphemes at their widths */
export function lineWidth(text: string, metrics: PaneMetrics): number {
  let right = 0;
  cut(text, { ...metrics, wrap: false }, (_, c) => (right = c.x + c.width));
  return right;
}

/** How far the lines can be scrolled sideways: the widest line past the text's width, none wrapped */
export function sideways(texts: Iterable<string>, metrics: PaneMetrics): number {
  if (metrics.wrap) return 0;
  let widest = 0;
  for (const text of texts) widest = Math.max(widest, lineWidth(text, metrics));
  return Math.max(0, Math.ceil(widest - metrics.textWidth));
}

/** A line as drawn, row by row (`lineLayout`'s rows' text) */
export function rowsOfText(text: string, metrics: PaneMetrics): string[] {
  return lineLayout(text, metrics).map((row) => row.text);
}

/** How many visual rows a line takes in the pane: one unwrapped, else as many as `lineLayout` cuts it into */
export function visualRows(text: string, metrics: PaneMetrics): number {
  return metrics.wrap ? cut(text, metrics, () => {}) : 1;
}

/** An item's height, from the metrics alone */
export function heightOf(item: PaneItem, metrics: PaneMetrics): number {
  switch (item.kind) {
    case 'head':
      return metrics.headHeight;
    case 'gap':
      return metrics.gapHeight;
    case 'fold':
      return metrics.foldHeight;
    case 'pending':
      return Math.max(1, item.lines) * metrics.lineHeight;
    case 'block':
      return (item.to - item.from + 1) * metrics.lineHeight;
    case 'binary':
      return item.image ? IMAGE_ESTIMATE : 2 * metrics.lineHeight;
    case 'row':
      return visualRows(item.row.text, metrics) * metrics.lineHeight;
    case 'pair': {
      const side = sideMetrics(metrics);
      const rows = [item.old, item.new].map((r) => (r ? visualRows(r.row.text, side) : 1));
      return Math.max(...rows) * metrics.lineHeight;
    }
  }
}

const COLUMN_PAD = 4;
const IMAGE_ESTIMATE = 240;

/** Where a split view's column begins, from the pane's left: the old at the left, the new at the middle */
export const sideX = (metrics: PaneMetrics, column: Side) =>
  column === 'old' ? 0 : Math.round((metrics.gutterWidth + metrics.textWidth) / 2);

/** The metrics of one column of the split view: half the width, a gutter for one number */
export function sideMetrics(metrics: PaneMetrics): PaneMetrics {
  const half = Math.round((metrics.gutterWidth + metrics.textWidth) / 2);
  const gutter = Math.round((metrics.gutterWidth - (metrics.marksWidth ?? 0)) / 2) + COLUMN_PAD;
  return { ...metrics, gutterWidth: gutter, marksWidth: 0, textWidth: Math.max(1, half - gutter - COLUMN_PAD) };
}
