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
}

/** How many columns a line takes, its tabs expanded to the next stop */
export function columnsOf(text: string, tabSize: number): number {
  let columns = 0;
  for (const ch of text) columns = ch === '\t' ? columns + tabSize - (columns % tabSize) : columns + 1;
  return columns;
}

/** A line as drawn, row by row: its tabs expanded to spaces, cut every `perRow` columns (one row, whole, unwrapped) */
export function rowsOfText(text: string, metrics: PaneMetrics): string[] {
  let expanded = '';
  for (const ch of text)
    expanded += ch === '\t' ? ' '.repeat(metrics.tabSize - (expanded.length % metrics.tabSize)) : ch;
  if (!metrics.wrap) return [expanded];
  const perRow = Math.max(1, Math.floor(metrics.textWidth / metrics.charWidth));
  const rows: string[] = [];
  for (let at = 0; at < expanded.length; at += perRow) rows.push(expanded.slice(at, at + perRow));
  return rows.length ? rows : [''];
}

/** How many visual rows a line takes in the pane: one unwrapped, else as many as its columns fill */
export function visualRows(text: string, metrics: PaneMetrics): number {
  if (!metrics.wrap) return 1;
  const perRow = Math.max(1, Math.floor(metrics.textWidth / metrics.charWidth));
  return Math.max(1, Math.ceil(columnsOf(text, metrics.tabSize) / perRow));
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
