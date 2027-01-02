import { parseHunks } from '../diff';
import type { PaneFile, PaneItem } from './pane-items';

/** Where a find matched: the item it is in (a row, a fold holding the line, a file not come yet), the line, and
 * where in the line's text */
export interface FindMatch {
  id: string;
  path: string;
  line: number;
  from: number;
  to: number;
}

/** The query as a pattern: case ignored, any run of whitespace in it matching any run in the text, as the page's
 * find matches; none for a query of only whitespace */
export function findPattern(query: string): RegExp | null {
  const words = query.trim().split(/\s+/).filter(Boolean);
  if (!words.length) return null;
  return new RegExp(words.map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('\\s+'), 'gi');
}

function inLine(text: string, pattern: RegExp, at: Omit<FindMatch, 'from' | 'to'>): FindMatch[] {
  return [...text.matchAll(pattern)].map((m) => ({ ...at, from: m.index, to: m.index + m[0].length }));
}

function patchLines(patch: string): { text: string; line: number }[] {
  return parseHunks(patch).flatMap((h) => {
    let [old, now] = [h.oldStart, h.newStart];
    return h.lines.map(({ op, text }) => {
      const line = op === '-' ? old : now;
      if (op !== '+') old++;
      if (op !== '-') now++;
      return { text, line };
    });
  });
}

function linesOf(file: PaneFile | undefined, from: number, to: number): { text: string; line: number }[] {
  const lines = (file?.text ?? '').split('\n');
  return Array.from({ length: Math.max(0, to - from + 1) }, (_, i) => ({
    text: lines[from + i - 1] ?? '',
    line: from + i,
  }));
}

/** Every match of `query` in the review, in reading order: the rows shown, the lines folded (from the file's text),
 * the rendered blocks' text as a reader sees it, and, for a file not come yet, the lines of its patch */
export function findMatches(items: readonly PaneItem[], files: readonly PaneFile[], query: string): FindMatch[] {
  const pattern = findPattern(query);
  if (!pattern) return [];
  const fileOf = new Map(files.map((f) => [f.path, f]));
  return items.flatMap((item): FindMatch[] => {
    const file = fileOf.get(item.path);
    switch (item.kind) {
      case 'row':
        return inLine(item.row.text, pattern, {
          id: item.id,
          path: item.path,
          line: item.row.new ?? item.row.old ?? 0,
        });
      case 'fold':
        return linesOf(file, item.fold.newFrom, item.fold.newFrom + item.fold.count - 1).flatMap(({ text, line }) =>
          inLine(text, pattern, { id: item.id, path: item.path, line }),
        );
      case 'block':
        return inLine(item.text, pattern, { id: item.id, path: item.path, line: item.from });
      case 'pending':
        return patchLines(file?.patch ?? '').flatMap(({ text, line }) =>
          inLine(text, pattern, { id: item.id, path: item.path, line }),
        );
      default:
        return [];
    }
  });
}
