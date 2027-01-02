import type { PaneItem } from './pane-items';

type RowItem = Extract<PaneItem, { kind: 'row' }>;

const lines = (n: number) => `${n} ${n === 1 ? 'line' : 'lines'}`;

/** What a screen reader is told of an item: a line with its number and whether it was added or removed (in split view
 * an unchanged line's old side "before"), a file's head, a fold; nothing for what is not read (a gap, a rendered block,
 * which is its own DOM, a split row, whose lines are read) */
export function itemLabel(item: PaneItem): string | null {
  switch (item.kind) {
    case 'head':
      return item.path;
    case 'row': {
      const { row } = item;
      const text = row.text.trim() ? row.text : 'blank';
      if (row.kind === 'added') return `line ${row.new} added: ${text}`;
      if (row.kind === 'removed') return `line ${row.old} removed: ${text}`;
      if (item.column === 'old') return `line ${row.old} before: ${text}`;
      return `line ${row.new ?? row.old}: ${text}`;
    }
    case 'fold':
      return `${lines(item.fold.count)} unchanged, folded`;
    case 'pending':
      return `${item.path} loading`;
    case 'binary':
      return item.image ? `${item.path}: an image, before and after` : `${item.path}: a binary file, not shown`;
    case 'pair':
    case 'block':
    case 'gap':
      return null;
  }
}

/** Whether the keyboard's line cursor stops on the item */
export const isStop = (item: PaneItem) => item.kind !== 'gap' && item.kind !== 'block' && item.kind !== 'pair';

/** The item the line cursor moves to from `id`, `by` stops down (positive) or up, held at the ends; the first stop
 * when `id` is none or gone */
export function stepStop(items: readonly PaneItem[], id: string | null, by: number): string | null {
  const stops = items.filter(isStop);
  if (!stops.length) return null;
  const at = stops.findIndex((item) => item.id === id);
  if (at < 0) return stops[0].id;
  return stops[Math.min(Math.max(at + by, 0), stops.length - 1)].id;
}

/** How far to scroll so an item `top` to `top + height` from the pane's top is seen whole below the `covered` top
 * (the sticky head), the least that does it; 0 when it is seen already */
export function scrollToSee(top: number, height: number, paneHeight: number, covered: number): number {
  if (top < covered) return top - covered;
  const over = top + Math.min(height, paneHeight - covered) - paneHeight;
  return over > 0 ? over : 0;
}

/** The text of rows picked, as the file has them, a line each */
export const rowsText = (rows: readonly RowItem[]) => rows.map((r) => r.row.text).join('\n');
