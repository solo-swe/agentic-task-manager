import type { LineAnnotations, Owner, ViewFile } from '$generated/api';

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

const taskOf = (owner: Owner | null): string | null =>
  owner && typeof owner === 'object' && owner.Task !== undefined ? owner.Task : null;

/** Line `line`'s items in `annotations`: the task that wrote it, then those that changed it before, each once; its
 * rounds and its chains in atm's order, each named as the answer names it. None when the answer doesn't hold the line */
export function lineItems(annotations: LineAnnotations, line: number): LineItems {
  const found = annotations.lines.find((l) => l.line === line);
  if (!found) return { tasks: [], reviews: [], comments: [] };
  const keys = [taskOf(found.owner), ...found.history.map((change) => taskOf(change.owner))];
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

/** The commit a file's new side is annotated at in the view shown: the one atm serves for it (`annotated_at`, the
 * round's own commit: its `after` may be a tree, which has no history), the working copy (null) for a live review's
 * now; undefined where atm serves none (a working or files round, a file deleted), which isn't annotated */
export function annotatedAt(file: ViewFile, now: boolean): string | null | undefined {
  if (now) return null;
  return file.annotated_at ?? undefined;
}

const MARKDOWN_PATH = /\.(md|markdown|mdx)$/i;

/** Whether a file is a document the page renders in Rendered view */
export const isMarkdownPath = (path: string): boolean => MARKDOWN_PATH.test(path);

/** Whether the view's lines can be annotated: some can (`lines`), only in Source view as every file that could is a
 * rendered document (`rendered-only`), or none, as no file's side is a commit (`no-commit`) */
export type AnnotationReach = 'lines' | 'rendered-only' | 'no-commit';

/** How far annotations reach in the view shown, with Rendered view on or off */
export function annotationReach(files: readonly ViewFile[], now: boolean, rendered: boolean): AnnotationReach {
  const sides = files.filter((file) => annotatedAt(file, now) !== undefined);
  if (sides.length === 0) return 'no-commit';
  if (rendered && sides.every((file) => isMarkdownPath(file.path))) return 'rendered-only';
  return 'lines';
}

/** Each file's annotator in the view shown, by its path: its new side read at `annotatedAt`'s commit; none for a file
 * whose side is no commit, nor for a document shown rendered */
export function fileAnnotators(
  files: readonly ViewFile[],
  now: boolean,
  links: LineLinks,
  rendered = false,
): ReadonlyMap<string, FileAnnotator> {
  return new Map(
    files.flatMap((file) => {
      const at = annotatedAt(file, now);
      if (at === undefined || (rendered && isMarkdownPath(file.path))) return [];
      const annotator: FileAnnotator = { load: (line) => links.load(file.path, at, line), open: links.open };
      return [[file.path, annotator] as const];
    }),
  );
}
