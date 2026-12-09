import { describe, expect, it, vi } from 'vitest';
import { openReviewPage } from '../../src/lib/reviews/open';

// Opening a review's page from outside the Reviews tab (lib/reviews/open.ts, ATM-575): a step to it from the page shown.
// Where it is shown and the step are navigation's: faked
const fakes = vi.hoisted(() => ({ address: '/projects/abc/kanban', went: [] as string[] }));
vi.mock('../../src/lib/navigation', () => ({
  currentAddress: () => fakes.address,
  navigate: (address: string) => void fakes.went.push(address),
}));

describe('openReviewPage', () => {
  it('a step to the review’s page, from the page shown', () => {
    openReviewPage('abc', 'CR-7');
    fakes.address = '/w/work/projects/abc/kanban';
    openReviewPage('abc', 'CR 8');
    expect(fakes.went).toEqual(['/projects/abc/reviews/CR-7', '/w/work/projects/abc/reviews/CR%208']);
  });
});
