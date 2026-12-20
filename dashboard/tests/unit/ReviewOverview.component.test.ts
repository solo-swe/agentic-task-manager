import { fireEvent, render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import ReviewOverview from '../../src/lib/reviews/ReviewOverview.svelte';
import type { ReviewPageData } from '../../src/lib/reviews/types';
import { forgetAllUnsent, openUnsent } from '../../src/lib/reviews/unsent';
import { chain, pageData } from './review-components.helpers';

// The top of a review page's threads (lib/reviews/ReviewOverview.svelte, ATM-745, ATM-1136): About (the description,
// the shown round's note, the facts), the conversation, and the comment box on the review it owns. CompMD doesn't load
// here (its fallback text shows)
const loadCompmd = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/compmd', async (actual) => ({ ...(await actual()), loadCompmd }));

function show(page: ReviewPageData = pageData(), more: Record<string, unknown> = {}) {
  const handlers = {
    onopen: vi.fn(),
    oncomment: vi.fn(),
    onreply: vi.fn(),
    onresolve: vi.fn(),
  };
  const result = render(ReviewOverview, {
    page,
    chains: page.chains,
    fileCount: 2,
    totals: { added: 5, removed: 3 },
    ...handlers,
    ...more,
  });
  return { ...result, ...handlers };
}

const facts = () => document.getElementById('review-facts')?.textContent?.replace(/\s+/g, ' ').trim();

beforeEach(() => {
  localStorage.clear();
  forgetAllUnsent();
  openUnsent('r1');
  vi.spyOn(console, 'error').mockImplementation(() => {});
  loadCompmd.mockRejectedValue(new Error('no CompMD in these tests'));
});
afterEach(() => vi.restoreAllMocks());

describe('ReviewOverview: About', () => {
  it('the facts in one line: its author, who decides it, its branch, the change’s size', () => {
    show();
    expect(facts()).toBe('claude:a · decided by Ana · dev/1 · 2 files, +5 −3');
  });

  it('no reviewers named: anyone but its author; no author yet; no branch: none said; one file', () => {
    const page = pageData({ branch: null });
    page.review = { ...page.review, reviewers: [], author: null };
    show(page, { fileCount: 1 });
    expect(facts()).toBe('nobody yet · decided by anyone but its author · 1 file, +5 −3');
  });

  // ATM-1115: the shown round's own note under the description, folded to its first line
  it('the shown round’s note under the description, folded; opened, in full', async () => {
    const note = {
      round: 2,
      note: '## Fixed c1\n\nThe parser now [reads it](docs/x.md).',
      by: 'claude:a',
      at: '2026-11-12',
    };
    show(pageData(), { shownNote: note });
    const description = screen.getByRole('region', { name: 'Description' });
    const fold = description.querySelector('details#review-round-note') as HTMLDetailsElement;
    expect(fold.open).toBe(false);
    expect(fold.querySelector('summary')?.textContent?.replace(/\s+/g, ' ').trim()).toBe("Round 2's note Fixed c1");
    // Opened, the note in full, through CompMD (its fallback text here)
    await fireEvent.click(fold.querySelector('summary')!);
    expect(fold.querySelector('.round-note-body')?.textContent).toContain('The parser now');
  });

  it('no note shown: none; nor one that is the description itself (round 1’s, unchanged)', () => {
    const { unmount } = show();
    expect(document.getElementById('review-round-note')).toBeNull();
    unmount();
    const page = pageData();
    show(page, { shownNote: { round: 1, note: page.summary, by: 'claude:a', at: '2026-11-11' } });
    expect(document.getElementById('review-round-note')).toBeNull();
  });

  it('no description: says so', () => {
    show(pageData({ summary: '  ' }));
    expect(screen.getByText('No description.')).toBeTruthy();
  });

  // CR-487 c1, c18: About folded to the description's first three lines under its heading, and kept so on the next
  // review the reader opens. The cut is the browser's (a line clamp), checked by the e2e test
  it('folded: the description clamped, no note or facts; opened again, all of it; remembered', async () => {
    const note = { round: 2, note: 'Fixed c1', by: 'claude:a', at: '2026-11-12' };
    const { unmount } = show(pageData({ summary: '## Parse it\n\nThe parser **reads** it.' }), { shownNote: note });
    const toggle = screen.getByRole('button', { name: /About/ });
    const text = () => document.getElementById('review-about-text');
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
    expect(text()).not.toHaveClass('clamped');
    await fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    expect(text()).toHaveClass('clamped');
    expect(text()?.textContent).toContain('The parser **reads** it.');
    expect(document.getElementById('review-round-note')).toBeNull();
    expect(document.getElementById('review-facts')).not.toBeVisible();
    unmount();
    // Another review: still folded; no description says so
    show(pageData({ summary: '' }));
    const again = screen.getByRole('button', { name: /About/ });
    expect(again).toHaveAttribute('aria-expanded', 'false');
    expect(text()?.textContent?.trim()).toBe('No description.');
    await fireEvent.click(again);
    expect(text()).not.toHaveClass('clamped');
    expect(document.getElementById('review-facts')).toBeVisible();
    expect(localStorage.getItem('atm-dashboard')).toContain('"reviewAboutFolded":false');
  });
});

describe('ReviewOverview: the conversation', () => {
  it('lists the review’s own chains only, not the files’', () => {
    const page = pageData({ chains: [chain('t1', null), chain('t2', 'src/a.rs')] });
    const { container } = show(page);
    const aside = container.querySelector('.review-conversation') as HTMLElement;
    expect([...aside.querySelectorAll('[data-chain]')].map((c) => c.getAttribute('data-chain'))).toEqual(['t1']);
  });

  it('its heading and filter head the box the page’s comments follow in, so they stick over both (CR-487 c14)', () => {
    const after = createRawSnippet(() => ({ render: () => '<section id="files-comments">On the files</section>' }));
    const { container } = show(pageData(), { after });
    const body = container.querySelector('.review-overview-body') as HTMLElement;
    expect([...body.children].map((c) => c.id)).toEqual([
      'review-threads-heading',
      'review-conversation',
      'files-comments',
    ]);
    expect(body.firstElementChild?.querySelector('.review-filter')).toBeTruthy();
    expect(screen.getByRole('region', { name: 'Conversation' })).toBe(container.querySelector('#review-conversation'));
  });

  it('a filter picked shows only the review’s own chains it keeps, saying when none', async () => {
    const page = pageData({ chains: [chain('t1', null), chain('t2', null, true)] });
    const { container } = show(page);
    const listed = () =>
      [...container.querySelectorAll('.review-conversation [data-chain]')].map((c) => c.getAttribute('data-chain'));
    await fireEvent.click(screen.getByRole('button', { name: /^Resolved/ }));
    expect(listed()).toEqual(['t2']);
    await fireEvent.click(screen.getByRole('button', { name: /^Open/ }));
    expect(listed()).toEqual(['t1']);
    const { container: onlyResolved } = show(pageData({ chains: [chain('t2', null, true)] }), { filter: 'open' });
    expect(onlyResolved.textContent).toContain('Nothing open on the review as a whole.');
  });

  it('none: says so, and the box opens on its button', async () => {
    show();
    expect(screen.getByText('No comments on the review as a whole yet.')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: /Comment on the review/ }));
    expect(screen.getByLabelText('Comment')).toBeTruthy();
    expect(screen.queryByText('No comments on the review as a whole yet.')).toBeNull();
  });

  it('a comment sent closes its box; refused, the box keeps it with why', async () => {
    const oncomment = vi.fn().mockResolvedValueOnce('CR-7 has ended.').mockResolvedValueOnce(null);
    show(pageData(), { composing: true, oncomment });
    await fireEvent.input(screen.getByLabelText('Comment'), { target: { value: ' Looks right. ' } });
    await fireEvent.submit(screen.getByLabelText('Comment').closest('form')!);
    expect(await screen.findByRole('alert')).toHaveTextContent('Not saved: CR-7 has ended.');
    expect(screen.getByLabelText('Comment')).toHaveValue(' Looks right. ');
    await fireEvent.submit(screen.getByLabelText('Comment').closest('form')!);
    await vi.waitFor(() => expect(screen.queryByLabelText('Comment')).toBeNull());
    expect(oncomment.mock.calls).toEqual([
      [{ path: null, picked: null, body: 'Looks right.' }],
      [{ path: null, picked: null, body: 'Looks right.' }],
    ]);
  });

  it('with drafts kept, the box adds to them first', async () => {
    const comment = vi.fn().mockResolvedValue(null);
    const { oncomment } = show(pageData(), { composing: true, pendingDrafts: 1, ondrafts: { comment } });
    await fireEvent.input(screen.getByLabelText('Comment'), { target: { value: 'Later' } });
    await fireEvent.submit(screen.getByLabelText('Comment').closest('form')!);
    expect(comment).toHaveBeenCalledWith(null, null, 'Later');
    expect(oncomment).not.toHaveBeenCalled();
  });

  it('the box made again (its tab shown again) has what was being typed in it', async () => {
    const first = show(pageData(), { composing: true });
    await fireEvent.input(screen.getByLabelText('Comment'), { target: { value: 'Half a thought' } });
    first.unmount();
    show(pageData(), { composing: true });
    expect(screen.getByLabelText('Comment')).toHaveValue('Half a thought');
  });

  it('Cancel closes the box and forgets what was in it', async () => {
    const first = show(pageData(), { composing: true });
    await fireEvent.input(screen.getByLabelText('Comment'), { target: { value: 'Never mind' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByLabelText('Comment')).toBeNull();
    first.unmount();
    show(pageData(), { composing: true });
    expect(screen.getByLabelText('Comment')).toHaveValue('');
  });
});
