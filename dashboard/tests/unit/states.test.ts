import { describe, expect, it } from 'vitest';
import { reviewStates, type ReviewStateFacts } from '../../src/lib/reviews/states';

const facts = (more: Partial<ReviewStateFacts> = {}): ReviewStateFacts => ({
  turn: 'Waiting on Ana',
  status: 'waiting',
  needsYou: false,
  following: null,
  notice: null,
  ...more,
});
const UNHEARD = { kind: 'unheard', text: 'No one is listening', title: 'Nothing will act on this' } as const;
const UNKNOWN = { kind: 'unknown', text: 'Listening: not known here', title: 'Not known here' } as const;

describe('reviewStates (ATM-1264)', () => {
  it('alone, whose turn it is, its look from the review’s status', () => {
    expect(reviewStates(facts())).toEqual([
      {
        id: 'review-turn',
        text: 'Waiting on Ana',
        explanation: 'It waits on its reviewers',
        icon: 'history',
        tone: 'active',
      },
    ]);
  });

  it.each([
    ['approved', 'circle-check', 'done'],
    ['closed', 'x', 'quiet'],
    ['live', 'eye', 'active'],
    ['draft', 'pencil', 'quiet'],
    ['changes_requested', 'rotate-ccw', 'changes'],
    ['waiting', 'history', 'active'],
  ])('a %s review’s turn: %s, %s', (status, icon, tone) => {
    expect(reviewStates(facts({ status }))[0]).toMatchObject({ icon, tone });
  });

  it('the reader’s turn while it is open; once it has ended, its status’s', () => {
    expect(reviewStates(facts({ needsYou: true, turn: 'Waiting on you' }))[0]).toMatchObject({
      text: 'Waiting on you',
      icon: 'user',
      tone: 'yours',
    });
    expect(reviewStates(facts({ needsYou: true, status: 'approved' }))[0].tone).toBe('done');
  });

  it('the most pressing first: no one listening, the reader’s turn, following, the turn, then not known here', () => {
    const ids = (more: Partial<ReviewStateFacts>) => reviewStates(facts(more)).map((s) => s.id);
    expect(ids({ needsYou: true, notice: UNHEARD })).toEqual(['review-listening', 'review-turn']);
    expect(ids({ needsYou: true, notice: UNKNOWN })).toEqual(['review-turn', 'review-listening']);
    expect(ids({ notice: UNKNOWN })).toEqual(['review-turn', 'review-listening']);
    expect(ids({ status: 'live', following: 'Live' })).toEqual(['review-following', 'review-turn']);
    expect(ids({ status: 'live', following: 'Live', notice: UNHEARD })).toEqual([
      'review-listening',
      'review-following',
      'review-turn',
    ]);
  });

  it('no one listening warns; not known here is quiet; each says why', () => {
    expect(reviewStates(facts({ notice: UNHEARD }))[0]).toEqual({
      id: 'review-listening',
      text: 'No one is listening',
      explanation: 'Nothing will act on this',
      icon: 'triangle-alert',
      tone: 'warning',
    });
    expect(reviewStates(facts({ notice: UNKNOWN }))[1]).toMatchObject({ icon: 'info', tone: 'quiet' });
  });
});
