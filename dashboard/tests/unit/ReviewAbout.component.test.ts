import { fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import ReviewAbout from '../../src/lib/reviews/ReviewAbout.svelte';
import type { ReviewPage } from '$generated/api';
import { pageData } from './review-components.helpers';

const loadCompmd = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/compmd', async (actual) => ({ ...(await actual()), loadCompmd }));

function show(page: ReviewPage = pageData(), more: Record<string, unknown> = {}) {
  const onclose = vi.fn();
  const result = render(ReviewAbout, {
    open: true,
    onclose,
    page,
    fileCount: 2,
    totals: { added: 5, removed: 3 },
    onopen: vi.fn(),
    ...more,
  });
  return { ...result, onclose };
}

const facts = () => document.getElementById('review-facts')?.textContent?.replace(/\s+/g, ' ').trim();

beforeEach(() => {
  vi.spyOn(console, 'error').mockImplementation(() => {});
  loadCompmd.mockRejectedValue(new Error('no CompMD in these tests'));
});
afterEach(() => vi.restoreAllMocks());

describe('a review’s About, open', () => {
  it('should head itself with the reference and the title in full, however long', () => {
    const page = pageData();
    const long = `Parse ${'every part of the configuration file '.repeat(8)}and say what is wrong`;
    page.review = { ...page.review, title: long };
    show(page);
    expect(screen.getByRole('heading', { name: `${page.review.reference} ${long}` })).toBeTruthy();
  });

  it('should say the facts in one line: its author, who decides it, its branch, the change’s size', () => {
    show();
    expect(facts()).toBe('claude:a · decided by Ana · dev/1 · 2 files, +5 −3');
  });

  it('with no reviewers, no author and no branch, should say anyone but its author, nobody yet, and one file', () => {
    const page = pageData({ branch: null });
    page.review = { ...page.review, reviewers: [], author: null };
    show(page, { fileCount: 1 });
    expect(facts()).toBe('nobody yet · decided by anyone but its author · 1 file, +5 −3');
  });

  it('should show the shown round’s note under the description, folded, and in full when opened', async () => {
    const note = {
      round: 2,
      note: '## Fixed c1\n\nThe parser now [reads it](docs/x.md).',
      by: 'claude:a',
      at: '2026-11-12',
    };
    show(pageData(), { shownNote: note });
    const fold = document.querySelector('details#review-round-note') as HTMLDetailsElement;
    expect(fold.open).toBe(false);
    expect(fold.querySelector('summary')?.textContent?.replace(/\s+/g, ' ').trim()).toBe("Round 2's note Fixed c1");
    await fireEvent.click(fold.querySelector('summary')!);
    expect(fold.querySelector('.round-note-body')?.textContent).toContain('The parser now');
  });

  it('should show no note when none is shown, nor one that is the description itself', () => {
    const { unmount } = show();
    expect(document.getElementById('review-round-note')).toBeNull();
    unmount();
    const page = pageData();
    show(page, { shownNote: { round: 1, note: page.summary, by: 'claude:a', at: '2026-11-11' } });
    expect(document.getElementById('review-round-note')).toBeNull();
  });

  it('with no description, should say so', () => {
    show(pageData({ summary: '  ' }));
    expect(screen.getByText('No description.')).toBeTruthy();
  });

  it('Escape should close it', async () => {
    const { onclose } = show();
    await fireEvent.keyDown(document.activeElement ?? document.body, { key: 'Escape' });
    expect(onclose).toHaveBeenCalled();
  });

  it('its × should close it', async () => {
    const { onclose } = show();
    await fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    expect(onclose).toHaveBeenCalled();
  });
});

describe('a review’s About, closed', () => {
  it('should show nothing of it', () => {
    show(pageData(), { open: false });
    expect(document.getElementById('review-about-overlay')).not.toHaveClass('open');
  });
});
