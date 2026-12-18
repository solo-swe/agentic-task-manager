import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import ReviewOverview from '../../src/lib/reviews/ReviewOverview.svelte';
import type { ReviewPageData } from '../../src/lib/reviews/types';
import { forgetAllUnsent, openUnsent } from '../../src/lib/reviews/unsent';
import { chain, pageData } from './review-components.helpers';

// A review page's Overview tab (lib/reviews/ReviewOverview.svelte, ATM-745): its facts, rounds, conversation, and the
// comment box on the review it owns. CompMD doesn't load here (its fallback text shows)
const loadCompmd = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/compmd', async (actual) => ({ ...(await actual()), loadCompmd }));

function show(page: ReviewPageData = pageData(), more: Record<string, unknown> = {}) {
  const handlers = {
    onopen: vi.fn(),
    onshowround: vi.fn(),
    oncomment: vi.fn(),
    onreply: vi.fn(),
    onresolve: vi.fn(),
  };
  const result = render(ReviewOverview, {
    page,
    chains: page.chains,
    fileCount: 2,
    totals: { added: 5, removed: 3 },
    counts: { open: 1, resolved: 0 },
    ...handlers,
    ...more,
  });
  return { ...result, ...handlers };
}

const fact = (name: string) =>
  screen.getByText(name, { selector: 'dt' }).nextElementSibling?.textContent?.replace(/\s+/g, ' ').trim();

beforeEach(() => {
  forgetAllUnsent();
  openUnsent('r1');
  vi.spyOn(console, 'error').mockImplementation(() => {});
  loadCompmd.mockRejectedValue(new Error('no CompMD in these tests'));
});
afterEach(() => vi.restoreAllMocks());

describe('ReviewOverview: the facts and rounds', () => {
  it('who and what across the top', () => {
    show();
    expect(fact('Author')).toBe('claude:a');
    expect(fact('Decided by')).toBe('Ana');
    expect(fact('Branch')).toBe('dev/1');
    expect(fact('Tasks')).toBe('ATM-1');
    expect(fact('Changes')).toBe('2 files +5 −3');
    expect(fact('Comments')).toBe('1 open · 0 resolved');
  });

  it('no reviewers named: anyone but its author; no author yet; no branch: no Branch fact', () => {
    const page = pageData({ branch: null });
    page.review = { ...page.review, reviewers: [], author: null };
    show(page);
    expect(fact('Decided by')).toBe('anyone but its author');
    expect(fact('Author')).toBe('nobody yet');
    expect(screen.queryByText('Branch', { selector: 'dt' })).toBeNull();
  });

  it('the rounds newest first, the one shown marked; a round’s link shows it', async () => {
    const { onshowround } = show();
    const rounds = within(screen.getByRole('region', { name: 'Rounds' }));
    expect(rounds.getAllByRole('button').map((b) => b.textContent)).toEqual(['Round 3', 'Round 2', 'Round 1']);
    expect(rounds.getByText('shown').closest('li')?.textContent).toMatch(/Round 3/);
    await fireEvent.click(rounds.getByRole('button', { name: 'Round 1' }));
    expect(onshowround).toHaveBeenCalledWith(1);
  });

  // ATM-1115: each round's own note under the description, newest first, folded to its first line
  it('the rounds’ notes under the description, newest first and folded; the first while it is the summary, not', async () => {
    const page = pageData();
    const notes: Record<number, string | null> = {
      1: 'What changed, **in short**.',
      2: '## Fixed c1\n\nThe parser now [reads it](docs/x.md).',
      3: null,
    };
    page.rounds = page.rounds.map((r) => ({ ...r, note: notes[r.number] }));
    const first = show(page);
    const description = screen.getByRole('region', { name: 'Description' });
    const list = within(description).getByRole('list', { name: 'Round notes' });
    const folds = [...list.querySelectorAll('details')];
    expect(folds.map((d) => d.getAttribute('data-round'))).toEqual(['2']);
    expect(folds.every((d) => !d.open)).toBe(true);
    const line = folds[0].querySelector('summary')?.textContent?.replace(/\s+/g, ' ').trim();
    expect(line).toMatch(/^Round 2 claude:a · .+ Fixed c1$/);
    // Opened, the note in full, through CompMD (its fallback text here)
    await fireEvent.click(folds[0].querySelector('summary')!);
    expect(folds[0].querySelector('.round-note-body')?.textContent).toContain('The parser now');
    // The summary changed since: the first round's note is listed too, last
    page.summary = 'Now about the lexer.';
    first.unmount();
    show(page);
    const listed = within(screen.getByRole('list', { name: 'Round notes' })).getAllByRole('listitem');
    expect(listed.map((li) => li.querySelector('details')?.getAttribute('data-round'))).toEqual(['2', '1']);
  });

  it('no round with a note: no list', () => {
    show();
    expect(screen.queryByRole('list', { name: 'Round notes' })).toBeNull();
  });

  it('no description: says so', () => {
    show(pageData({ summary: '  ' }));
    expect(screen.getByText('No description.')).toBeTruthy();
  });
});

describe('ReviewOverview: the conversation', () => {
  it('lists the review’s own chains only, not the files’', () => {
    const page = pageData({ chains: [chain('t1', null), chain('t2', 'src/a.rs')] });
    const { container } = show(page);
    const aside = container.querySelector('.review-conversation') as HTMLElement;
    expect([...aside.querySelectorAll('[data-chain]')].map((c) => c.getAttribute('data-chain'))).toEqual(['t1']);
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
