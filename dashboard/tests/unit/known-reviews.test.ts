import { describe, expect, it } from 'vitest';
import { knownReview, knownStatus, learnReviews } from '../../src/lib/reviews/known.svelte';

// The reviews the page has listed or shown (reviews/known.svelte.ts): their statuses (ATM-585) and their titles, for
// the sidebar's card tabs (ATM-1110)
describe('the reviews known', () => {
  it('none until listed or shown; then its title and status, by project and reference, the latest kept', () => {
    expect(knownReview('p1', 'CR-1')).toBeNull();
    learnReviews('p1', [{ reference: 'CR-1', status: 'waiting', title: 'Sign in' }]);
    expect(knownReview('p1', 'CR-1')).toEqual({ title: 'Sign in', status: 'waiting' });
    expect(knownReview('p2', 'CR-1')).toBeNull();
    learnReviews('p1', [{ reference: 'CR-1', status: 'approved', title: 'Signing in' }]);
    expect(knownReview('p1', 'CR-1')).toEqual({ title: 'Signing in', status: 'approved' });
  });

  it('a status told without a title: the status known, no card until a title is', () => {
    learnReviews('p1', [{ reference: 'CR-2', status: 'closed' }]);
    expect(knownStatus('p1', 'CR-2')).toBe('closed');
    expect(knownReview('p1', 'CR-2')).toBeNull();
    learnReviews('p1', [{ reference: 'CR-2', status: 'closed', title: 'Old work' }]);
    expect(knownReview('p1', 'CR-2')).toEqual({ title: 'Old work', status: 'closed' });
  });
});
