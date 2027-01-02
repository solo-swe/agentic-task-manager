import type { PaneItem } from './pane-items';

/** The pane's sizes, in CSS pixels: every height comes from these, so none depends on what the browser drew */
export interface PaneMetrics {
  lineHeight: number;
  charWidth: number;
  headHeight: number;
  foldHeight: number;
  gapHeight: number;
  gutterWidth: number;
  textWidth: number;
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

const PLAIN = /^[\x20-\x7e]*$/;
const graphemes = new Intl.Segmenter(undefined, { granularity: 'grapheme' });

function plainRows(text: string, metrics: PaneMetrics): string[] {
  let expanded = '';
  for (const ch of text)
    expanded += ch === '\t' ? ' '.repeat(metrics.tabSize - (expanded.length % metrics.tabSize)) : ch;
  if (!metrics.wrap) return [expanded];
  const perRow = Math.max(1, Math.floor(metrics.textWidth / metrics.charWidth));
  const rows: string[] = [];
  for (let at = 0; at < expanded.length; at += perRow) rows.push(expanded.slice(at, at + perRow));
  return rows.length ? rows : [''];
}

/** A line as drawn, row by row: its tabs expanded to spaces, cut between graphemes wherever the next would pass the
 * text's width (one row, whole, unwrapped); the one place a line is cut, for its height and its drawing alike */
export function rowsOfText(text: string, metrics: PaneMetrics): string[] {
  if (PLAIN.test(text.replaceAll('\t', ' '))) return plainRows(text, metrics);
  const rows: string[] = [];
  let [row, width, line] = ['', 0, 0];
  for (const { segment } of graphemes.segment(text)) {
    const column = Math.round(line / metrics.charWidth);
    const cluster = segment === '\t' ? ' '.repeat(metrics.tabSize - (column % metrics.tabSize)) : segment;
    const w = segment === '\t' ? cluster.length * metrics.charWidth : metrics.widthOf(cluster);
    if (metrics.wrap && row && width + w > metrics.textWidth) {
      rows.push(row);
      [row, width] = ['', 0];
    }
    row += cluster;
    width += w;
    line += w;
  }
  rows.push(row);
  return rows;
}

/** How many visual rows a line takes in the pane: one unwrapped, else as many as `rowsOfText` cuts it into */
export function visualRows(text: string, metrics: PaneMetrics): number {
  return metrics.wrap ? rowsOfText(text, metrics).length : 1;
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
    case 'row':
      return visualRows(item.row.text, metrics) * metrics.lineHeight;
  }
}
