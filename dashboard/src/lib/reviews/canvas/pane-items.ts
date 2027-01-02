import { finalBlocks, parseHunks, unifiedBlocks, type Fold, type Hunk, type UnifiedRow } from '../diff';

/** One thing the canvas pane shows, in the order it shows them; `id` stays the same through every change of the pane */
export type PaneItem =
  | { kind: 'head'; id: string; path: string }
  | { kind: 'row'; id: string; path: string; row: UnifiedRow }
  | { kind: 'fold'; id: string; path: string; fold: Fold }
  | { kind: 'pending'; id: string; path: string; lines: number }
  | { kind: 'block'; id: string; path: string; from: number; to: number; changed: boolean }
  | { kind: 'gap'; id: string; path: string };

/** A rendered document's top-level block: its first and last line */
export interface PaneBlock {
  from: number;
  to: number;
}

/** A file of the review as the pane knows it: its patch once asked for, its text after the change once it has come,
 * how many lines it changes, to stand for it until then, and its blocks when it is shown rendered */
export interface PaneFile {
  path: string;
  patch: string | null;
  text: string | null;
  loaded: boolean;
  changed: number;
  blocks?: readonly PaneBlock[] | null;
}

export type PaneLayout = 'unified' | 'final';

const rowId = (path: string, row: UnifiedRow) =>
  `${path}#${row.new !== null ? `n${row.new}` : `o${row.old}`}${row.kind === 'removed' ? '-' : ''}`;

function addedLines(hunk: Hunk): number[] {
  const lines: number[] = [];
  let n = hunk.newStart;
  for (const { op } of hunk.lines) {
    if (op === '-') continue;
    if (op === '+') lines.push(n);
    n++;
  }
  return lines;
}

function patchLines(patch: string | null, changed: number): number {
  return patch === null ? changed : parseHunks(patch).reduce((n, h) => n + h.lines.length, 0);
}

/** Every item of the pane: each file's head, its rows and folds once it has come (until then one item standing for
 * its lines), and a gap after it; a fold `open` holds, by its file and its key, is its lines */
export function paneItems(
  files: readonly PaneFile[],
  layout: PaneLayout,
  open: ReadonlyMap<string, ReadonlySet<number>> = new Map(),
): PaneItem[] {
  return files.flatMap((file): PaneItem[] => {
    const head: PaneItem = { kind: 'head', id: `${file.path}#head`, path: file.path };
    const gap: PaneItem = { kind: 'gap', id: `${file.path}#gap`, path: file.path };
    if (!file.loaded || file.patch === null) {
      const lines = patchLines(file.patch, file.changed);
      return [head, { kind: 'pending', id: `${file.path}#pending`, path: file.path, lines }, gap];
    }
    const hunks = parseHunks(file.patch);
    if (file.blocks) {
      const added = new Set(hunks.flatMap(addedLines));
      const rendered = file.blocks.map((b): PaneItem => ({
        kind: 'block',
        id: `${file.path}#b${b.from}`,
        path: file.path,
        from: b.from,
        to: b.to,
        changed: Array.from({ length: b.to - b.from + 1 }, (_, i) => b.from + i).some((n) => added.has(n)),
      }));
      return [head, ...rendered, gap];
    }
    const blocks =
      layout === 'final' ? finalBlocks(hunks, file.text) : unifiedBlocks(hunks, file.text, open.get(file.path));
    const body = blocks.flatMap((block): PaneItem[] =>
      block.type === 'fold'
        ? [{ kind: 'fold', id: `${file.path}#fold${block.fold.newFrom}`, path: file.path, fold: block.fold }]
        : block.rows.map((row) => ({ kind: 'row', id: rowId(file.path, row), path: file.path, row })),
    );
    return [head, ...body, gap];
  });
}
