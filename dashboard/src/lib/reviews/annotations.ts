// What is behind a line, on the review page (ATM-1133, review-page-design §6): with Annotations on, a line under the
// pointer shows a button for each kind of thing behind it (the tasks that wrote it, the review rounds it went
// through, the comments on it), each only when it has one. A button opens its one item at once, else a list of them.
import type { LineAnnotations, LineOwner, ViewFile } from './types';

/** What a line's button opens, in a tab of its own: a task's page, a review at a round, a comment in its review */
export type LineTarget =
  | { kind: 'task'; key: string }
  | { kind: 'review'; review: string; round: number }
  | { kind: 'comment'; review: string; chain: string };

/** One item behind a line, as its list shows it: its label (`ATM-7`, `CR-2 round 1`, `CR-2 c1`) and what it says
 * (a name, a title, an author and a first line), text, never markup */
export interface LineItem {
  target: LineTarget;
  label: string;
  detail: string;
  /** A comment's chain resolved: shown so */
  resolved?: boolean;
}

/** A line's items, by kind; a kind with none has no button */
export interface LineItems {
  tasks: LineItem[];
  reviews: LineItem[];
  comments: LineItem[];
}

/** What the page's host does for the buttons: reads a line's annotation, opens an item */
export interface LineLinks {
  /** What is behind line `line` of `path`, as commit `at` has the file, else the working copy's; null when atm can't
   * say (the line isn't in git, a read failed) */
  load: (path: string, at: string | null, line: number) => Promise<LineAnnotations | null>;
  open: (target: LineTarget) => void;
}

/** One file's new side as the diff asks of it: what is behind its line `line` (its number on that side), and opening
 * an item */
export interface FileAnnotator {
  load: (line: number) => Promise<LineAnnotations | null>;
  open: (target: LineTarget) => void;
}

const taskOf = (owner: LineOwner | null | undefined): string | null =>
  owner && typeof owner === 'object' && 'Task' in owner ? owner.Task : null;

/** Line `line`'s items in `annotations`: the task that wrote it, then those that changed it before, each once; its
 * rounds and its chains in atm's order, each named as the answer names it. None when the answer doesn't hold the line */
export function lineItems(annotations: LineAnnotations, line: number): LineItems {
  const found = annotations.lines.find((l) => l.line === line);
  if (!found) return { tasks: [], reviews: [], comments: [] };
  const keys = [taskOf(found.owner), ...(found.history ?? []).map((change) => taskOf(change.owner))];
  const tasks = [...new Set(keys.filter((key): key is string => !!key))].map((key) => ({
    target: { kind: 'task', key } as const,
    label: key,
    detail: annotations.tasks.find((t) => t.key === key)?.name ?? '',
  }));
  const reviews = found.reviews.map(({ review, round }) => ({
    target: { kind: 'review', review, round } as const,
    label: `${review} round ${round}`,
    detail: annotations.reviews.find((r) => r.review === review)?.title ?? '',
  }));
  const comments = found.chains.map(({ chain: { review, chain } }) => {
    const said = annotations.comments.find((c) => c.review === review && c.chain === chain);
    return {
      target: { kind: 'comment', review, chain } as const,
      label: `${review} ${chain}`,
      detail: said ? `${said.author}: ${said.excerpt}` : '',
      resolved: said?.resolved ?? undefined,
    };
  });
  return { tasks, reviews, comments };
}

/** Whether a line has anything behind it to show */
export const hasItems = (items: LineItems): boolean =>
  items.tasks.length + items.reviews.length + items.comments.length > 0;

/** The commit a file's new side is annotated at in the view shown: the round's own commit (a range, commits or commit
 * round's `after`), the working copy (null) for a live review's now; undefined where its side is no commit (a working
 * or files round's tree), which isn't annotated */
export function annotatedAt(file: ViewFile, now: boolean, kind: string | undefined): string | null | undefined {
  if (now) return null;
  if (!file.after || !(kind === 'range' || kind === 'commits' || kind === 'commit')) return undefined;
  return file.after;
}

/** Each file's annotator in the view shown, by its path: its new side read at `annotatedAt`'s commit; none for a file
 * whose side is no commit */
export function fileAnnotators(
  files: readonly ViewFile[],
  now: boolean,
  kind: string | undefined,
  links: LineLinks,
): ReadonlyMap<string, FileAnnotator> {
  return new Map(
    files.flatMap((file) => {
      const at = annotatedAt(file, now, kind);
      if (at === undefined) return [];
      const annotator: FileAnnotator = { load: (line) => links.load(file.path, at, line), open: links.open };
      return [[file.path, annotator] as const];
    }),
  );
}
