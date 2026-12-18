import { fireEvent, render, screen } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import ReviewHeader from '../../src/lib/reviews/ReviewHeader.svelte';
import type { ReviewPageData } from '../../src/lib/reviews/types';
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
  it('names its tasks, the reference and the title, its status and that it needs you', () => {
    show();
    expect(heading()).toBe('[ATM-1] CR-7 Trim the names');
    expect(screen.getByText('Waiting for review')).toBeTruthy();
    expect(screen.getByText('Needs you')).toBeTruthy();
  });

  it('a review of no task names its project; with no project, the reference and title alone', async () => {
    const none = pageData();
    none.review = { ...none.review, tasks: [] };
    const { rerender } = show(none);
    expect(heading()).toBe('ATM CR-7 Trim the names');
    await rerender({ page: none, project: null });
    expect(heading()).toBe('CR-7 Trim the names');
  });

  it('a task’s link opens it through the page’s task links, ⌘-click in a tab of its own', async () => {
    const open = vi.fn();
    show(pageData(), { tasks: { known: () => true, open }, taskHref: (key: string) => `/list?task=${key}` });
    const link = screen.getByRole('link', { name: 'ATM-1' });
    expect(link).toHaveAttribute('href', '/list?task=ATM-1');
    await fireEvent.click(link);
    await fireEvent.click(link, { metaKey: true });
    expect(open.mock.calls).toEqual([
      ['ATM-1', false],
      ['ATM-1', true],
    ]);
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
    await fireEvent.click(screen.getByRole('button', { name: 'Request changes' }));
    expect(onsubmit.mock.calls).toEqual([['request_changes', 'Rename it.']]);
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
    await fireEvent.click(screen.getByRole('button', { name: 'Poke' }));
    await fireEvent.input(screen.getByLabelText('Poke message'), { target: { value: ' Still there? ' } });
    await fireEvent.submit(screen.getByRole('form', { name: 'Poke' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('atm serve isn’t answering');
    expect(screen.getByLabelText('Poke message')).toHaveValue(' Still there? ');
    await fireEvent.submit(screen.getByRole('form', { name: 'Poke' }));
    await vi.waitFor(() => expect(screen.queryByLabelText('Poke message')).toBeNull());
    expect(onpoke.mock.calls).toEqual([['Still there?'], ['Still there?']]);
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
