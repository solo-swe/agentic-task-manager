import type { Side } from '$generated/api';
import {
  finalBlocks,
  parseHunks,
  splitBlocks,
  unifiedBlocks,
  type Fold,
  type Hunk,
  type SplitRow,
  type UnifiedRow,
} from '../diff';

/** A line of the pane: of one layout's column, or of both; in split view, its `column`, and its line's number on the
 * other side when it is the same line there */
export type RowItem = {
  kind: 'row';
  id: string;
  path: string;
  row: UnifiedRow;
  column?: Side;
  twin?: number | null;
};

/** One thing the canvas pane shows, in the order it shows them; `id` stays the same through every change of the pane */
export type PaneItem =
  | { kind: 'head'; id: string; path: string }
  | RowItem
  | { kind: 'pair'; id: string; path: string; old: RowItem | null; new: RowItem | null }
  | { kind: 'fold'; id: string; path: string; fold: Fold }
  | { kind: 'pending'; id: string; path: string; lines: number }
  | { kind: 'block'; id: string; path: string; from: number; to: number; changed: boolean; text: string }
  | { kind: 'binary'; id: string; path: string; image: boolean }
  | { kind: 'gap'; id: string; path: string };

/** A rendered document's top-level block: its first and last line, and the text a reader sees of it */
export interface PaneBlock {
  from: number;
  to: number;
  text: string;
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
  /** A file with no lines to show: an image, shown as pictures, or another binary file, listed only */
  binary?: 'image' | 'other';
}

export type PaneLayout = 'unified' | 'final' | 'split';

const rowId = (path: string, row: UnifiedRow) =>
  `${path}#${row.new !== null ? `n${row.new}` : `o${row.old}`}${row.kind === 'removed' ? '-' : ''}`;

function pairOf(path: string, r: SplitRow): PaneItem {
  const id = `${path}#${r.new !== null ? `n${r.new}` : `o${r.old}-`}`;
  const same = r.kind === 'context';
  const old: RowItem | null =
    r.old === null
      ? null
      : {
          kind: 'row',
          id: `${id}<old`,
          path,
          column: 'old',
          twin: same ? r.new : null,
          row: { kind: same ? 'context' : 'removed', old: r.old, new: null, text: r.oldText ?? '' },
        };
  const added: RowItem | null =
    r.new === null
      ? null
      : {
          kind: 'row',
          id: `${id}>new`,
          path,
          column: 'new',
          twin: same ? r.old : null,
          row: { kind: same ? 'context' : 'added', old: null, new: r.new, text: r.newText ?? '' },
        };
  return { kind: 'pair', id, path, old, new: added };
}

/** The items with each split row's two lines in its place, old first: the list the lines are picked, selected and
 * found in */
export function flatRows(items: readonly PaneItem[]): PaneItem[] {
  return items.flatMap((item) =>
    item.kind === 'pair' ? [item.old, item.new].filter((r): r is RowItem => r !== null) : [item],
  );
}

/** The items with only `column`'s lines of each split row: the list a pick or a selection in that column reaches over */
export function columnRows(items: readonly PaneItem[], column: Side): PaneItem[] {
  return items.flatMap((item) => (item.kind === 'pair' ? (item[column] ? [item[column]] : []) : [item]));
}

/** The pane's item each line is placed in, by the line's id: a split row's lines in their pair */
export function placesOf(items: readonly PaneItem[]): ReadonlyMap<string, string> {
  return new Map(
    items.flatMap((item) =>
      item.kind === 'pair'
        ? [item.old, item.new].flatMap((r) => (r ? [[r.id, item.id] as const] : []))
        : [[item.id, item.id] as const],
    ),
  );
}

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

const sameFile = (a: PaneFile, b: PaneFile) =>
  a.patch === b.patch &&
  a.text === b.text &&
  a.loaded === b.loaded &&
  a.changed === b.changed &&
  a.blocks === b.blocks &&
  a.binary === b.binary;

/** `paneItems`, a file's items made again only when the file, its folds open or the layout change: a file coming
 * costs its own items, and the others stay the same objects */
export function keptPaneItems(): (
  files: readonly PaneFile[],
  layout: PaneLayout,
  open: ReadonlyMap<string, ReadonlySet<number>>,
) => PaneItem[] {
  const kept = new Map<string, { file: PaneFile; layout: PaneLayout; open: unknown; items: PaneItem[] }>();
  return (files, layout, open) =>
    files.flatMap((file) => {
      const opened = open.get(file.path);
      const had = kept.get(file.path);
      if (had && had.layout === layout && had.open === opened && sameFile(had.file, file)) return had.items;
      const made = paneItems([file], layout, open);
      kept.set(file.path, { file, layout, open: opened, items: made });
      return made;
    });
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
    if (file.binary) {
      const binary: PaneItem = {
        kind: 'binary',
        id: `${file.path}#binary`,
        path: file.path,
        image: file.binary === 'image',
      };
      return [head, binary, gap];
    }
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
        text: b.text,
        changed: Array.from({ length: b.to - b.from + 1 }, (_, i) => b.from + i).some((n) => added.has(n)),
      }));
      return [head, ...rendered, gap];
    }
    if (layout === 'split') {
      const body = splitBlocks(hunks, file.text, open.get(file.path)).flatMap((block): PaneItem[] =>
        block.type === 'fold'
          ? [{ kind: 'fold', id: `${file.path}#fold${block.fold.newFrom}`, path: file.path, fold: block.fold }]
          : block.rows.map((row) => pairOf(file.path, row)),
      );
      return [head, ...body, gap];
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
