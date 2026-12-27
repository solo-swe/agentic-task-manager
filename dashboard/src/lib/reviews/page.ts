import type { ChainComments, ReviewChange, ReviewLines, ReviewPage, ShownChain, ViewFile } from '$generated/api';
import type { ChangeResult } from '../api/review-changes';
import { elapsedIn } from '../format';
import { STATUS_LABELS, type Chain, type PlacedChain, type ReviewComment, type ReviewEntry } from './types';

/** How many days a decided review stays among the recent ones, before *Older* (ATM-610) */
export const RECENT_DAYS = 5;

/** A group of the unfiltered reviews list (ATM-610), in the order the list shows them */
export interface ReviewGroup {
  id: 'waiting' | 'commented' | 'sent-back' | 'others' | 'recent' | 'older';
  title: string;
  entries: ReviewEntry[];
}

const DAY_MS = 86_400_000;
const time = (at: string | null | undefined) => (at ? Date.parse(at) : NaN);
const latestFirst = (a: ReviewEntry, b: ReviewEntry) => b.review.updated.localeCompare(a.review.updated);

/**
 * The unfiltered list in groups (ATM-610), each review in the first it fits, empty groups left out:
 * 1. *Waiting for your review*: waiting or live, needing you; the longest waiting first (since its latest round);
 * 2. *With open comments*: the rest with open comments, the latest activity first;
 * 3. *Sent back*: changes requested, waiting on their author, the latest first;
 * 4. *Waiting on others*: the rest not decided yet (a draft, or waiting on someone else), the latest first, so no
 *    review is left out;
 * 5. *Recently decided*: approved or closed in the last [`RECENT_DAYS`], the latest first;
 * 6. *Older*: decided before that, the latest first (folded by the list).
 */
export function groupReviews(entries: ReviewEntry[], now: number): ReviewGroup[] {
  const groups: ReviewGroup[] = [
    { id: 'waiting', title: 'Waiting for your review', entries: [] },
    { id: 'commented', title: 'With open comments', entries: [] },
    { id: 'sent-back', title: 'Sent back', entries: [] },
    { id: 'others', title: 'Waiting on others', entries: [] },
    { id: 'recent', title: 'Recently decided', entries: [] },
    { id: 'older', title: 'Older', entries: [] },
  ];
  const into = (id: ReviewGroup['id'], entry: ReviewEntry) => groups.find((g) => g.id === id)!.entries.push(entry);
  for (const entry of entries) {
    const status = entry.review.status;
    const decided = entry.ended;
    if (entry.needs_you && (status === 'waiting' || status === 'live')) into('waiting', entry);
    else if (entry.open > 0) into('commented', entry);
    else if (status === 'changes_requested') into('sent-back', entry);
    else if (!decided) into('others', entry);
    else if (now - time(entry.review.updated) <= RECENT_DAYS * DAY_MS) into('recent', entry);
    else into('older', entry);
  }
  for (const group of groups) {
    if (group.id === 'waiting') {
      const since = (e: ReviewEntry) => time(e.waiting_since ?? e.review.updated);
      group.entries.sort((a, b) => (since(a) || Infinity) - (since(b) || Infinity));
    } else group.entries.sort(latestFirst);
  }
  return groups.filter((g) => g.entries.length);
}

/** Several projects' reviews as one list (ATM-575, the overview's Reviews): each tagged with its project, the latest
 * activity first, as one project's list is */
export function mergeProjectReviews(
  lists: { project: { id: string; name: string }; entries: ReviewEntry[] }[],
): ReviewEntry[] {
  return lists.flatMap(({ project, entries }) => entries.map((e) => ({ ...e, project }))).sort(latestFirst);
}

/** How long a review has waited, in words: "under an hour", "5 hours", "1 day", "3 days" (ATM-610), in its largest
 * unit as every wait is (ATM-911) */
export function waitedFor(since: string, now: number): string {
  const elapsed = elapsedIn((now - Date.parse(since)) / 1000);
  if (!elapsed || elapsed.unit === 'minute') return 'under an hour';
  return `${elapsed.count} ${elapsed.unit}${elapsed.count === 1 ? '' : 's'}`;
}

/** A row of the file tree: a folder (its path, how deep) or a file of the view */
export type TreeRow =
  | { kind: 'folder'; path: string; name: string; depth: number }
  | { kind: 'file'; file: ViewFile; name: string; depth: number };

/** The files as a tree: folders before their files, each level sorted, a folder shown once */
export function fileTree(files: ViewFile[]): TreeRow[] {
  const rows: TreeRow[] = [];
  const shown = new Set<string>();
  const sorted = [...files].sort((a, b) => {
    const [da, db] = [a.path.split('/'), b.path.split('/')];
    for (let i = 0; i < Math.min(da.length, db.length); i++) {
      const lastA = i === da.length - 1 && !a.submodule;
      const lastB = i === db.length - 1 && !b.submodule;
      if (lastA !== lastB) return lastA ? 1 : -1;
      if (da[i] !== db[i]) return da[i] < db[i] ? -1 : 1;
    }
    return da.length - db.length;
  });
  for (const file of sorted) {
    const parts = file.path.split('/');
    for (let depth = 0; depth < parts.length - 1; depth++) {
      const path = parts.slice(0, depth + 1).join('/');
      if (shown.has(path)) continue;
      shown.add(path);
      rows.push({ kind: 'folder', path, name: parts[depth], depth });
    }
    rows.push({ kind: 'file', file, name: parts.at(-1) ?? file.path, depth: parts.length - 1 });
    if (file.submodule) shown.add(file.path);
  }
  return rows;
}

/** The files in the tree's order, top to bottom (ATM-596): the order of the diffs, of moving between files and of
 * everything else the page lists files in, so the right side reads as the tree does */
export function treeOrder(files: ViewFile[]): ViewFile[] {
  return fileTree(files).flatMap((row) => (row.kind === 'file' ? [row.file] : []));
}

/** Which files the page shows (ATM-1129): *This review*'s, those its tasks changed (one atm can't say of is the
 * review's), or *Everything in the range* */
export type FileScope = 'review' | 'range';

/** Whether `file` is the review's own: atm says so, or doesn't know whose its lines are */
export const inReview = (file: ViewFile): boolean => file.review_lines?.in_review ?? true;

/** The files of `scope`, in their order */
export function scopedFiles(files: ViewFile[], scope: FileScope): ViewFile[] {
  return scope === 'range' ? files : files.filter(inReview);
}

/** Whether the scope tells files apart: the range holds a file the review's tasks didn't change */
export function hasOthers(files: readonly ViewFile[]): boolean {
  return files.some((f) => !inReview(f));
}

/** The lines another task wrote, among `lines`, by their index (ATM-1129): a changed line not in `ours`, an added or
 * changed one by its number after, a removed or changed one by its number before. None when `ours` is unknown */
export function otherLines(
  lines: readonly { old: number | null; new: number | null; kind: string }[],
  ours: ReviewLines | undefined,
): Set<number> {
  const others = new Set<number>();
  if (!ours) return others;
  const [added, deleted] = [new Set(ours.added), new Set(ours.deleted)];
  lines.forEach((line, i) => {
    if (line.kind === 'context' || line.kind === 'pad') return;
    const isOurs =
      (line.kind !== 'removed' && line.new !== null && added.has(line.new)) ||
      (line.kind !== 'added' && line.old !== null && deleted.has(line.old));
    if (!isOurs) others.add(i);
  });
  return others;
}

const rowPath = (row: TreeRow) => (row.kind === 'folder' ? row.path : row.file.path);

const inside = (path: string, folder: string) => path.startsWith(folder + '/');

/** The rows shown with some folders collapsed (ATM-595): a collapsed folder's row stays, what is inside it hides */
export function shownRows(rows: TreeRow[], collapsed: ReadonlySet<string>): TreeRow[] {
  if (!collapsed.size) return rows;
  return rows.filter((row) => {
    const path = rowPath(row);
    for (const folder of collapsed) if (inside(path, folder)) return false;
    return true;
  });
}

/** Every folder of the tree, by path */
export function treeFolders(rows: TreeRow[]): string[] {
  return rows.flatMap((row) => (row.kind === 'folder' ? [row.path] : []));
}

/** The folders collapsed, with those on the way to `path` opened, so its row is shown; the same set if none was */
export function openedTo(collapsed: ReadonlySet<string>, path: string): ReadonlySet<string> {
  const on = [...collapsed].filter((folder) => inside(path, folder));
  if (!on.length) return collapsed;
  return new Set([...collapsed].filter((folder) => !on.includes(folder)));
}

/** The files under a folder, at any depth */
export function filesIn(rows: TreeRow[], folder: string): ViewFile[] {
  return rows.flatMap((row) => (row.kind === 'file' && inside(row.file.path, folder) ? [row.file] : []));
}

/** How many lines a file's patch adds and removes (its hunks' lines, not its headers) */
export function lineCounts(patch: string): FileTotals {
  let added = 0;
  let removed = 0;
  let inHunk = false;
  for (const line of patch.split('\n')) {
    if (line.startsWith('@@')) inHunk = true;
    else if (line.startsWith('diff --git ')) inHunk = false;
    else if (inHunk && line.startsWith('+')) added++;
    else if (inHunk && line.startsWith('-')) removed++;
  }
  return { added, removed };
}

/** The lines a patch, or a round's files together, add and remove */
export interface FileTotals {
  added: number;
  removed: number;
}

/** The lines `files` add and remove together: the Overview's Changes and the tree's head */
export function fileTotals(files: readonly { patch: string }[]): FileTotals {
  return files.reduce(
    (sum, f) => {
      const c = lineCounts(f.patch);
      return { added: sum.added + c.added, removed: sum.removed + c.removed };
    },
    { added: 0, removed: 0 },
  );
}

/** The view's sides that are a files round's tree, each with the files it holds (ATM-1105): round N's side (`after`)
 * when N is a files round, and round M's (`before`) when the view is since a files round M. A range round's commit
 * holds every file, so it isn't listed */
export function filesRoundTrees(page: Pick<ReviewPage, 'rounds' | 'view'>): Map<string, string[]> {
  const trees = new Map<string, string[]>();
  const add = (number: number | null, side: 'before' | 'after') => {
    const round = page.rounds.find((r) => r.number === number);
    if (round?.kind.kind !== 'files') return;
    const paths = (round.files ?? []).map((f) => f.path);
    for (const file of page.view.files) {
      const revision = file[side];
      if (revision) trees.set(revision, paths);
    }
  };
  add(page.view.round, 'after');
  add(page.view.against, 'before');
  return trees;
}

/** A round's own note, as the page lists it (ATM-1115) */
export interface RoundNote {
  round: number;
  note: string;
  by: string;
  at: string;
}

/** Whose turn it is on a review, in words (ATM-1136): a sign of where it stands, never a gate (docs/review-page-design.md
 * §1). Ended, its end; else the reader when atm says it needs them, its author once changes were asked for, its
 * reviewers while it waits */
export function turnOf(page: Pick<ReviewPage, 'review' | 'needs_you'>): string {
  const { status, author, reviewers } = page.review;
  if (status === 'approved' || status === 'closed' || status === 'live' || status === 'draft')
    return STATUS_LABELS[status];
  if (page.needs_you) return 'Waiting on you';
  if (status === 'changes_requested') return `Waiting on ${author ?? 'its author'}`;
  return reviewers.length ? `Waiting on ${reviewers.join(', ')}` : 'Waiting on a reviewer';
}

/** Round `round`'s note, none when it has none (or one that says nothing) */
export function roundNote(page: Pick<ReviewPage, 'rounds'>, round: number): RoundNote | null {
  const found = page.rounds.find((r) => r.number === round);
  const note = found?.note?.trimEnd();
  return found && note?.trim() ? { round: found.number, note, by: found.by, at: found.at } : null;
}

/** What a folded note shows of itself: its first line that says something, as plain text: without the Markdown that
 * starts it (a heading's, a list's or a quote's marks), a link or an image as its text, and emphasis and code marks
 * left out */
export function noteFirstLine(note: string): string {
  for (const line of note.split('\n')) {
    const text = line
      .replace(/^\s*(?:[-*_]\s*){3,}$/, '')
      .replace(/^\s*(?:#{1,6}\s+|>\s?|[*+-]\s+|\d+[.)]\s+)*/, '')
      .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
      .replace(/(\*\*|\*|`)(\S(?:.*?\S)?)\1/g, '$2')
      .replace(/(^|\W)(__|_)(\S(?:.*?\S)?)\2(?=\W|$)/g, '$1$3')
      .trim();
    if (text) return text;
  }
  return '';
}

const onFile = (c: PlacedChain, file: ViewFile) => {
  const path = c.path ?? c.anchor.path;
  return path === file.path || (file.old_path !== file.path && path === file.old_path);
};

/** A file's chains as the diff viewer places them: those the view holds (ATM-725, atm's `in_view`), at their lines in
 * the round shown (a drifted one at its last place), a whole file's anywhere. A drifted one with no place there
 * (outdated, or lost: ATM-1130) isn't a whole file's: it is listed by `driftedOf`, linking to where it was made */
export function chainsOf(chains: PlacedChain[], file: ViewFile): Chain[] {
  return chains
    .filter((c) => c.in_view && onFile(c, file) && !(c.drifted && !c.placed))
    .map((c) => ({ id: c.id, comments: c.comments, anchor: { ...c.anchor, path: file.path, lines: c.placed } }));
}

/** A file's chains made on a round the view doesn't hold (ATM-725): listed with the round they are on, not placed */
export function elsewhereOf(chains: PlacedChain[], file: ViewFile): PlacedChain[] {
  return chains.filter((c) => !c.in_view && onFile(c, file));
}

/** The chains of the review as a whole (on no file) */
export function reviewChains(chains: PlacedChain[]): PlacedChain[] {
  return chains.filter((c) => !c.anchor.path);
}

/** A file's drifted chains: their text is gone from the round shown, and they link to where they were made */
export function driftedOf(chains: PlacedChain[], file: ViewFile): PlacedChain[] {
  return chains.filter((c) => c.in_view && c.drifted && onFile(c, file));
}

/** Whether a chain is open, as atm's rules count it: one of its top-level comments has its box unticked. A poke has no
 * box (`resolved` null, ATM-611), so a chain of pokes is never open, and never keeps the review from an approval */
export function isOpen(chain: Chain): boolean {
  return chain.comments.some((c) => c.resolved === false);
}

/** A thread at a glance, as the threads sidebar shows it collapsed (docs/review-page-design.md §5, ATM-1137) */
export interface ThreadGist {
  /** Who began it */
  author: string;
  /** When it was begun */
  at: string;
  /** Its first comment's first line, its Markdown taken off */
  firstLine: string;
  /** Every comment after the first, replies to replies too */
  replies: number;
  /** Open, and its latest comment someone else's: an answer of yours is due */
  waitsOnYou: boolean;
}

/** Thread `chain`'s gist for reader `you`; none for a chain with no comment */
export function threadGist(chain: Chain, you: string): ThreadGist | null {
  const first = chain.comments[0];
  if (!first) return null;
  const all = (list: ReviewComment[]): ReviewComment[] => list.flatMap((c) => [c, ...all(c.replies)]);
  const sent = all(chain.comments).filter((c) => !c.draft);
  const latest = sent.reduce<ReviewComment | null>(
    (last, c) => (!last || Date.parse(c.at) >= Date.parse(last.at) ? c : last),
    null,
  );
  return {
    author: first.author,
    at: first.at,
    firstLine: noteFirstLine(first.body),
    replies: all(chain.comments).length - 1,
    waitsOnYou: isOpen(chain) && !!latest && latest.author !== you,
  };
}

/** Whether a chain is resolved: a box ticked, and none left open (a chain of pokes is neither) */
export function isResolved(chain: Chain): boolean {
  return chain.comments.some((c) => c.resolved === true) && !isOpen(chain);
}

/** The page with comment `comment` resolved or reopened (ATM-787: shown as soon as it is clicked, before atm answers):
 * only a top-level comment with a box (`resolved` not null); the page as it is when no such comment is on it */
export function withResolved(page: ReviewPage, comment: string, resolved: boolean): ReviewPage {
  const found = page.chains.some((chain) => chain.comments.some((c) => c.id === comment && c.resolved !== null));
  if (!found) return page;
  return {
    ...page,
    chains: page.chains.map((chain) =>
      chain.comments.some((c) => c.id === comment)
        ? { ...chain, comments: chain.comments.map((c) => (c.id === comment ? { ...c, resolved } : c)) }
        : chain,
    ),
  };
}

/** The `change` in a change's answer, or null: none (an older atm), or not one */
export function reviewChangeOf(body: Record<string, unknown>): ReviewChange | null {
  const change = body.change as Partial<ReviewChange> | undefined;
  return change && typeof change === 'object' && change.review && change.can ? (change as ReviewChange) : null;
}

/** The page with `change` applied (what a change to a review left its page showing, as atm answers a comment's reply,
 * resolve or edit, ATM-982), so it shows it without reading the review again: a chain it shows keeps its place;
 * a new one made on the round shown is placed as atm places it there (`rounds::place`: at its lines, a file's or the
 * review's nowhere; never drifted, and in the view). Null for a new chain on another round, or on a live review's
 * working copy (a comment there makes it a round): only a read of the page says where it is */
export function withChange(page: ReviewPage, change: ReviewChange): ReviewPage | null {
  const { chain } = change;
  const known = !chain || page.chains.some((c) => c.id === chain.id);
  if (chain && !known && (page.view.now || chain.anchor.round !== page.view.round)) return null;
  const placed = (made: ChainComments): ShownChain => ({
    ...made,
    placed: made.anchor.path ? made.anchor.lines : null,
    drifted: null,
    in_view: true,
  });
  return {
    ...page,
    review: change.review,
    version: change.version,
    needs_you: change.needs_you,
    can: change.can,
    chains: !chain
      ? page.chains
      : known
        ? page.chains.map((c) => (c.id === chain.id ? { ...c, anchor: chain.anchor, comments: chain.comments } : c))
        : [...page.chains, placed(chain)],
  };
}

/** A change shown at once (ATM-787): the page `apply` makes of it is shown, then `send` asks atm; refused, the page is
 * put back as it was, unless something newer has been shown since (a reload's answer), which is kept. What atm said */
export async function optimistic<P>(
  page: { get(): P; set(next: P): void },
  apply: (shown: P) => P,
  send: () => Promise<ChangeResult>,
): Promise<ChangeResult> {
  const before = page.get();
  const after = apply(before);
  page.set(after);
  const result = await send();
  if (!result.ok && page.get() === after) page.set(before);
  return result;
}

/** Which chains the Comments tab lists */
export type ChainFilter = 'all' | 'open' | 'resolved';

/** The chains a filter keeps, in their order */
export function filterChains<C extends Chain>(chains: C[], filter: ChainFilter): C[] {
  return filter === 'all' ? chains : chains.filter(filter === 'open' ? isOpen : isResolved);
}

/** A place in the review's files: a file and the first line there (none for the file as a whole) */
export interface FilePlace {
  path: string;
  line: number | null;
}

const placeOf = (c: PlacedChain): FilePlace => ({
  path: c.anchor.path ?? '',
  line: (c.placed ?? c.drifted?.lines ?? c.anchor.lines)?.[0] ?? null,
});

function comparePlaces(a: FilePlace, b: FilePlace, files: readonly string[]): number {
  const at = (path: string) => {
    const i = files.indexOf(path);
    return i < 0 ? files.length : i;
  };
  return at(a.path) - at(b.path) || (a.line ?? 0) - (b.line ?? 0);
}

/** The chains in the documents' order (ATM-1375): by file, in `files`' order (the tree's), then by line, a chain on a
 * file as a whole first; chains at one place keep their order */
export function inDocumentOrder<C extends PlacedChain>(chains: readonly C[], files: readonly string[]): C[] {
  return [...chains].sort((a, b) => comparePlaces(placeOf(a), placeOf(b), files));
}

/** Where a new thread at `place` goes among `chains`, which are in the documents' order: after those at or before it */
export function placeAmong(chains: readonly PlacedChain[], place: FilePlace, files: readonly string[]): number {
  const after = chains.findIndex((c) => comparePlaces(placeOf(c), place, files) > 0);
  return after < 0 ? chains.length : after;
}

/** A review's page's title, the window's and the tab's: the project's short name, the review's reference, its title */
export function reviewTitle(project: string | null | undefined, reference: string, title: string): string {
  return [project, reference].filter(Boolean).join(' ') + (title ? `: ${title}` : '');
}

/** The file tree's width, kept between its least and at most half the page */
export const TREE_WIDTH = { least: 160, default: 280 } as const;
export function treeWidth(width: number, page: number): number {
  const most = Math.max(TREE_WIDTH.least, Math.floor(page / 2));
  return Math.round(Math.min(most, Math.max(TREE_WIDTH.least, Number.isFinite(width) ? width : TREE_WIDTH.default)));
}

/** The threads sidebar's width (CR-487 c6), kept between its least and at most half the page, as the tree's */
export const THREADS_WIDTH = { least: 260, default: 340 } as const;
export function threadsWidth(width: number, page: number): number {
  const most = Math.max(THREADS_WIDTH.least, Math.floor(page / 2));
  const asked = Number.isFinite(width) ? width : THREADS_WIDTH.default;
  return Math.round(Math.min(most, Math.max(THREADS_WIDTH.least, asked)));
}

/** A short hash of a text (FNV-1a), for a key that changes with a file's change */
export function hashOf(text: string): string {
  let hash = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    hash ^= text.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193);
  }
  return (hash >>> 0).toString(16);
}

/** The key a file's *viewed* tick is kept under: its review, the view (round, against), the file and its change, so a
 * tick doesn't carry over to a file that changed */
export function viewedKey(review: string, round: number, against: number | null, file: ViewFile): string {
  return [review, round, against ?? '', file.path, hashOf(file.patch)].join(':');
}
