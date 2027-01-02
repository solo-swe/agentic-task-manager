import { foldKey } from '../diff';
import type { Chain } from '../types';
import type { PaneItem } from './pane-items';

type RowItem = Extract<PaneItem, { kind: 'row' }>;

const numberOn = (item: RowItem, chain: Chain) => (chain.anchor.side === 'old' ? item.row.old : item.row.new);

const onLines = (item: RowItem, chain: Chain) => {
  const lines = chain.anchor.lines;
  const n = numberOn(item, chain);
  return !!lines && n !== null && n >= lines[0] && n <= lines[1];
};

/** Where the threads sit among the items: the rows any thread is on, and the row each thread starts at, by item id */
export interface ThreadPlaces {
  anchored: ReadonlySet<string>;
  starts: ReadonlyMap<string, readonly Chain[]>;
}

/** Each file's threads placed on its rows, on the side each was made on */
export function threadPlaces(items: readonly PaneItem[], chains: ReadonlyMap<string, readonly Chain[]>): ThreadPlaces {
  const anchored = new Set<string>();
  const starts = new Map<string, Chain[]>();
  for (const item of items) {
    if (item.kind !== 'row') continue;
    for (const chain of chains.get(item.path) ?? []) {
      if (!onLines(item, chain)) continue;
      anchored.add(item.id);
      if (numberOn(item, chain) === chain.anchor.lines![0])
        starts.set(item.id, [...(starts.get(item.id) ?? []), chain]);
    }
  }
  return { anchored, starts };
}

/** The ids of the rows `chain` is on */
export function chainRows(items: readonly PaneItem[], chain: Chain | null): ReadonlySet<string> {
  if (!chain?.anchor.lines) return new Set();
  const path = chain.anchor.path;
  return new Set(
    items.flatMap((item) => (item.kind === 'row' && item.path === path && onLines(item, chain) ? [item.id] : [])),
  );
}

/** The folds hiding a thread's lines, by file, to be opened so every thread is on rows shown */
export function foldsOverThreads(
  items: readonly PaneItem[],
  chains: ReadonlyMap<string, readonly Chain[]>,
): ReadonlyMap<string, ReadonlySet<number>> {
  const open = new Map<string, Set<number>>();
  for (const item of items) {
    if (item.kind !== 'fold') continue;
    const { fold } = item;
    const hides = (chains.get(item.path) ?? []).some((chain) => {
      const lines = chain.anchor.lines;
      if (!lines) return false;
      const from = chain.anchor.side === 'old' ? fold.oldFrom : fold.newFrom;
      return lines[0] <= from + fold.count - 1 && lines[1] >= from;
    });
    if (hides) open.set(item.path, new Set([...(open.get(item.path) ?? []), foldKey(fold)]));
  }
  return open;
}
