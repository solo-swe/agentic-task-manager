import type { IconName } from '../ui/Icon.svelte';
import type { ListeningNotice } from './listening';

/** One state the review's title bar stands for with its icon: its words, and what they mean when pointed at */
export interface ReviewState {
  id: 'review-turn' | 'review-following' | 'review-listening';
  text: string;
  explanation: string;
  icon: IconName;
  tone: 'warning' | 'yours' | 'done' | 'changes' | 'active' | 'quiet';
}

export interface ReviewStateFacts {
  turn: string;
  status: string;
  needsYou: boolean;
  following: string | null;
  notice: ListeningNotice | null;
}

const TURNS: Record<string, Pick<ReviewState, 'explanation' | 'icon' | 'tone'>> = {
  approved: { explanation: 'Its reviewers approved it', icon: 'circle-check', tone: 'done' },
  closed: { explanation: 'It ended without a decision', icon: 'x', tone: 'quiet' },
  live: { explanation: 'A live view of the working copy: nothing to decide', icon: 'eye', tone: 'active' },
  draft: { explanation: 'Not sent to its reviewers yet', icon: 'pencil', tone: 'quiet' },
  changes_requested: {
    explanation: 'Changes were asked for: its author changes it, then asks again',
    icon: 'rotate-ccw',
    tone: 'changes',
  },
};
const WAITING: Pick<ReviewState, 'explanation' | 'icon' | 'tone'> = {
  explanation: 'It waits on its reviewers',
  icon: 'history',
  tone: 'active',
};
const YOURS: Pick<ReviewState, 'explanation' | 'icon' | 'tone'> = {
  explanation: 'Your turn: a decision, a round, or an answer to read',
  icon: 'user',
  tone: 'yours',
};
const ENDED = new Set(['approved', 'closed', 'live', 'draft']);

/** The review's states, the most pressing first (the one its icon shows): no one listening, the reader's turn,
 * following the working copy, whose turn it is otherwise, then listening not known here */
export function reviewStates(facts: ReviewStateFacts): ReviewState[] {
  const yours = facts.needsYou && !ENDED.has(facts.status);
  const turn: ReviewState = {
    id: 'review-turn',
    text: facts.turn,
    ...(yours ? YOURS : (TURNS[facts.status] ?? WAITING)),
  };
  const listening: ReviewState | null = facts.notice && {
    id: 'review-listening',
    text: facts.notice.text,
    explanation: facts.notice.title,
    icon: facts.notice.kind === 'unheard' ? 'triangle-alert' : 'info',
    tone: facts.notice.kind === 'unheard' ? 'warning' : 'quiet',
  };
  const following: ReviewState | null = facts.following
    ? {
        id: 'review-following',
        text: 'Following the working copy',
        explanation: facts.following,
        icon: 'radio',
        tone: 'active',
      }
    : null;
  const unheard = listening?.tone === 'warning' ? listening : null;
  const unknown = listening?.tone === 'quiet' ? listening : null;
  const ordered = yours ? [unheard, turn, following, unknown] : [unheard, following, turn, unknown];
  return ordered.filter((s): s is ReviewState => s !== null);
}
