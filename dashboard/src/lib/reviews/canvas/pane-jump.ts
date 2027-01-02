import type { PaneItem } from './pane-items';

/** What the keys and buttons between places go to: changes, or threads */
export type JumpKind = 'change' | 'comment';

/** A place a jump lands on: an item, and in a rendered document the line of it (0 for the item itself) */
export interface JumpTarget {
  id: string;
  line: number;
}

/** Where a jump goes from: an item's index, and the line in it (0 for the item itself) */
export interface JumpPlace {
  at: number;
  line: number;
}

type BlockItem = Extract<PaneItem, { kind: 'block' }>;

const changed = (item: PaneItem) =>
  (item.kind === 'row' && item.row.kind !== 'context') ||
  (item.kind === 'pair' && (item.old?.row.kind === 'removed' || item.new?.row.kind === 'added')) ||
  (item.kind === 'block' && item.changed);

const itself = (id: string): JumpTarget[] => [{ id, line: 0 }];

/** The places a jump can land on, in order: the first item of each run of changed lines, or each item a thread starts
 * in (`threaded`, by item id); in a rendered document, the first line of each of its changes (`changesIn`); a file
 * not come yet stands for what it holds (any change, or a thread when its path is in `withThreads`) */
export function jumpTargets(
  items: readonly PaneItem[],
  kind: JumpKind,
  threaded: ReadonlySet<string>,
  withThreads: ReadonlySet<string>,
  changesIn: (block: BlockItem) => readonly number[] = () => [],
): JumpTarget[] {
  return items.flatMap((item, i) => {
    if (item.kind === 'pending') return kind === 'change' || withThreads.has(item.path) ? itself(item.id) : [];
    if (kind === 'comment') return threaded.has(item.id) ? itself(item.id) : [];
    const lines = item.kind === 'block' && item.changed ? changesIn(item) : [];
    if (lines.length) return lines.map((line) => ({ id: item.id, line }));
    const before = items[i - 1];
    const starts = changed(item) && !(before && before.path === item.path && changed(before));
    return starts ? itself(item.id) : [];
  });
}

/** The first line of each run of `lines` (changed lines, in any order): a run goes on over a gap of at most one
 * line, the blank line between two paragraphs */
export function runStarts(lines: Iterable<number>): number[] {
  const sorted = [...lines].sort((a, b) => a - b);
  return sorted.filter((line, i) => i === 0 || line - sorted[i - 1] > 2);
}

/** The target after the place `from` (at it too when `from` is only where the pane begins, `inclusive`), or the one
 * before it going `back`; none past the ends */
export function nextTarget(
  indexOf: ReadonlyMap<string, number>,
  targets: readonly JumpTarget[],
  from: JumpPlace,
  back: boolean,
  inclusive: boolean,
): JumpTarget | null {
  const order = (a: JumpPlace, b: JumpPlace) => a.at - b.at || a.line - b.line;
  const placed = targets
    .map((target) => ({ target, place: { at: indexOf.get(target.id) ?? -1, line: target.line } }))
    .filter((t) => t.place.at >= 0);
  if (back) return placed.filter((t) => order(t.place, from) < 0).at(-1)?.target ?? null;
  return placed.find((t) => (inclusive ? order(t.place, from) >= 0 : order(t.place, from) > 0))?.target ?? null;
}
