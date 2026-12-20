import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import ReviewHeader from '../../src/lib/reviews/ReviewHeader.svelte';
import type { ReviewPageData } from '../../src/lib/reviews/types';
import { settled } from './components.helpers';
import { REVIEWER, chain, pageData } from './review-components.helpers';

// A review page's title row (lib/reviews/ReviewHeader.svelte, ATM-745): what it shows, and the forms it owns (Poke,
// Reopen, Submit), reported through its handlers (stubs)

function show(page: ReviewPageData = pageData(), more: Record<string, unknown> = {}) {
  const onsubmit = vi.fn();
  const result = render(ReviewHeader, { page, project: 'ATM', onsubmit, ...more });
  return { ...result, onsubmit };
}

const heading = () => screen.getByRole('heading', { level: 1 }).textContent?.replace(/\s+/g, ' ').trim();
const blocked = (why = 'CR-7 can’t be approved while comments are open: c-t1') =>
  pageData({ chains: [chain('t1', 'src/a.rs')], can: { ...REVIEWER, approve: { ok: false, why } } });

beforeEach(() => vi.spyOn(console, 'error').mockImplementation(() => {}));
afterEach(() => vi.restoreAllMocks());

describe('ReviewHeader: the title row', () => {
  it('names the reference and the title (its tasks are the row below’s), and whose turn it is', () => {
    show();
    expect(heading()).toBe('CR-7 Trim the names');
    const turn = document.getElementById('review-turn')!;
    expect(turn).toHaveTextContent('Waiting on you');
    expect(turn).toHaveClass('yours');
  });

  // §1: whose turn it is, in words, a sign only: it changes no control
  it.each<[string, Partial<ReviewPageData['review']>, string]>([
    ['waiting on its reviewers', { status: 'waiting' }, 'Waiting on Ana'],
    ['waiting on nobody named', { status: 'waiting', reviewers: [] }, 'Waiting on a reviewer'],
    ['sent back', { status: 'changes_requested' }, 'Waiting on claude:a'],
    ['sent back, no author yet', { status: 'changes_requested', author: null }, 'Waiting on its author'],
    ['approved', { status: 'approved' }, 'Approved'],
    ['closed', { status: 'closed' }, 'Closed'],
  ])('the turn, not the reader’s: %s', (_, review, words) => {
    const page = pageData({ needs_you: false });
    page.review = { ...page.review, ...review };
    show(page);
    expect(document.getElementById('review-turn')).toHaveTextContent(words);
    expect(document.getElementById('review-turn')).not.toHaveClass('yours');
  });

  // ATM-1157: beside the actions, no one listening or not known here; nothing while its agent listens; Approve stays
  it('says when no one listens, or it isn’t known here, and Approve stays', async () => {
    const { rerender } = show(pageData({ listener: { kind: 'away', actor: 'claude:a' } }));
    const notice = () => document.getElementById('review-listening');
    expect(notice()).toHaveTextContent('No one is listening');
    expect(notice()).toHaveAttribute('data-listening', 'unheard');
    expect(notice()?.title).toContain('atm review adopt CR-7');
    expect(screen.getByRole('button', { name: 'Approve' })).toBeEnabled();
    await rerender({ page: pageData({ listener: { kind: 'elsewhere', actor: 'claude:a' } }) });
    expect(notice()).toHaveTextContent('Listening: not known here');
    await rerender({ page: pageData({ listener: { kind: 'watching', actor: 'claude:a' } }) });
    expect(notice()).toBeNull();
  });

  it('a review of no task names its project; with no project, the reference and title alone', async () => {
    const none = pageData();
    none.review = { ...none.review, tasks: [] };
    const { rerender } = show(none);
    expect(heading()).toBe('ATM CR-7 Trim the names');
    await rerender({ page: none, project: null });
    expect(heading()).toBe('CR-7 Trim the names');
  });

  it('is drawn where the host wants it, when it gives a place (the app’s title bar)', () => {
    const titleHost = createRawSnippet((row: () => unknown) => ({
      render: () => '<div id="host"></div>',
      setup: (host: Element) => {
        void row;
        host.setAttribute('data-hosted', '');
      },
    }));
    show(pageData(), { titleHost });
    expect(document.querySelector('#host[data-hosted]')).not.toBeNull();
    expect(screen.queryByRole('heading', { level: 1 })).toBeNull();
  });
});

describe('ReviewHeader: the decisions', () => {
  it('Approve is one click while it may be pressed, with the drafts it sends counted on it', async () => {
    const { onsubmit } = show(pageData(), { pendingDrafts: 2 });
    const approve = screen.getByRole('button', { name: /^Approve/ });
    expect(approve.querySelector('#review-pending')?.textContent).toBe('2');
    await fireEvent.click(approve);
    expect(onsubmit.mock.calls).toEqual([['approve', '']]);
  });

  it('Approve blocked: Submit review instead, its Approve disabled saying why, and Request changes sent with the summary', async () => {
    const { onsubmit } = show(blocked());
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    expect(screen.getByRole('button', { name: 'Approve' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Approve' })).toHaveAccessibleDescription(
      'CR-7 can’t be approved while comments are open: c-t1',
    );
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: '  Rename it.  ' } });
    const form = document.querySelector('section.review-submit') as HTMLElement;
    await fireEvent.click(within(form).getByRole('button', { name: 'Request changes' }));
    expect(onsubmit.mock.calls).toEqual([['request_changes', 'Rename it.']]);
  });

  // ATM-1159: on a shared branch, the decision's form says it goes out with the next pull and push; elsewhere nothing
  it('says a decision goes out with the next pull and push on a shared branch', async () => {
    const shared = blocked();
    shared.delivery = 'next_push';
    show(shared);
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    expect(document.getElementById('review-delivery-note')).toHaveTextContent('Pushed with your next pull and push');
  });

  it('says nothing of pushing where everyone reads the decision', async () => {
    show(blocked());
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    expect(document.getElementById('review-delivery-note')).toBeNull();
  });

  // §4: Request changes beside Approve, Close review and Skip task under More, each only as atm allows it
  it('Request changes, Approve, then More, in that order; More only with a decision under it', async () => {
    const { unmount } = show(pageData({ can: { ...REVIEWER, skip: { ok: true } } }), {
      onclose: vi.fn(),
      onskip: vi.fn(),
    });
    const decisions = document.querySelector('.review-decisions') as HTMLElement;
    expect([...decisions.querySelectorAll('button')].map((b) => b.getAttribute('aria-label') ?? b.id)).toEqual([
      'review-request-changes',
      'review-approve',
      'Other decisions',
      'review-more',
    ]);
    await fireEvent.click(screen.getByRole('button', { name: /^More/ }));
    await settled();
    expect(
      [...document.querySelectorAll<HTMLElement>('#review-more-menu [data-more]')].map((item) => [
        item.dataset.more,
        item.textContent?.replace(/\s+/g, ' ').trim(),
      ]),
    ).toEqual([
      ['close', 'Close reviewEnd it without a decision'],
      ['skip', 'Skip taskNot to be done, the review closes with it'],
    ]);
    unmount();
    // Neither offered (no handler, or atm refusing): no More
    show(pageData());
    expect(screen.queryByRole('button', { name: /^More/ })).toBeNull();
  });

  it('no decision allowed: no decisions, and no Poke', () => {
    const none = Object.fromEntries(
      Object.keys(REVIEWER).map((action) => [action, { ok: false, why: 'not yours' }]),
    ) as ReviewPageData['can'];
    show(pageData({ can: none }), { onpoke: vi.fn() });
    expect(screen.queryByRole('button', { name: /Approve|Submit review|Poke/ })).toBeNull();
  });

  it('the summary being written stays when the review changes under it, and empties once its decision is seen', async () => {
    const page = blocked();
    const { rerender } = show(page);
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    const summary = () => screen.getByLabelText('Summary');
    await fireEvent.input(summary(), { target: { value: 'Half written' } });
    await rerender({ page: { ...page, review: { ...page.review, updated: '2026-11-17T11:00:00Z' } } });
    expect(summary()).toHaveValue('Half written');
    await fireEvent.click(screen.getByRole('button', { name: 'Comment' }));
    await rerender({ page: { ...page, review: { ...page.review, updated: '2026-11-17T12:00:00Z' } } });
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    expect(summary()).toHaveValue('');
  });

  it('a form left open on an app tab is there again on that tab, as it was, and on no other', async () => {
    const first = show(blocked(), { appTab: 't1' });
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: 'Kept' } });
    first.unmount();
    const other = show(blocked(), { appTab: 't2' });
    expect(screen.queryByLabelText('Summary')).toBeNull();
    other.unmount();
    show(blocked(), { appTab: 't1' });
    expect(screen.getByLabelText('Summary')).toHaveValue('Kept');
  });
});

describe('ReviewHeader: Poke and Reopen', () => {
  it('a poke is sent with its message; refused, its box stays with the text and why', async () => {
    const onpoke = vi.fn().mockResolvedValueOnce('atm serve isn’t answering').mockResolvedValueOnce(null);
    show(pageData(), { onpoke });
    // CR-487 c24: its icon alone, its words in the tooltip
    const button = screen.getByRole('button', { name: 'Poke the agent' });
    expect(button.textContent?.trim()).toBe('');
    expect(button.title).toMatch(/^Poke the agent:/);
    await fireEvent.click(button);
    await fireEvent.input(screen.getByLabelText('Poke message'), { target: { value: ' Still there? ' } });
    await fireEvent.submit(screen.getByRole('form', { name: 'Poke' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('atm serve isn’t answering');
    expect(screen.getByLabelText('Poke message')).toHaveValue(' Still there? ');
    await fireEvent.submit(screen.getByRole('form', { name: 'Poke' }));
    await vi.waitFor(() => expect(screen.queryByLabelText('Poke message')).toBeNull());
    expect(onpoke.mock.calls).toEqual([['Still there?'], ['Still there?']]);
  });

  // §4: whoever's turn it is, but not for the review's own author, nor on an ended review
  it('Poke the agent: not for its author, nor without a way to send it', () => {
    const own = pageData();
    own.review = { ...own.review, author: 'Ana' };
    const { unmount } = show(own, { onpoke: vi.fn() });
    expect(screen.queryByRole('button', { name: 'Poke the agent' })).toBeNull();
    unmount();
    show(pageData());
    expect(screen.queryByRole('button', { name: 'Poke the agent' })).toBeNull();
  });

  it('an ended review a person may open again: Reopen, sent only with why', async () => {
    const onreopen = vi.fn().mockResolvedValue(null);
    const ended = pageData({
      can: Object.fromEntries(
        Object.keys(REVIEWER).map((action) => [
          action,
          action === 'reopen' ? { ok: true } : { ok: false, why: 'ended' },
        ]),
      ) as ReviewPageData['can'],
    });
    ended.review = { ...ended.review, status: 'approved' };
    show(ended, { onreopen });
    await fireEvent.click(screen.getByRole('button', { name: 'Reopen' }));
    const send = screen.getAllByRole('button', { name: 'Reopen' }).at(-1)!;
    expect(send).toBeDisabled();
    await fireEvent.input(screen.getByLabelText('Why reopen'), { target: { value: 'One more look' } });
    await fireEvent.click(send);
    expect(onreopen.mock.calls).toEqual([['One more look']]);
  });
});
