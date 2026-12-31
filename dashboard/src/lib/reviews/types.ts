import type { Anchor, ListedReview, ShownChain, ShownComment, Side, Status } from '$generated/api';

/** A comment the chains show: atm's, or one of the user's drafts shown as a comment (ATM-612), which only they see
 * and whose text the drafts' own actions change (`editable` absent) */
export type ReviewComment = Omit<ShownComment, 'editable' | 'replies'> & {
  draft?: boolean;
  editable?: boolean;
  replies: ReviewComment[];
};

/** A chain the page shows: atm's, with the user's drafts among its comments, or a draft comment as a chain of its own */
export type PlacedChain = Omit<ShownChain, 'comments'> & { comments: ReviewComment[] };

/** A chain as the diff viewer places it: its anchor at its lines in the round shown */
export interface Chain {
  id: string;
  anchor: Anchor;
  comments: ReviewComment[];
}

/** What a thread says of its text gone from the round shown, where it still shows at the place the text was: the round
 * and lines it was made on, the commit that changed its line when that is why, and how to go there */
export interface GoneText {
  round: number;
  lines: [number, number] | null;
  outdatedBy: string | null;
  onopen: () => void;
}

/** A review on the reviews page; on a list of several projects' reviews (ATM-575, the overview's Reviews), with the
 * project it is in */
export type ReviewEntry = ListedReview & { project?: { id: string; name: string } };

/** Lines picked to start a chain: on one side, with the text they show */
export interface LineSelection {
  side: Side;
  lines: [number, number];
  quote: string;
}

/** A status filter: one status, or `open`, every review not decided yet (draft, waiting, live, sent back) */
export type StatusFilter = Status | 'open';

/** The actions a review's page offers, as the server's `can` names them: `reopen` (ATM-1111) an ended review's,
 * `skip` (ATM-1111) a person's skip of its tasks in review, which closes it with them. A live review's `baseline`
 * (ATM-1123) is answered beside them */
export type ReviewAction = 'approve' | 'request_changes' | 'comment' | 'round' | 'close' | 'reopen' | 'skip';

/** The decisions among them: what the page's Submit offers */
export const DECISIONS: ReviewAction[] = ['approve', 'request_changes', 'comment', 'round', 'close'];

/** What the reviews page lists by: each one given (not empty) must fit */
export interface ListQuery {
  q: string;
  /** `open` among them: every review not decided yet (the server expands it) */
  status: StatusFilter[];
  author: string;
  reviewer: string;
  task: string;
  branch: string;
}

export const NO_QUERY: ListQuery = { q: '', status: [], author: '', reviewer: '', task: '', branch: '' };

export const STATUS_LABELS: Record<Status, string> = {
  draft: 'Draft',
  waiting: 'Waiting for review',
  live: 'Live',
  changes_requested: 'Changes requested',
  approved: 'Approved',
  closed: 'Closed',
};
