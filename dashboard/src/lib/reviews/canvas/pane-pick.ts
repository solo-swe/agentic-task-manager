import type { Side } from '$generated/api';
import type { LineSelection } from '../types';
import type { PaneItem } from './pane-items';

/** Rows picked in one file: the row the press began on and the row it reaches now, by their ids */
export interface PanePick {
  path: string;
  anchor: string;
  focus: string;
}

type RowItem = Extract<PaneItem, { kind: 'row' }>;

function rowIndexes(items: readonly PaneItem[], path: string): number[] {
  return items.flatMap((item, i) => (item.kind === 'row' && item.path === path ? [i] : []));
}

/** A pick beginning on `item`, or none when it isn't a row */
export function pickAt(item: PaneItem): PanePick | null {
  return item.kind === 'row' ? { path: item.path, anchor: item.id, focus: item.id } : null;
}

/** The pick reaching toward the item `id`: the nearest row of its own file, never another file's */
export function reach(items: readonly PaneItem[], pick: PanePick, id: string): PanePick {
  const index = items.findIndex((item) => item.id === id);
  const rows = rowIndexes(items, pick.path);
  if (!rows.length || index < 0) return pick;
  const nearest = rows.reduce((best, i) => (Math.abs(i - index) < Math.abs(best - index) ? i : best), rows[0]);
  const focus = items[nearest].id;
  return focus === pick.focus ? pick : { ...pick, focus };
}

/** The rows of the pick, top to bottom */
export function pickedRows(items: readonly PaneItem[], pick: PanePick | null): RowItem[] {
  if (!pick) return [];
  const ends = items.flatMap((item, i) => (item.id === pick.anchor || item.id === pick.focus ? [i] : []));
  if (!ends.length) return [];
  const [from, to] = [ends[0], ends.at(-1)!];
  return items.slice(from, to + 1).filter((item): item is RowItem => item.kind === 'row' && item.path === pick.path);
}

/** The lines the pick names, on the side of its first row: the old side for a removed line, else the new */
export function selectionOf(rows: readonly RowItem[]): LineSelection | null {
  const numbered = rows.map(({ row }) => {
    const side: Side = row.new === null ? 'old' : 'new';
    return { side, n: side === 'old' ? row.old : row.new, text: row.text };
  });
  const first = numbered.find((r) => r.n !== null);
  if (!first) return null;
  const same = numbered.filter(
    (r): r is { side: Side; n: number; text: string } => r.side === first.side && r.n !== null,
  );
  return { side: first.side, lines: [same[0].n, same.at(-1)!.n], quote: same.map((r) => r.text).join('\n') };
}
