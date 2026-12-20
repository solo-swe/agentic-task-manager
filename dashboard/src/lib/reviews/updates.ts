// Others' updates to an open review, held (ATM-1140, docs/review-page-design.md §7): while a review is open nothing
// moves but by the reader's hand. A read that brings something new keeps it aside, behind one toast that counts it;
// only what moves nothing is shown at once: the header's fields (its status, a decision by someone else), what the
// reader may do now, and the reader's own drafts. Show puts the rest on the page.
import type { Chain, ReviewPageData, ViewFile } from './types';

/** What a held read brings that the page doesn't show yet, counted for the toast */
export interface HeldCounts {
  /** Comments that start a thread */
  comments: number;
  /** Replies in a thread */
  replies: number;
  /** The newest round it brings, if one */
  round: number | null;
  /** Comments resolved or reopened, edited, or gone */
  changed: number;
  /** Files of the view shown that changed, came or went (a live review's working copy): by their change, not the
   * revision they are read at, so a new revision of the same text is no update */
  files: number;
}

/** A read of the review held while the page shows another: the page as shown, with what moves nothing taken from the
 * read, and the read itself, for Show */
export interface HeldRead {
  shown: ReviewPageData;
  held: ReviewPageData;
  counts: HeldCounts;
}

/** Every comment of `chains`, by id: whether it starts its thread, who wrote it, and what of it can change (its text,
 * resolved) */
function commentsOf(chains: readonly Chain[]): Map<string, { first: boolean; author: string; text: string }> {
  const found = new Map<string, { first: boolean; author: string; text: string }>();
  const walk = (list: Chain['comments'], top: boolean) =>
    list.forEach((c, i) => {
      found.set(c.id, { first: top && i === 0, author: c.author, text: JSON.stringify([c.body, c.resolved]) });
      walk(c.replies, false);
    });
  for (const chain of chains) walk(chain.comments, true);
  return found;
}

/** Every file of `files`, by path: its change as drawn (the revisions it is read at left out) */
function changesOf(files: readonly ViewFile[]): Map<string, string> {
  return new Map(files.map((f) => [f.path, JSON.stringify({ ...f, before: null, after: null })]));
}

/** What `read` brings that `shown` doesn't show: others' work (the reader's own comments came by their hand) */
export function heldCounts(shown: ReviewPageData, read: ReviewPageData): HeldCounts {
  const before = commentsOf(shown.chains);
  const after = commentsOf(read.chains);
  const counts: HeldCounts = { comments: 0, replies: 0, round: null, changed: 0, files: 0 };
  for (const [id, c] of after) {
    const was = before.get(id);
    if (!was) {
      if (c.author === read.you) continue;
      if (c.first) counts.comments += 1;
      else counts.replies += 1;
    } else if (was.text !== c.text) counts.changed += 1;
  }
  for (const id of before.keys()) if (!after.has(id)) counts.changed += 1;
  // Files are compared within one view only: another round's files are another view, offered by the round
  if (shown.view.round === read.view.round && shown.view.against === read.view.against) {
    const was = changesOf(shown.view.files);
    const now = changesOf(read.view.files);
    for (const [path, change] of now) if (was.get(path) !== change) counts.files += 1;
    for (const path of was.keys()) if (!now.has(path)) counts.files += 1;
  }
  const newest = Math.max(0, ...read.rounds.map((r) => r.number));
  if (newest > Math.max(0, ...shown.rounds.map((r) => r.number))) counts.round = newest;
  return counts;
}

/** Whether `counts` has anything to show */
export const anyHeld = (counts: HeldCounts) => heldTotal(counts) > 0;

/** The page as shown with what moves nothing taken from `read`: the header, what the reader may do, their drafts */
export function withHeaderOf(shown: ReviewPageData, read: ReviewPageData): ReviewPageData {
  return {
    ...shown,
    review: read.review,
    summary: read.summary,
    needs_you: read.needs_you,
    you: read.you,
    can: read.can,
    drafts: read.drafts,
  };
}

/** A read arriving while `shown` is on the page: shown at once when it brings nothing that would move it (null);
 * otherwise held, the page taking only what moves nothing. A read of another view (another round or what it is
 * against: the reader's own choice) is never held: nor is one that differs only in what moves nothing */
export function holdRead(shown: ReviewPageData, read: ReviewPageData): HeldRead | null {
  if (shown.review.id !== read.review.id) return null;
  const counts = heldCounts(shown, read);
  const sameRest =
    JSON.stringify([shown.view, shown.rounds, shown.chains, shown.branch]) ===
    JSON.stringify([read.view, read.rounds, read.chains, read.branch]);
  if (sameRest) return null;
  return { shown: withHeaderOf(shown, read), held: read, counts };
}

/** How long the toast saying what came stays, unless clicked first (CR-494 c3) */
export const TOAST_MS = 5000;

/** What the page is told of what is held: the toast's words, the header mark's count, and whether the toast was
 * closed (the mark alone shown) */
export interface UpdatesNotice {
  words: string;
  total: number;
  closed: boolean;
  /** A new round held: offered over the round menu, never switched to (§7) */
  round: number | null;
}

/** The toast's words for `counts`: "2 new replies · 1 comment · round 3" */
export function heldWords(counts: HeldCounts): string {
  const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
  const parts: string[] = [];
  if (counts.replies) parts.push(plural(counts.replies, 'new reply', 'new replies'));
  if (counts.comments) parts.push(plural(counts.comments, 'comment', 'comments'));
  if (counts.changed) parts.push(plural(counts.changed, 'comment changed', 'comments changed'));
  if (counts.files) parts.push(plural(counts.files, 'file changed', 'files changed'));
  if (counts.round !== null) parts.push(`round ${counts.round}`);
  return parts.length ? parts.join(' · ') : 'The review changed';
}

/** How many updates the header's mark counts, the toast closed */
export function heldTotal(counts: HeldCounts): number {
  return counts.comments + counts.replies + counts.changed + counts.files + (counts.round === null ? 0 : 1);
}
