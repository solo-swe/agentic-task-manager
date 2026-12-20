import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import ReviewComments from '../../src/lib/reviews/ReviewComments.svelte';
import { chain } from './review-components.helpers';

// A review page's comments on its files (lib/reviews/ReviewComments.svelte, ATM-745): every chain on a file, filtered,
// each with its link to where it was made; the review's own are the conversation's, never listed here too (CR-487
// c2). CompMD doesn't load here (its fallback text shows)
const loadCompmd = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/compmd', async (actual) => ({ ...(await actual()), loadCompmd }));

const CHAINS = [chain('t1', 'src/a.rs'), chain('t2', null), chain('t3', 'src/b.rs', true), chain('t4', 'src/c.rs')];

function show(more: Record<string, unknown> = {}) {
  const onwhere = vi.fn();
  const result = render(ReviewComments, {
    chains: CHAINS,
    onwhere,
    onreply: vi.fn(),
    onresolve: vi.fn(),
    ...more,
  });
  return { ...result, onwhere };
}

const listed = (container: HTMLElement) =>
  [...container.querySelectorAll('[data-chain]')].map((c) => c.getAttribute('data-chain'));

beforeEach(() => {
  vi.spyOn(console, 'error').mockImplementation(() => {});
  loadCompmd.mockRejectedValue(new Error('no CompMD in these tests'));
});
afterEach(() => vi.restoreAllMocks());

describe('ReviewComments', () => {
  it('lists every chain on a file, counted under each filter, and none on the review as a whole', () => {
    const { container } = show();
    expect(listed(container)).toEqual(['t1', 't3', 't4']);
    expect(
      [...container.querySelectorAll('.review-filter button')].map((b) => b.textContent?.replace(/\s+/g, ' ').trim()),
    ).toEqual(['All 3', 'Open 2', 'Resolved 1']);
  });

  it.each([
    ['open', ['t1', 't4']],
    ['resolved', ['t3']],
  ] as const)('the %s filter lists only those', async (filter, ids) => {
    const { container } = show();
    await fireEvent.click(container.querySelector(`[data-filter="${filter}"]`)!);
    expect(container.querySelector(`[data-filter="${filter}"]`)).toHaveAttribute('aria-pressed', 'true');
    expect(listed(container)).toEqual(ids);
  });

  it('starts on the filter it is given (the page keeps it across its tabs)', () => {
    const { container } = show({ filter: 'resolved' });
    expect(listed(container)).toEqual(['t3']);
  });

  it.each([
    ['all', [], 'No comments on the files yet.'],
    ['all', [chain('t2', null)], 'No comments on the files yet.'],
    ['open', [chain('t3', 'src/b.rs', true)], 'Nothing open.'],
    ['resolved', [chain('t1', 'src/a.rs')], 'Nothing resolved yet.'],
  ] as const)('nothing under %s: says so', (filter, chains, said) => {
    show({ filter, chains });
    expect(screen.getByText(said)).toBeTruthy();
  });

  it('each chain’s link reports it, the page going to where it was made', async () => {
    const { container, onwhere } = show();
    await fireEvent.click(container.querySelector('[data-chain="t3"] .chain-where-link')!);
    expect(onwhere).toHaveBeenCalledWith(CHAINS[2]);
  });

  it('a chain drifted from its lines is listed where it was made', () => {
    const drifted = { ...chain('t1', 'src/a.rs'), placed: null, drifted: { lines: [7, 8] as [number, number] } };
    const { container } = show({ chains: [drifted] });
    expect(container.querySelector('[data-chain="t1"]')?.textContent).toMatch(/7/);
  });
});
