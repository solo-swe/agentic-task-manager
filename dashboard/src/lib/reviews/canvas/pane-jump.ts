import type { PaneItem } from './pane-items';

/** What the keys and buttons between places go to: changes, or threads */
export type JumpKind = 'change' | 'comment';

const changed = (item: PaneItem) =>
  (item.kind === 'row' && item.row.kind !== 'context') ||
  (item.kind === 'pair' && (item.old?.row.kind === 'removed' || item.new?.row.kind === 'added')) ||
  (item.kind === 'block' && item.changed);

/** The items a jump can land on, in order: the first item of each run of changed lines, or each item a thread starts
 * in (`threaded`, by item id); a file not come yet stands for what it holds (any change, or a thread when its path is
 * in `withThreads`) */
export function jumpTargets(
  items: readonly PaneItem[],
  kind: JumpKind,
  threaded: ReadonlySet<string>,
  withThreads: ReadonlySet<string>,
): string[] {
  return items.flatMap((item, i) => {
    if (item.kind === 'pending') return kind === 'change' || withThreads.has(item.path) ? [item.id] : [];
    if (kind === 'comment') return threaded.has(item.id) ? [item.id] : [];
    const before = items[i - 1];
    const starts = changed(item) && !(before && before.path === item.path && changed(before));
    return starts ? [item.id] : [];
  });
}

/** The target after the item at index `from` (at it too when `from` is only where the pane begins, `inclusive`), or
 * the one before it going `back`; none past the ends */
export function nextTarget(
  indexOf: ReadonlyMap<string, number>,
  targets: readonly string[],
  from: number,
  back: boolean,
  inclusive: boolean,
): string | null {
  const placed = targets.map((id) => ({ id, at: indexOf.get(id) ?? -1 })).filter((t) => t.at >= 0);
  if (back) return placed.filter((t) => t.at < from).at(-1)?.id ?? null;
  return placed.find((t) => (inclusive ? t.at >= from : t.at > from))?.id ?? null;
}
