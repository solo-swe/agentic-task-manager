import { fireEvent, render } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import ChainFilterToggle from '../../src/lib/reviews/ChainFilterToggle.svelte';
import { chain } from './review-components.helpers';

// Which of a review's threads its panel shows (lib/reviews/ChainFilterToggle.svelte, CR-487 c12): all, open or
// resolved, each counted over every chain given, the review's own and the files' alike
const CHAINS = [chain('t1', 'src/a.rs'), chain('t2', null), chain('t3', 'src/b.rs', true), chain('t4', null, true)];

const said = (container: HTMLElement) =>
  [...container.querySelectorAll('.review-filter button')].map((b) => b.textContent?.replace(/\s+/g, ' ').trim());

describe('ChainFilterToggle', () => {
  it('counts every chain under each filter, on the review and on its files', () => {
    const { container } = render(ChainFilterToggle, { chains: CHAINS });
    expect(said(container)).toEqual(['All 4', 'Open 2', 'Resolved 2']);
    expect(container.querySelector('[data-filter="all"]')).toHaveAttribute('aria-pressed', 'true');
  });

  it('no chains: each counted none', () => {
    const { container } = render(ChainFilterToggle, { chains: [] });
    expect(said(container)).toEqual(['All 0', 'Open 0', 'Resolved 0']);
  });

  it.each(['open', 'resolved', 'all'] as const)('picking %s presses it alone', async (filter) => {
    const { container } = render(ChainFilterToggle, { chains: CHAINS, filter: filter === 'all' ? 'open' : 'all' });
    await fireEvent.click(container.querySelector(`[data-filter="${filter}"]`)!);
    const pressed = [...container.querySelectorAll('[aria-pressed="true"]')].map((b) => b.getAttribute('data-filter'));
    expect(pressed).toEqual([filter]);
  });
});
