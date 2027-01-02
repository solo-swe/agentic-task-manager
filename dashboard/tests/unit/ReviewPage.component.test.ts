import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { DocumentResult } from '../../src/lib/documents';
import type { DocumentSource } from '../../src/lib/documents/source';
import ReviewPage from '../../src/lib/reviews/ReviewPage.svelte';
import type { ReviewPage as ReviewPageData, ShownChain, ShownDraft, ViewFile } from '$generated/api';
import { setPref } from '../../src/lib/prefs';
import { forgetTab, THE_BROWSER_PAGE } from '../../src/lib/tab-parked';
import { settled } from './components.helpers';
import { file } from './review-components.helpers';

const loadCompmd = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/compmd', async (actual) => ({ ...(await actual()), loadCompmd }));

const chain = (id: string, path: string | null, more: Partial<ShownChain> = {}, resolved = false): ShownChain => ({
  id,
  anchor: { round: 1, path, side: 'new', lines: path ? [2, 2] : null, quote: null },
  comments: [
    {
      id: `c-${id}`,
      author: 'Ana',
      at: '2026-11-17T10:00:00Z',
      body: `Comment ${id}`,
      resolved,
      replies: [],
      editable: false,
    },
  ],
  placed: path ? [2, 2] : null,
  drifted: null,
  in_view: true,
  ...more,
});

type Permissions = ReviewPageData['can'];
const yes = { ok: true };
const no = (why: string) => ({ ok: false, why });
const REVIEWER: Permissions = {
  approve: yes,
  request_changes: yes,
  comment: yes,
  round: no('rounds are its author’s'),
  close: yes,
  reopen: no('CR-7 is waiting: it can’t be reopened (only an approved or closed review is)'),
  skip: no('CR-7 has no task in review to skip'),
};
const SKIPPABLE: Permissions = { ...REVIEWER, skip: yes };
const SENT_BACK: Permissions = { ...REVIEWER, request_changes: no('CR-7 is changes requested: it can’t be sent back') };
const LIVE: Permissions = { ...REVIEWER, request_changes: no('CR-7 is live: it can’t be sent back') };
const OPEN_WHY = 'CR-7 can’t be approved while comments are open: c-t1';
const ENDED: Permissions = Object.fromEntries(
  ['approve', 'request_changes', 'comment', 'round', 'close', 'reopen', 'skip'].map((a) => [
    a,
    no('CR-7 is approved: it can’t be'),
  ]),
) as Permissions;
const REOPENABLE: Permissions = { ...ENDED, reopen: yes };

function data(more: Partial<ReviewPageData> = {}, view: Partial<ReviewPageData['view']> = {}): ReviewPageData {
  return {
    version: null,
    review: {
      id: 'r1',
      reference: 'CR-7',
      number: 7,
      title: 'Trim the names',
      status: 'waiting',
      tasks: ['ATM-1'],
      author: 'claude:a',
      reviewers: ['Ana'],
      created: '2026-11-17T10:00:00Z',
      updated: '2026-11-17T10:00:00Z',
    },
    summary: 'What changed, **in short**.',
    branch: 'dev/1',
    rounds: [1, 2, 3].map((number) => ({
      number,
      kind: { kind: 'files' },
      ...(number === 2 ? { submodule: 'lib' } : {}),
      files: [{ path: 'src/a.rs', status: 'modified', binary: false }],
      by: 'claude:a',
      at: `2026-11-1${number}`,
    })),
    chains: [],
    drafts: [],
    view: {
      round: 3,
      against: null,
      files: [file('src/b.rs'), file('README.md'), file('src/a.rs')],
      now: false,
      ...view,
    },
    needs_you: true,
    you: 'Ana',
    listener: null,
    delivery: 'here',
    can: REVIEWER,
    ...more,
  };
}

const side = (revision: string): DocumentSource => ({
  id: revision,
  load: async (path): Promise<DocumentResult> => ({
    unchanged: false,
    document: {
      path,
      kind: path.endsWith('.md') ? 'markdown' : 'code',
      language: path.endsWith('.md') ? null : 'text',
      text: revision.startsWith('base') ? 'one\ntwo\n' : 'one\nTWO\n',
      document: '',
      line_offset: 1,
      lines: 2,
      bytes: 8,
      modified_at: null,
      tracked: true,
      commit: null,
      submodule: null,
    },
    validators: {},
  }),
  imageUrl: () => null,
  repositoryLink: () => null,
});

function show(page: ReviewPageData = data(), more: Record<string, unknown> = {}) {
  const handlers = {
    onfile: vi.fn(),
    onround: vi.fn(),
    onviewed: vi.fn(),
    oncomment: vi.fn(),
    onreply: vi.fn(),
    onresolve: vi.fn(),
    onsubmit: vi.fn(),
  };
  const sides = vi.fn(side);
  const result = render(ReviewPage, {
    page,
    project: 'ATM',
    side: sides,
    isViewed: (f: ViewFile) => f.path === 'README.md',
    taskHref: (key: string) => `/projects/p1/list?task=${key}`,
    ...handlers,
    ...more,
  });
  return { ...result, ...handlers, sides };
}

const card = (container: HTMLElement, path: string) =>
  container.querySelector(`.review-file-card[data-file="${path}"]`) as HTMLElement;

const openFiles = (reviewId = 'r1') => sessionStorage.setItem(`atm-review-sidebars:${reviewId}`, '[]');

beforeEach(() => {
  localStorage.clear();
  sessionStorage.clear();
  forgetTab(THE_BROWSER_PAGE);
  setPref('reviewAboutFirstOpen', false);
  vi.spyOn(console, 'error').mockImplementation(() => {});
  loadCompmd.mockRejectedValue(new Error('no CompMD in these tests'));
  Element.prototype.scrollIntoView = vi.fn();
});
afterEach(() => vi.restoreAllMocks());

describe('ReviewPage: the top bar', () => {
  it('names the reference and the title, whose turn it is, its task on the row below, and a link back', async () => {
    const onback = vi.fn();
    const { container } = show(data(), { backHref: '/projects/p1/reviews', onback });
    const top = within(container.querySelector('.review-top') as HTMLElement);
    expect(top.getByRole('heading').textContent?.replace(/\s+/g, ' ').trim()).toBe('CR-7 Trim the names');
    expect(container.querySelector('.review-top .review-project')).toBeNull();
    expect(container.querySelector('.review-bar .review-bar-tasks')?.textContent).toBe('ATM-1');
    expect(container.querySelector('#review-turn')?.textContent?.trim()).toBe('Waiting on you');
    const back = top.getByRole('link', { name: 'Code Reviews' });
    expect(back.getAttribute('title')).toBe('Back to Code Reviews');
    expect(back.querySelector('.icon-arrow-left')).not.toBeNull();
    expect(back.getAttribute('href')).toBe('/projects/p1/reviews');
    await fireEvent.click(back);
    expect(onback).toHaveBeenCalledOnce();
  });

  it('its task is a link: a click opens it, ⌘-click in a tab of its own', async () => {
    const open = vi.fn();
    const { container } = show(data(), { tasks: { known: () => true, open } });
    const link = within(container.querySelector('.review-bar') as HTMLElement).getByRole('link', { name: 'ATM-1' });
    expect(link.getAttribute('href')).toBe('/projects/p1/list?task=ATM-1');
    await fireEvent.click(link);
    expect(open).toHaveBeenLastCalledWith('ATM-1', false);
    await fireEvent.click(link, { metaKey: true });
    expect(open).toHaveBeenLastCalledWith('ATM-1', true);
  });

  it('several tasks: each a link; a review of no task names its project in its title instead', () => {
    const page = data();
    page.review = { ...page.review, tasks: ['ATM-1', 'ATM-2'] };
    const { container, unmount } = show(page);
    const tasks = container.querySelector('.review-bar-tasks') as HTMLElement;
    expect(tasks.textContent?.replace(/\s+/g, ' ').trim()).toBe('ATM-1, ATM-2');
    expect([...tasks.querySelectorAll('a')].map((a) => a.textContent)).toEqual(['ATM-1', 'ATM-2']);
    unmount();
    const none = data();
    none.review = { ...none.review, tasks: [] };
    show(none);
    expect(screen.getByRole('heading', { level: 1 }).textContent?.replace(/\s+/g, ' ').trim()).toBe(
      'ATM CR-7 Trim the names',
    );
  });

  it('without tasks, a project name, the reader’s turn or a way back: the reference and title alone', () => {
    const page = data({ needs_you: false });
    page.review = { ...page.review, tasks: [] };
    const { container } = show(page, { project: null });
    expect(screen.getByRole('heading', { level: 1 }).textContent?.replace(/\s+/g, ' ').trim()).toBe(
      'CR-7 Trim the names',
    );
    expect(container.querySelector('#review-turn')?.textContent?.trim()).toBe('Waiting on Ana');
    expect(container.querySelector('.review-bar-tasks')).toBeNull();
    expect(screen.queryByRole('link', { name: 'Code Reviews' })).toBeNull();
  });

  it('shows a problem as an alert', () => {
    show(data(), { problem: "the review's author can't decide it" });
    expect(screen.getByRole('alert').textContent).toBe("the review's author can't decide it");
  });

  it('one page, no tabs: the files, the diffs and the threads at once; the counts on the threads’ filter', () => {
    const { container } = show(
      data({ chains: [chain('t1', 'src/a.rs'), chain('t2', null), chain('t3', 'src/b.rs', {}, true)] }),
    );
    expect(screen.queryAllByRole('tab')).toEqual([]);
    expect(container.querySelector('.review-files')).not.toBeNull();
    expect(container.querySelectorAll('.review-file-card')).toHaveLength(3);
    expect(container.querySelector('#review-threads .review-conversation')).not.toBeNull();
    expect(container.querySelector('#review-counts')).toBeNull();
    const counted = (id: string) => container.querySelector(`#review-threads [data-filter="${id}"] .review-count`);
    expect([counted('open')?.textContent, counted('resolved')?.textContent]).toEqual(['2', '1']);
    expect(screen.getByRole('button', { name: 'Threads: 3, 2 open' })).toHaveTextContent(/Threads\s*3/);
  });

  it('updates held: the icon beside the poke counts and shows them; so does the toast, gone after 5 s', async () => {
    vi.useFakeTimers();
    try {
      const onshowupdates = vi.fn();
      const ontoast = vi.fn();
      const updates = { words: '2 new replies · round 4', total: 3, closed: false, round: 4 };
      const first = show(data(), { updates, onshowupdates, ontoast });
      const icon = first.container.querySelector('#review-updates') as HTMLButtonElement;
      expect(icon).toHaveTextContent('3');
      expect(icon).toHaveAccessibleName('Show 3 updates: 2 new replies · round 4');
      expect(icon.closest('.review-title-row')).not.toBeNull();
      const toast = screen.getByRole('status');
      expect(toast).toHaveTextContent(
        'There are new comments or updates on this review. Click to show them. 2 new replies · round 4',
      );
      expect(screen.getByRole('button', { name: /Round 4 new/ })).toBeInTheDocument();
      await fireEvent.click(within(toast).getByRole('button', { name: /Click to show them/ }));
      await fireEvent.click(icon);
      expect(onshowupdates).toHaveBeenCalledTimes(2);
      vi.advanceTimersByTime(4900);
      expect(ontoast).not.toHaveBeenCalled();
      vi.advanceTimersByTime(200);
      expect(ontoast).toHaveBeenLastCalledWith(false);
      first.unmount();
      const closed = show(data(), { updates: { ...updates, closed: true }, onshowupdates, ontoast });
      expect(screen.queryByRole('status')).toBeNull();
      expect(closed.container.querySelector('#review-updates')).toHaveTextContent('3');
      closed.unmount();
      const none = show(data());
      expect(screen.queryByRole('status')).toBeNull();
      expect(none.container.querySelector('#review-updates')).toBeNull();
      expect(screen.queryByRole('button', { name: /Round \d new/ })).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it('Ctrl+B closes and opens the files, Ctrl+Alt+B the threads; kept for this review when it opens again, not for another', async () => {
    const first = show();
    const shown = (c: HTMLElement) => [
      !c.querySelector('.review-pane')?.hasAttribute('hidden'),
      !c.querySelector('#review-threads')?.hasAttribute('hidden'),
    ];
    expect(shown(first.container)).toEqual([false, true]);
    await fireEvent.keyDown(window, { key: 'b', code: 'KeyB', ctrlKey: true });
    expect(shown(first.container)).toEqual([true, true]);
    await fireEvent.keyDown(window, { key: 'b', code: 'KeyB', ctrlKey: true, altKey: true });
    expect(shown(first.container)).toEqual([true, false]);
    first.unmount();
    expect(shown(show().container)).toEqual([true, false]);
    document.body.innerHTML = '';
    const other = data();
    other.review = { ...other.review, id: 'r-other' };
    expect(shown(show(other).container)).toEqual([false, true]);
  });

  it('the files and the threads close by the toggles in their headers, and open again from the diffs’ header', async () => {
    const { container } = show();
    const files = () => container.querySelector('#review-files-toggle') as HTMLButtonElement;
    const threads = () => container.querySelector('#review-threads-toggle') as HTMLButtonElement;
    expect(files().closest('.review-tools')).not.toBeNull();
    expect(threads().closest('.review-threads-head')).not.toBeNull();
    expect([files(), threads()].map((b) => b.getAttribute('aria-pressed'))).toEqual(['false', 'true']);
    await fireEvent.click(files());
    expect(files().closest('.review-files-head')).not.toBeNull();
    await fireEvent.click(files());
    await fireEvent.click(threads());
    expect([files(), threads()].map((b) => b.getAttribute('aria-pressed'))).toEqual(['false', 'false']);
    expect(files().closest('.review-tools')).not.toBeNull();
    expect(threads().closest('.review-tools')).not.toBeNull();
    expect(container.querySelectorAll('#review-files-toggle, #review-threads-toggle')).toHaveLength(2);
    expect(container.querySelector('.review-pane')).toHaveAttribute('hidden');
    expect(container.querySelector('#review-threads')).toHaveAttribute('hidden');
    expect(container.querySelector('.review-split')).toHaveClass('no-files', 'no-threads');
    await fireEvent.click(files());
    expect(container.querySelector('.review-pane')).not.toHaveAttribute('hidden');
    expect(files().closest('.review-files-head')).not.toBeNull();
    expect(container.querySelector('.review-files')).not.toBeNull();
    const row = container.querySelector('.review-title-row') as HTMLElement;
    expect(row.querySelector('.review-bar #review-round')).not.toBeNull();
    expect(row.querySelector('.review-bar .review-title-task')).not.toBeNull();
    expect(row.querySelector('.review-states + .review-bar')).not.toBeNull();
  });
});

describe('ReviewPage: its About (ATM-1456)', () => {
  const popup = (container: HTMLElement) => container.querySelector('#review-about-overlay') as HTMLElement;

  it('the MORE pill by the title should open its description and facts; the threads hold only the comments', async () => {
    const { container } = show(data({ chains: [chain('t1', 'src/a.rs'), chain('t2', null, {}, true)] }));
    expect(popup(container)).not.toHaveClass('open');
    const pill = container.querySelector('.review-title-row #review-about-open') as HTMLButtonElement;
    expect(pill).toHaveTextContent('More');
    expect(pill.previousElementSibling).toHaveClass('review-title');
    expect(pill.nextElementSibling).toHaveClass('review-states');
    await fireEvent.click(pill);
    expect(popup(container)).toHaveClass('open');
    await vi.waitFor(() =>
      expect(container.querySelector('#review-about-text')?.textContent).toContain('What changed'),
    );
    expect(container.querySelector('#review-facts')?.textContent?.replace(/\s+/g, ' ').trim()).toBe(
      'claude:a · decided by Ana · dev/1 · 3 files, +3 −3',
    );
    const threads = container.querySelector('#review-threads') as HTMLElement;
    expect(threads.querySelector('#review-facts, #review-about-text')).toBeNull();
    expect(threads.querySelector('.review-conversation [data-chain="t2"]')).not.toBeNull();
  });

  it('opened the first time a review opens should open by itself, and not the next time', async () => {
    setPref('reviewAboutFirstOpen', true);
    const first = show();
    expect(popup(first.container)).toHaveClass('open');
    await fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    expect(popup(first.container)).not.toHaveClass('open');
    first.unmount();
    expect(popup(show().container)).not.toHaveClass('open');
  });

  it('says when nobody is named, and that there is no description; no branch, tasks as text without links', async () => {
    const page = data({ summary: '  ', branch: null });
    page.review = { ...page.review, author: null, reviewers: [] };
    const { container } = show(page, { taskHref: undefined });
    await fireEvent.click(container.querySelector('#review-about-open')!);
    expect(screen.getByText('No description.')).toBeTruthy();
    expect(container.querySelector('#review-facts')?.textContent?.replace(/\s+/g, ' ').trim()).toBe(
      'nobody yet · decided by anyone but its author · 3 files, +3 −3',
    );
    expect(screen.queryByRole('link', { name: 'ATM-1' })).toBeNull();
    expect(container.querySelector('.review-bar-tasks')?.textContent).toBe('ATM-1');
  });

  it('the review’s own chains, and a comment of one’s own on it; an empty one isn’t sent, Cancel sends nothing', async () => {
    const { oncomment, container } = show(data({ chains: [chain('t3', null), chain('t4', 'src/a.rs')] }));
    expect(container.querySelector('.review-conversation [data-comment="c-t3"]')).not.toBeNull();
    expect(container.querySelector('.review-conversation [data-comment="c-t4"]')).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Comment on the review' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByLabelText('Comment')).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Comment on the review' }));
    const save = within(container.querySelector('.review-composer') as HTMLElement).getByRole('button', {
      name: 'Comment',
    });
    expect(save).toBeDisabled();
    await fireEvent.input(screen.getByLabelText('Comment'), { target: { value: '  Looks good.  ' } });
    await fireEvent.click(save);
    expect(oncomment).toHaveBeenCalledOnce();
    expect(oncomment).toHaveBeenCalledWith({ path: null, picked: null, body: 'Looks good.' });
    expect(screen.queryByLabelText('Comment')).toBeNull();
  });
});

describe('ReviewPage: Diffs', () => {
  const diffs = async (page = data(), more: Record<string, unknown> = {}) => show(page, more);

  const roundMenu = () => document.getElementById('review-round') as HTMLButtonElement;
  const startButton = () => document.getElementById('review-against') as HTMLButtonElement;
  const items = (menu: string) =>
    [...document.querySelectorAll<HTMLElement>(`#${menu} [data-round]`)].map((item) => [
      item.dataset.round,
      [...item.querySelectorAll('.review-menu-text > span:not(.review-range-by)')]
        .map((s) => s.textContent?.trim())
        .join(' · '),
      item.getAttribute('aria-checked'),
      item.hasAttribute('data-disabled'),
    ]);

  const layout = async () => {
    const trigger = document.getElementById('review-layout') as HTMLButtonElement;
    if (trigger.dataset.state !== 'open') await fireEvent.click(trigger);
    await settled();
  };
  const pickLayout = async (name: 'Split' | 'Unified' | 'Final') => {
    await layout();
    const item = document.querySelector(`#review-layout-menu [data-layout="${name.toLowerCase()}"]`);
    await fireEvent.click(item as HTMLElement);
    await settled();
  };
  const annotate = async () => {
    await layout();
    return document.getElementById('review-annotate');
  };

  it('Annotations: offered with a host, off by default; on, a line under the pointer is asked of at its round’s commit', async () => {
    const commits = data();
    commits.rounds = commits.rounds.map((r) => ({ ...r, kind: { kind: 'range', base: 'base1', head: 'head2' } }));
    commits.view.files = commits.view.files.map((f) => ({ ...f, after: 'tree2', annotated_at: 'head2' }));
    show(commits);
    expect(await annotate()).toBeNull();
    document.body.innerHTML = '';
    const annotations = { load: vi.fn(async () => null), open: vi.fn() };
    const { container } = show(commits, { annotations });
    expect(await annotate()).toHaveAttribute('aria-checked', 'false');
    expect(container.querySelector('.diff-code.annotating')).toBeNull();
    await fireEvent.click((await annotate()) as HTMLElement);
    expect(await annotate()).toHaveAttribute('aria-checked', 'true');
    expect(JSON.parse(localStorage.getItem('atm-review-layout') ?? '{}')).toMatchObject({ annotate: true });
    const run = (await vi.waitFor(() => {
      const found = card(container, 'src/a.rs').querySelector('.diff-new .diff-code.annotating');
      if (!found) throw new Error('not drawn yet');
      return found;
    })) as HTMLElement;
    await fireEvent.mouseMove(run, { clientY: 5 });
    await vi.waitFor(() => expect(annotations.load).toHaveBeenCalledWith('src/a.rs', 'head2', 1));
    document.body.innerHTML = '';
    const unannotated = data();
    unannotated.view.files = unannotated.view.files.map((f) => ({ ...f, annotated_at: null }));
    const trees = show(unannotated, { annotations });
    expect(await annotate()).toHaveAttribute('aria-checked', 'true');
    expect(trees.container.querySelector('.diff-code.annotating')).toBeNull();
    expect(await annotate()).toHaveAttribute('data-disabled');
    expect(document.getElementById('review-annotate')?.textContent).toContain('Not on this round');
  });

  it('Annotations with Rendered remembered: a review of code alone is annotated, there is nothing to turn off', async () => {
    localStorage.setItem('atm-review-layout', JSON.stringify({ view: 'rendered', annotate: true }));
    const commits = data();
    commits.view.files = commits.view.files.map((f) => ({ ...f, after: 'tree2', annotated_at: 'head2' }));
    const annotations = { load: vi.fn(async () => null), open: vi.fn() };
    const { container } = show(commits, { annotations });
    expect(await annotate()).not.toHaveAttribute('data-disabled');
    await vi.waitFor(() => expect(card(container, 'src/a.rs').querySelector('.diff-code.annotating')).not.toBeNull());
    localStorage.removeItem('atm-review-layout');
  });

  it('the range: the round shown against the baseline; each end lists the rounds, an end that can’t be disabled', async () => {
    const page = data();
    page.rounds = page.rounds.map((r) => (r.number === 2 ? { ...r, note: '## Fixed c1\n\nAnd the lexer.' } : r));
    const { onround } = await diffs(page);
    expect(roundMenu().textContent?.trim()).toBe('Round 3');
    expect(startButton().textContent?.trim()).toBe('baseline');
    await fireEvent.click(roundMenu());
    await settled();
    expect(items('review-round-menu')).toEqual([
      ['3', 'Round 3', 'true', false],
      ['2', 'Round 2 · Fixed c1', 'false', false],
      ['1', 'Round 1', 'false', false],
    ]);
    expect(document.querySelector('#review-round-menu [data-round="2"] .review-range-by')?.textContent).toContain(
      'claude:a',
    );
    await fireEvent.click(document.querySelector('#review-round-menu [data-round="2"]') as HTMLElement);
    await fireEvent.click(startButton());
    await settled();
    expect(items('review-against-menu')).toEqual([
      ['3', 'Round 3', 'false', true],
      ['2', 'Round 2 · Fixed c1', 'false', false],
      ['1', 'Round 1', 'false', false],
      ['0', 'Baseline · Where the review started', 'true', false],
    ]);
    await fireEvent.click(document.querySelector('#review-against-menu [data-round="1"]') as HTMLElement);
    expect(onround.mock.calls).toEqual([
      [2, null],
      [3, 1],
    ]);
  });

  it('a round against an earlier one: both ends named; a new end at or before the start goes back to the baseline', async () => {
    const { onround } = await diffs(data({}, { round: 3, against: 2 }));
    expect(roundMenu().textContent?.trim()).toBe('Round 3');
    expect(startButton().textContent?.trim()).toBe('Round 2');
    await fireEvent.click(roundMenu());
    await settled();
    expect(items('review-round-menu').map(([n, , , disabled]) => [n, disabled])).toEqual([
      ['3', false],
      ['2', true],
      ['1', true],
    ]);
    await fireEvent.click(startButton());
    await settled();
    await fireEvent.click(document.querySelector('#review-against-menu [data-round="0"]') as HTMLElement);
    expect(onround).toHaveBeenLastCalledWith(3, null);
  });

  it('the round shown’s note in its About, folded to its first line; a round without one: none', async () => {
    const page = data();
    page.rounds = page.rounds.map((r) => (r.number === 3 ? { ...r, note: 'Fixed c1.\n\nAnd the lexer.' } : r));
    const first = await diffs(page);
    await fireEvent.click(first.container.querySelector('#review-about-open')!);
    const note = document.getElementById('review-round-note') as HTMLDetailsElement;
    expect(note.closest('#review-about-panel')).not.toBeNull();
    expect(note.open).toBe(false);
    expect(note.querySelector('summary')?.textContent?.replace(/\s+/g, ' ').trim()).toBe("Round 3's note Fixed c1.");
    first.unmount();
    await diffs(data({}, { round: 2 }));
    expect(document.getElementById('review-round-note')).toBeNull();
  });

  const liveReview = (baselineOk: boolean) => {
    const live = data({}, { round: 1, now: true });
    live.rounds = [];
    live.review = { ...live.review, status: 'live', baseline: 'a1b2c3d4e5'.repeat(4) };
    live.can = {
      ...live.can,
      baseline: baselineOk ? { ok: true } : no('CR-7 is closed: it can’t change its baseline'),
    };
    return live;
  };
  const baselineForm = () => document.getElementById('review-baseline-form');
  const compare = () => baselineForm()?.querySelector('button[type="submit"]') as HTMLButtonElement;

  it('a live review: its baseline in place of the round menu; another one asked for is sent, refused it says why', async () => {
    const onbaseline = vi.fn(async (revision: string) => (revision === 'nope' ? "nope isn't a commit here" : null));
    const { unmount } = await diffs(liveReview(true), { onbaseline });
    expect(roundMenu()).toBeNull();
    const picker = document.getElementById('review-baseline') as HTMLButtonElement;
    expect(picker.textContent?.trim()).toBe('Working copy against a1b2c3d');
    expect(screen.getByText('Following the working copy')).toBeTruthy();
    const ask = async (revision: string) => {
      await fireEvent.click(picker);
      await settled();
      const box = document.getElementById('review-baseline-revision') as HTMLInputElement;
      await fireEvent.input(box, { target: { value: ` ${revision} ` } });
      expect(compare().textContent?.trim()).toBe('Compare');
      await fireEvent.click(compare());
      await settled();
    };
    await ask('nope');
    expect(baselineForm()?.querySelector('[role="alert"]')?.textContent).toBe("nope isn't a commit here");
    expect((document.getElementById('review-baseline-revision') as HTMLInputElement).value).toBe(' nope ');
    await fireEvent.input(document.getElementById('review-baseline-revision') as HTMLInputElement, {
      target: { value: 'main' },
    });
    await fireEvent.click(compare());
    await settled();
    expect(onbaseline.mock.calls).toEqual([['nope'], ['main']]);
    expect(baselineForm()).toBeNull();
    unmount();
  });

  it('a live review atm doesn’t let this reader compare with another commit: its baseline said, nothing to change', async () => {
    await diffs(liveReview(false), { onbaseline: vi.fn() });
    const shown = document.getElementById('review-baseline') as HTMLElement;
    expect(shown.tagName).toBe('SPAN');
    expect(shown.textContent?.trim()).toBe('Working copy against a1b2c3d');
    expect(roundMenu()).toBeNull();
  });

  it('the files as a tree, each with how it changed and its viewed tick; the ones viewed counted', async () => {
    const { container } = await diffs(
      data({}, { files: [file('src/b.rs'), file('README.md'), file('src/new.rs', { status: 'added', before: null })] }),
    );
    const rows = [...container.querySelectorAll('.review-files li')].map((li) =>
      li.textContent?.replace(/\s+/g, ' ').trim(),
    );
    expect(rows).toEqual(['src', 'M b.rs +1 −1', 'A new.rs +1 −1', 'M README.md +1 −1']);
    expect(container.querySelector('.review-folder .icon-folder')).not.toBeNull();
    expect((screen.getAllByLabelText('Viewed README.md')[0] as HTMLInputElement).checked).toBe(true);
    expect((screen.getAllByLabelText('Viewed src/b.rs')[0] as HTMLInputElement).checked).toBe(false);
    expect(screen.getByText('1 of 3 viewed')).toBeTruthy();
  });

  it('every file a card, in the tree’s order; a file viewed is folded, its diff not made, its sides not read', async () => {
    const { container, sides } = await diffs();
    expect([...container.querySelectorAll('.review-file-card')].map((c) => (c as HTMLElement).dataset.file)).toEqual([
      'src/a.rs',
      'src/b.rs',
      'README.md',
    ]);
    await vi.waitFor(() => expect(container.querySelectorAll('.diff-view')).toHaveLength(2));
    expect(card(container, 'README.md')).toHaveClass('folded');
    expect(card(container, 'README.md').querySelector('.diff-view')).toBeNull();
    expect(sides.mock.calls.map(([r]) => r).sort()).toEqual(['base1', 'base1', 'head2', 'head2']);
  });

  it('the fold opens a file viewed, and folds one not; ticking a file viewed folds it again', async () => {
    const { container, onviewed } = await diffs();
    await fireEvent.click(screen.getByRole('button', { name: 'Show README.md' }));
    expect(card(container, 'README.md')).not.toHaveClass('folded');
    await fireEvent.click(screen.getByRole('button', { name: 'Hide src/b.rs' }));
    expect(card(container, 'src/b.rs')).toHaveClass('folded');
    await fireEvent.click(within(card(container, 'README.md')).getByLabelText('Viewed README.md'));
    expect(onviewed).toHaveBeenCalledWith(expect.objectContaining({ path: 'README.md' }));
    expect(card(container, 'README.md')).toHaveClass('folded');
  });

  function laidOut(container: HTMLElement) {
    const list = container.querySelector('.review-diffs') as HTMLElement;
    const grown = { by: 0 };
    list.getBoundingClientRect = () => ({ top: 0, bottom: 800 }) as DOMRect;
    container.querySelectorAll<HTMLElement>('.review-file-card').forEach((c, i) => {
      c.getBoundingClientRect = () => {
        const top = (i + 1) * 1000 + grown.by - list.scrollTop;
        return { top, bottom: top + 900 } as DOMRect;
      };
    });
    const topOf = (path: string) => card(container, path).getBoundingClientRect().top;
    return { list, grown, topOf };
  }

  it('a click in the tree goes to the file’s card and puts it in the address; a tick there marks it viewed', async () => {
    const { container, onfile, onviewed } = await diffs();
    const { topOf } = laidOut(container);
    await fireEvent.click(within(container.querySelector('.review-files') as HTMLElement).getByText('a.rs'));
    expect(onfile).not.toHaveBeenCalled();
    await vi.waitFor(() => expect(onfile).toHaveBeenCalledWith('src/a.rs'));
    expect(topOf('src/a.rs')).toBe(0);
    expect(container.querySelector('.review-file.current [data-file]')?.getAttribute('data-file')).toBe('src/a.rs');
    await fireEvent.click(
      within(container.querySelector('.review-files') as HTMLElement).getByLabelText('Viewed src/b.rs'),
    );
    expect(onviewed).toHaveBeenCalledWith(expect.objectContaining({ path: 'src/b.rs' }));
  });

  it('the file gone to stays at the top while the cards above it grow, and after the reader scrolls, what they left there stays', async () => {
    const resized: ResizeObserverCallback[] = [];
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(callback: ResizeObserverCallback) {
          resized.push(callback);
        }
        observe() {}
        disconnect() {}
      },
    );
    try {
      const { container } = await diffs();
      const { list, grown, topOf } = laidOut(container);
      await fireEvent.click(within(container.querySelector('.review-files') as HTMLElement).getByText('a.rs'));
      const grow = (by: number) => {
        grown.by += by;
        resized.forEach((callback) => callback([], {} as ResizeObserver));
      };
      expect(topOf('src/a.rs')).toBe(0);
      grow(300);
      expect(topOf('src/a.rs')).toBe(0);
      list.scrollTop += 100;
      await fireEvent.scroll(list);
      grow(300);
      expect(topOf('src/a.rs')).toBe(-100);
      await fireEvent.keyDown(window, { key: ']' });
      grow(300);
      expect(topOf('src/b.rs')).toBe(0);
      await fireEvent.click(screen.getByRole('button', { name: 'Next change' }));
      const at = topOf('src/b.rs');
      grow(300);
      expect(topOf('src/b.rs')).toBe(at);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('the address’s file is gone to when the page opens, without writing the address again', async () => {
    const rect = HTMLElement.prototype.getBoundingClientRect;
    HTMLElement.prototype.getBoundingClientRect = function (this: HTMLElement) {
      const list = this.parentElement;
      if (!this.classList.contains('review-file-card') || !list) return { top: 0, bottom: 800 } as DOMRect;
      const top = ([...list.children].indexOf(this) + 1) * 1000 - list.scrollTop;
      return { top, bottom: top + 900 } as DOMRect;
    };
    try {
      const { container, onfile } = show(data(), { file: 'src/a.rs' });
      await vi.waitFor(() =>
        expect(container.querySelector('.review-file.current [data-file]')?.getAttribute('data-file')).toBe('src/a.rs'),
      );
      expect(card(container, 'src/a.rs').getBoundingClientRect().top).toBe(0);
      expect(onfile).not.toHaveBeenCalled();
    } finally {
      HTMLElement.prototype.getBoundingClientRect = rect;
    }
  });

  describe('the tree’s folders fold', () => {
    const treeRows = (container: HTMLElement) =>
      [...container.querySelectorAll('.review-files li')].map((li) => li.textContent?.replace(/\s+/g, ' ').trim());
    beforeEach(() => {
      sessionStorage.clear();
      openFiles();
    });

    it('a folder collapses and expands by a click, or ← and →; folded, it sums its files', async () => {
      const { container } = await diffs(data({ chains: [chain('k1', 'src/a.rs')] }));
      const folder = () => container.querySelector('.review-folder[data-folder="src"]') as HTMLElement;
      expect(container.querySelector('[role="tree"]')).not.toBeNull();
      expect(folder()).toHaveAttribute('aria-expanded', 'true');
      await fireEvent.click(screen.getByRole('button', { name: 'Collapse src' }));
      expect(folder()).toHaveAttribute('aria-expanded', 'false');
      expect(treeRows(container)).toEqual(['src 2 files · 1 with comments · none viewed', 'M README.md +1 −1']);
      await fireEvent.keyDown(screen.getByRole('button', { name: 'Expand src' }), { key: 'ArrowRight' });
      expect(folder()).toHaveAttribute('aria-expanded', 'true');
      expect(treeRows(container)).toHaveLength(4);
      await fireEvent.keyDown(screen.getByRole('button', { name: 'Collapse src' }), { key: 'ArrowLeft' });
      expect(folder()).toHaveAttribute('aria-expanded', 'false');
      await fireEvent.keyDown(screen.getByRole('button', { name: 'Expand src' }), { key: 'ArrowUp' });
      expect(folder()).toHaveAttribute('aria-expanded', 'false');
    });

    it('Collapse all and Expand all; a tree without folders offers neither', async () => {
      const { container, unmount } = await diffs();
      await fireEvent.click(screen.getByRole('button', { name: 'Collapse all folders' }));
      expect(treeRows(container)).toEqual(['src 2 files · none viewed', 'M README.md +1 −1']);
      await fireEvent.click(screen.getByRole('button', { name: 'Expand all folders' }));
      expect(treeRows(container)).toHaveLength(4);
      unmount();
      await diffs(data({}, { files: [file('README.md')] }));
      expect(screen.queryByRole('button', { name: 'Collapse all folders' })).toBeNull();
    });

    it('what is folded is kept for the session, per review; going to a file in a folded folder opens it', async () => {
      const first = await diffs();
      await fireEvent.click(screen.getByRole('button', { name: 'Collapse src' }));
      first.unmount();
      const again = await diffs();
      expect(screen.getByRole('button', { name: 'Expand src' })).toBeTruthy();
      again.unmount();
      const other = data();
      other.review = { ...other.review, id: 'another' };
      openFiles('another');
      const elsewhere = await diffs(other);
      expect(screen.getByRole('button', { name: 'Collapse src' })).toBeTruthy();
      elsewhere.unmount();
      const { container } = show(data(), { file: 'src/a.rs' });
      await vi.waitFor(() =>
        expect(container.querySelector('.review-file.current [data-file]')?.getAttribute('data-file')).toBe('src/a.rs'),
      );
      expect(container.querySelector('.review-folder[data-folder="src"]')).toHaveAttribute('aria-expanded', 'true');
    });
  });

  it('a binary file is listed, not shown; a view with no files says so', async () => {
    const binary = await diffs(data({}, { files: [file('logo.png', { binary: true, patch: '' })] }));
    expect(screen.getByText('A binary file: listed, not shown.')).toBeTruthy();
    expect(binary.container.querySelector('.diff-view')).toBeNull();
    expect(screen.getByText('bin')).toBeTruthy();
    binary.unmount();
    await diffs(data({}, { files: [] }));
    expect(screen.getByText('No files changed here.')).toBeTruthy();
  });

  it('a drifted chain links to where it was made', async () => {
    const drifted = chain('t2', 'src/b.rs', { drifted: { round: 1, lines: [7, 8] }, placed: null });
    const { onround } = await diffs(data({ chains: [drifted] }));
    await fireEvent.click(screen.getByRole('button', { name: /see it where it was made, round 1, lines 7–8/ }));
    expect(onround).toHaveBeenCalledWith(1, null);
  });

  it('a comment on a file’s lines is written in the threads (ATM-1375), at its place among them, and goes to the page with the file', async () => {
    const { container, oncomment } = await diffs();
    await vi.waitFor(() => expect(card(container, 'src/a.rs').querySelector('[aria-label="Line 2"]')).not.toBeNull());
    const two = [...card(container, 'src/a.rs').querySelectorAll('.diff-new [aria-label="Line 2"]')][0];
    await fireEvent.mouseDown(two, { button: 0 });
    await fireEvent.mouseUp(window);
    expect(card(container, 'src/a.rs').querySelector('.diff-composer')).toBeNull();
    const threads = container.querySelector('#review-threads') as HTMLElement;
    const box = await within(threads).findByRole('textbox', { name: 'Comment on src/a.rs · Line 2' });
    await fireEvent.input(box, { target: { value: 'Why?' } });
    await fireEvent.click(
      within(threads.querySelector('.new-thread') as HTMLElement).getByRole('button', { name: 'Comment' }),
    );
    expect(oncomment).toHaveBeenCalledWith({
      path: 'src/a.rs',
      picked: { side: 'new', lines: [2, 2], quote: 'TWO' },
      body: 'Why?',
    });
    await vi.waitFor(() => expect(threads.querySelector('.new-thread')).toBeNull());
    expect(card(container, 'src/a.rs').querySelector('.diff-line.picked')).toBeNull();
  });

  it('a new thread is canceled by Escape, its lines let go; picking others moves it there, its text kept (ATM-1375)', async () => {
    const { container } = await diffs();
    await vi.waitFor(() => expect(card(container, 'src/a.rs').querySelector('[aria-label="Line 2"]')).not.toBeNull());
    const line = (n: number) =>
      [...card(container, 'src/a.rs').querySelectorAll(`.diff-new [aria-label="Line ${n}"]`)][0];
    await fireEvent.mouseDown(line(2), { button: 0 });
    await fireEvent.mouseUp(window);
    const threads = container.querySelector('#review-threads') as HTMLElement;
    await fireEvent.input(await within(threads).findByRole('textbox', { name: 'Comment on src/a.rs · Line 2' }), {
      target: { value: 'Half' },
    });
    await fireEvent.mouseDown(line(1), { button: 0 });
    await fireEvent.mouseUp(window);
    const moved = await within(threads).findByRole('textbox', { name: 'Comment on src/a.rs · Line 1' });
    expect((moved as HTMLTextAreaElement).value).toBe('Half');
    await fireEvent.keyDown(moved, { key: 'Escape' });
    await vi.waitFor(() => expect(threads.querySelector('.new-thread')).toBeNull());
    expect(card(container, 'src/a.rs').querySelector('.diff-line.picked')).toBeNull();
  });

  it('keys: ] and [ go to the next and previous file, none past either end; v marks the file at the top viewed', async () => {
    const { onfile, onviewed, container } = await diffs();
    const current = () => container.querySelector('.review-file.current [data-file]')?.getAttribute('data-file');
    await fireEvent.keyDown(window, { key: '[' });
    expect(current()).toBeUndefined();
    await fireEvent.keyDown(window, { key: ']' });
    expect(current()).toBe('src/b.rs');
    await fireEvent.keyDown(window, { key: ']' });
    await fireEvent.keyDown(window, { key: ']' });
    expect(current()).toBe('README.md');
    await vi.waitFor(() => expect(onfile).toHaveBeenCalled());
    expect(onfile.mock.calls).toEqual([['README.md']]);
    await fireEvent.keyDown(window, { key: 'v' });
    expect(onviewed).toHaveBeenCalledWith(expect.objectContaining({ path: 'README.md' }));
    await fireEvent.keyDown(window, { key: '[' });
    expect(current()).toBe('src/b.rs');
    await vi.waitFor(() => expect(onfile.mock.calls.at(-1)).toEqual(['src/b.rs']));
  });

  it('keys are not taken while typing', async () => {
    const { onfile } = show();
    await fireEvent.click(screen.getByRole('button', { name: 'Comment on the review' }));
    await fireEvent.keyDown(screen.getByLabelText('Comment'), { key: ']' });
    expect(onfile).not.toHaveBeenCalled();
  });

  it('Wrap: in Unified and in Split it wraps every file’s lines, kept for the next page', async () => {
    localStorage.removeItem('atm-review-layout');
    const { container, unmount } = await diffs(data({}, { files: [file('src/a.rs')] }));
    await vi.waitFor(() => expect(container.querySelector('.diff-view')).not.toBeNull());
    const wrap = async () => {
      await layout();
      return document.getElementById('review-wrap') as HTMLElement;
    };
    await pickLayout('Unified');
    expect(await wrap()).toHaveAttribute('aria-checked', 'false');
    await fireEvent.click(await wrap());
    expect(await wrap()).toHaveAttribute('aria-checked', 'true');
    await vi.waitFor(() => expect(container.querySelector('.diff-code.wrap')).not.toBeNull());
    await pickLayout('Split');
    expect(await wrap()).toHaveAttribute('aria-checked', 'true');
    await vi.waitFor(() => expect(container.querySelectorAll('.diff-old .diff-code.wrap').length).toBeGreaterThan(0));
    expect(container.querySelectorAll('.diff-new .diff-code.wrap').length).toBeGreaterThan(0);
    await pickLayout('Unified');
    unmount();
    await diffs(data({}, { files: [file('src/a.rs')] }));
    expect(await wrap()).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByRole('button', { name: /^Layout: Unified/ })).toBeInTheDocument();
  });

  it('Split or Unified for every file, kept for the next review page; Source or Rendered only with a Markdown file', async () => {
    const { container, unmount } = await diffs(data({}, { files: [file('src/b.rs'), file('src/a.rs')] }));
    await vi.waitFor(() => expect(container.querySelectorAll('.diff-view')).toHaveLength(2));
    expect(screen.queryByRole('button', { name: 'Rendered' })).toBeNull();
    await pickLayout('Unified');
    expect([...container.querySelectorAll('.diff-view')].map((v) => v.getAttribute('data-mode'))).toEqual([
      'unified',
      'unified',
    ]);
    unmount();
    const again = await diffs(data({}, { files: [file('docs/plan.md')] }));
    await vi.waitFor(() => expect(again.container.querySelector('.diff-view')).toHaveAttribute('data-mode', 'unified'));
    await fireEvent.click(screen.getByRole('button', { name: 'Rendered' }));
    expect(screen.getByRole('button', { name: 'Rendered' })).toHaveAttribute('aria-pressed', 'true');
    await vi.waitFor(() =>
      expect(again.container.querySelector('.diff-view')).toHaveAttribute('data-view', 'rendered'),
    );
  });

  it('the splitter moves with the arrow keys, kept between its least and half the page, and the width is kept', async () => {
    openFiles();
    const { unmount } = await diffs();
    const bar = screen.getByRole('separator', { name: 'Resize the files' });
    expect(bar).toHaveAttribute('aria-valuenow', '280');
    await fireEvent.keyDown(bar, { key: 'ArrowLeft' });
    expect(bar).toHaveAttribute('aria-valuenow', '264');
    for (let i = 0; i < 20; i++) await fireEvent.keyDown(bar, { key: 'ArrowLeft' });
    expect(bar).toHaveAttribute('aria-valuenow', '160');
    await fireEvent.keyDown(bar, { key: 'ArrowRight' });
    await fireEvent.keyDown(bar, { key: 'Enter' });
    expect(bar).toHaveAttribute('aria-valuenow', '176');
    unmount();
    await diffs();
    expect(screen.getByRole('separator', { name: 'Resize the files' })).toHaveAttribute('aria-valuenow', '176');
  });

  it('the threads’ splitter moves with the arrow keys, kept between its least and half the page, and kept', async () => {
    const { unmount } = await diffs();
    const bar = screen.getByRole('separator', { name: 'Resize the threads' });
    expect(bar).toHaveAttribute('aria-valuenow', '340');
    await fireEvent.keyDown(bar, { key: 'ArrowLeft' });
    expect(bar).toHaveAttribute('aria-valuenow', '356');
    for (let i = 0; i < 20; i++) await fireEvent.keyDown(bar, { key: 'ArrowRight' });
    expect(bar).toHaveAttribute('aria-valuenow', '260');
    await fireEvent.keyDown(bar, { key: 'ArrowLeft' });
    await fireEvent.keyDown(bar, { key: 'Enter' });
    expect(bar).toHaveAttribute('aria-valuenow', '276');
    unmount();
    await diffs();
    expect(screen.getByRole('separator', { name: 'Resize the threads' })).toHaveAttribute('aria-valuenow', '276');
  });
});

describe('ReviewPage: the threads’ comments', () => {
  const chains = [
    chain('t1', 'src/a.rs'),
    chain('t2', 'src/c.rs', {}, true),
    chain('t3', 'src/b.rs', { drifted: { round: 1, lines: [4, 5] }, placed: null }, false),
    chain('t4', null),
  ];
  const list = (container: HTMLElement) => container.querySelector('#review-comments') as HTMLElement;

  it('one filter by the Conversation heading, for the conversation and the files’ comments alike', async () => {
    const { container } = show(data({ chains }));
    const listed = () =>
      [...container.querySelectorAll('.review-comments .chain')].map((c) => c.getAttribute('data-chain'));
    const inConversation = () =>
      [...container.querySelectorAll('#review-conversation .chain')].map((c) => c.getAttribute('data-chain'));
    const filters = container.querySelectorAll('.review-filter');
    expect(filters).toHaveLength(1);
    expect(container.querySelector('.review-conversation-heading .review-filter')).toBe(filters[0]);
    expect([...filters[0].querySelectorAll('button')].map((b) => b.textContent?.replace(/\s+/g, ' ').trim())).toEqual([
      'All 4',
      'Open 3',
      'Resolved 1',
    ]);
    expect(listed()).toEqual(['t1', 't3', 't2']);
    expect(container.querySelectorAll('[data-chain="t4"]')).toHaveLength(1);
    expect(inConversation()).toEqual(['t4']);
    await fireEvent.click(screen.getByRole('button', { name: /^Open/ }));
    expect([listed(), inConversation()]).toEqual([['t1', 't3'], ['t4']]);
    await fireEvent.click(screen.getByRole('button', { name: /^Resolved/ }));
    expect([listed(), inConversation()]).toEqual([['t2'], []]);
    expect(screen.getByText('Nothing resolved on the review as a whole yet.')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: /^All/ }));
    expect(list(container).querySelector('[data-chain="t3"] .chain-where')?.textContent).toContain(
      'src/b.rs · Lines 4–5',
    );
  });

  it('nothing yet, nothing open, nothing resolved', async () => {
    const { unmount } = show(data({ chains: [] }));
    expect(screen.getByText('No comments on the files yet.')).toBeTruthy();
    unmount();
    show(data({ chains: [chain('t2', 'src/a.rs', {}, true)] }));
    await fireEvent.click(screen.getByRole('button', { name: /^Open/ }));
    expect(screen.getByText('Nothing open on the files.')).toBeTruthy();
  });

  it('the page made again, as on a tab switched back to, should have the threads’ filter and a file hidden as left (ATM-1491)', async () => {
    const first = show(data({ chains }));
    await fireEvent.click(screen.getByRole('button', { name: /^Open/ }));
    await fireEvent.click(screen.getByRole('button', { name: 'Hide src/a.rs' }));
    first.unmount();
    show(data({ chains }));
    expect(screen.getByRole('button', { name: /^Open/ }).getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByRole('button', { name: 'Show src/a.rs' }).getAttribute('aria-expanded')).toBe('false');
  });

  it('a link to a resolved comment on a page left with the Open filter should show it, all threads listed', async () => {
    const page = data({ review: { ...data().review, reference: 'CR-resolved-link' }, chains });
    const first = show(page);
    await fireEvent.click(screen.getByRole('button', { name: /^Open/ }));
    first.unmount();
    const { container } = show(page, { comment: 'c-t2' });
    await vi.waitFor(() =>
      expect(screen.getByRole('button', { name: /^All/ }).getAttribute('aria-pressed')).toBe('true'),
    );
    expect(list(container).querySelector('[data-chain="t2"]')).not.toBeNull();
  });

  it('a chain’s place goes to it: its file in the diffs', async () => {
    const { container, onfile } = show(data({ chains }));
    await fireEvent.click(within(list(container)).getByRole('button', { name: 'src/a.rs · Line 2' }));
    await vi.waitFor(() => expect(onfile).toHaveBeenCalledWith('src/a.rs', 'c-t1'));
  });

  it('each thread collapses by its header; Collapse all and Expand all fold every thread listed (ATM-1137)', async () => {
    const { container } = show(data({ review: { ...data().review, reference: 'CR-folding' }, chains }));
    const expanded = () =>
      [...container.querySelectorAll('#review-threads .chain')].map(
        (c) => `${c.getAttribute('data-chain')}:${c.querySelector('.chain-gist')?.getAttribute('aria-expanded')}`,
      );
    expect(expanded()).toEqual(['t4:true', 't1:true', 't3:true', 't2:false']);
    await fireEvent.click(screen.getByRole('button', { name: 'Collapse all threads' }));
    expect(expanded()).toEqual(['t4:false', 't1:false', 't3:false', 't2:false']);
    await fireEvent.click(screen.getByRole('button', { name: 'Expand all threads' }));
    expect(expanded()).toEqual(['t4:true', 't1:true', 't3:true', 't2:true']);
    await fireEvent.click(container.querySelector('#review-threads [data-chain="t1"] .chain-gist') as HTMLElement);
    expect(expanded()).toEqual(['t4:true', 't1:false', 't3:true', 't2:true']);
  });

  it('resolving, reopening and replying are the page’s', async () => {
    const { container, onresolve, onreply } = show(data({ chains }));
    const t1 = list(container).querySelector('[data-chain="t1"]') as HTMLElement;
    await fireEvent.click(within(t1).getByRole('button', { name: /Resolve/ }));
    expect(onresolve).toHaveBeenCalledWith('c-t1', true);
    const t2 = list(container).querySelector('[data-chain="t2"]') as HTMLElement;
    expect(t2.querySelector('.chain-gist')?.getAttribute('aria-expanded')).toBe('false');
    await fireEvent.click(within(t2).getByRole('button', { name: 'Reopen' }));
    expect(onresolve).toHaveBeenCalledWith('c-t2', false);
    await fireEvent.click(within(t1).getByRole('button', { name: 'Reply' }));
    await fireEvent.input(within(t1).getByRole('textbox'), { target: { value: 'Done.' } });
    await fireEvent.click(within(t1.querySelector('form') as HTMLElement).getByRole('button', { name: 'Reply' }));
    expect(onreply).toHaveBeenCalledWith('c-t1', 'Done.');
  });
});

describe('ReviewPage: the counts (ATM-614)', () => {
  it('the threads’ total, named with the open ones for screen readers, following the review', async () => {
    const { rerender } = show(
      data({ chains: [chain('t1', 'src/a.rs'), chain('t2', null), chain('t3', 'src/b.rs', {}, true)] }),
    );
    expect(screen.getByRole('button', { name: 'Threads: 3, 2 open' })).toHaveTextContent(/^\s*Threads\s*3$/);
    await rerender({ page: data({ chains: [chain('t3', 'src/b.rs', {}, true)] }) });
    expect(screen.getByRole('button', { name: 'Threads: 1, 0 open' })).toHaveTextContent(/^\s*Threads\s*1$/);
  });
});

describe('ReviewPage: drafts (ATM-612)', () => {
  const drafted = (id: string, path: string | null = 'src/a.rs'): ShownDraft => ({
    id,
    at: '2026-11-19T10:00:00Z',
    body: `Draft ${id}`,
    kind: 'comment',
    path,
    lines: path ? [2, 2] : null,
    side: 'new',
    quote: null,
    round: 3,
    placed: path ? [2, 2] : null,
    drifted: null,
  });
  const handlers = () => ({
    comment: vi.fn(async () => null),
    reply: vi.fn(async () => null),
    edit: vi.fn(async () => null),
    remove: vi.fn(async () => null),
  });

  it('the drafts show among the comments, marked, counted on Submit, and said in its box', async () => {
    const can = { ...REVIEWER, approve: no('CR-7 can’t be approved while comments are open: d1 (your draft)') };
    const { container } = show(data({ drafts: [drafted('d1'), drafted('d2', null)], can }), {
      ondrafts: handlers(),
    });
    expect(screen.getByRole('button', { name: /^Submit/ })).toHaveTextContent('2');
    expect(container.querySelector('#review-pending')).toHaveTextContent('2');
    expect(container.querySelector('.review-conversation [data-comment="d2"] .chain-draft')).toBeTruthy();
    expect(container.querySelector('#review-threads-toggle .review-count')).toHaveTextContent('2');
    await fireEvent.click(screen.getByRole('button', { name: /^Submit/ }));
    expect(document.querySelector('#review-pending-note')).toHaveTextContent('2 drafts will be sent with it');
  });

  it('with drafts, Comment needs no summary: it sends them; Approve is blocked by drafted comments, saying so', async () => {
    const why = 'CR-7 can’t be approved while comments are open: d1 (your draft)';
    const can = { ...REVIEWER, approve: no(why) };
    const { onsubmit } = show(data({ drafts: [drafted('d1')], can }), { ondrafts: handlers() });
    await fireEvent.click(screen.getByRole('button', { name: /^Submit/ }));
    const approve = screen.getByRole('button', { name: 'Approve' });
    expect(approve).toBeDisabled();
    expect(approve).toHaveAccessibleDescription(why);
    await fireEvent.click(screen.getByRole('button', { name: 'Comment' }));
    expect(onsubmit.mock.calls).toEqual([['comment', '']]);
  });

  it('sent back with drafts: the top button publishes them', () => {
    const page = data({ drafts: [drafted('d1')], can: { ...SENT_BACK, approve: no('CR-7 can’t be approved') } });
    show({ ...page, review: { ...page.review, status: 'changes_requested' } }, { ondrafts: handlers() });
    expect(screen.getByRole('button', { name: /Publish comments/ })).toHaveTextContent('1');
  });

  it('a comment on the review offers Add to my review, which drafts it with no file', async () => {
    const ondrafts = handlers();
    const { oncomment } = show(data(), { ondrafts });
    await fireEvent.click(screen.getByRole('button', { name: /Comment on the review/ }));
    await fireEvent.input(screen.getByLabelText('Comment'), { target: { value: ' Overall fine. ' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Add to my review' }));
    expect(ondrafts.comment).toHaveBeenCalledWith(null, null, 'Overall fine.');
    expect(oncomment).not.toHaveBeenCalled();
  });

  it('a page with drafts but no way to keep them (an older atm) shows none of the draft actions', async () => {
    show(data());
    await fireEvent.click(screen.getByRole('button', { name: /Comment on the review/ }));
    expect(screen.queryByRole('button', { name: 'Add to my review' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Comment' })).toBeTruthy();
  });
});

describe('ReviewPage: submit', () => {
  const open = (more: Partial<ReviewPageData> = {}) =>
    data({ chains: [chain('t1', 'src/a.rs')], can: { ...REVIEWER, approve: no(OPEN_WHY) }, ...more });
  const openAs = (status: 'changes_requested' | 'live') => {
    const page = open();
    return {
      ...page,
      review: { ...page.review, status },
      can: { ...(status === 'live' ? LIVE : SENT_BACK), approve: no(OPEN_WHY) },
    };
  };
  const form = () => within(document.querySelector('section.review-submit') as HTMLElement);
  const decisions = () =>
    [...document.querySelectorAll<HTMLButtonElement>('section.review-submit [data-decision]')].map(
      (button) => button.dataset.decision,
    );
  const decision = (which: string) =>
    document.querySelector(`section.review-submit [data-decision="${which}"]`) as HTMLButtonElement;
  const more = async (which: 'close' | 'skip') => {
    await fireEvent.click(screen.getByRole('button', { name: /^Actions/ }));
    await settled();
    await fireEvent.click(document.querySelector(`#review-more-menu [data-more="${which}"]`) as HTMLElement);
    await vi.waitFor(() => expect(document.querySelector('section.review-submit')).not.toBeNull());
  };

  it('Submit opens the decision: request changes, with or without a summary; comment only with one', async () => {
    const { onsubmit } = show(open());
    expect(screen.queryByRole('button', { name: 'Approve' })).toBeNull();
    const toggle = screen.getByRole('button', { name: 'Submit' });
    await fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
    expect(form().getByRole('button', { name: 'Comment' })).toBeDisabled();
    await fireEvent.click(form().getByRole('button', { name: 'Request changes' }));
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await vi.waitFor(() => expect(document.querySelector('section.review-submit')).toBeNull());
    await fireEvent.click(toggle);
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: ' Two things. ' } });
    await fireEvent.click(form().getByRole('button', { name: 'Request changes' }));
    await fireEvent.click(toggle);
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: ' Two things. ' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Comment' }));
    expect(onsubmit.mock.calls).toEqual([
      ['request_changes', ''],
      ['request_changes', 'Two things.'],
      ['comment', 'Two things.'],
    ]);
  });

  it('Request changes only in Submit’s form, never beside it; only where atm allows it (CR-656)', async () => {
    const { onsubmit, unmount } = show(open());
    expect(screen.queryByRole('button', { name: 'Request changes' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: ' Rename it. ' } });
    await fireEvent.click(form().getByRole('button', { name: 'Request changes' }));
    expect(onsubmit.mock.calls).toEqual([['request_changes', 'Rename it.']]);
    unmount();
    show(openAs('changes_requested'));
    await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
    expect(form().queryByRole('button', { name: 'Request changes' })).toBeNull();
  });

  it('the decision’s form is drawn out of the bar its button is in, and closes on Escape', async () => {
    const { container } = show(open());
    const toggle = screen.getByRole('button', { name: 'Submit' });
    await fireEvent.click(toggle);
    const form = screen.getByRole('region', { name: 'Submit' });
    expect(container.querySelector('.review-top')!.contains(form)).toBe(false);
    await fireEvent.keyDown(screen.getByLabelText('Summary'), { key: 'Escape' });
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
  });

  it.each([
    ['its comments are open', OPEN_WHY, OPEN_WHY],
    ['with no reason given', undefined, 'not allowed now'],
  ])('atm refusing Approve (%s), it is disabled and says why', async (_, given, why) => {
    const { onsubmit } = show(open({ can: { ...REVIEWER, approve: { ok: false, why: given } } }));
    await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
    const approve = screen.getByRole('button', { name: 'Approve' });
    expect(approve).toBeDisabled();
    expect(approve).toHaveAccessibleDescription(why);
    expect(approve.closest('[title]')).toHaveAttribute('title', why);
    expect(screen.getByText(why)).toBeTruthy();
    await fireEvent.click(approve);
    expect(onsubmit).not.toHaveBeenCalled();
  });

  it('only what atm allows is offered: a refused Request changes or Close is not there, nor Comment', async () => {
    const can = { ...REVIEWER, approve: no(OPEN_WHY), request_changes: no('not now'), close: no('not yours') };
    const live = { ...open({ can }), review: { ...open().review, status: 'live' as const } };
    const { unmount } = show(live, { onclose: vi.fn() });
    expect(screen.queryByRole('button', { name: /^Actions/ })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
    expect(screen.queryByRole('button', { name: /^(Request changes|Close review)$/ })).toBeNull();
    expect(form().getByRole('button', { name: 'Comment' })).toBeTruthy();
    unmount();
    show(open({ can: { ...can, comment: no('not yours'), request_changes: yes } }));
    await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
    expect(form().queryByRole('button', { name: 'Comment' })).toBeNull();
    expect(form().getByRole('button', { name: 'Request changes' })).toBeTruthy();
  });

  it('nothing allowed (an ended review, or not yours to decide): no decisions at all', () => {
    show(open({ can: ENDED }), { onpoke: vi.fn() });
    expect(screen.queryByRole('button', { name: /^Submit|Approve|Poke/ })).toBeNull();
  });

  it('nothing standing in the way, Approve in the panel is enabled, with no reason shown', async () => {
    show(data({ chains: [chain('t1', 'src/a.rs', {}, true)] }));
    await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
    const approve = screen.getByRole('button', { name: 'Approve' });
    expect(approve).toBeEnabled();
    expect(approve).not.toHaveAttribute('aria-describedby');
    expect(screen.queryByText(/still open|Sent back/)).toBeNull();
  });

  it('sent back, everything resolved: Approve in Submit’s form is enabled, and sends the approval', async () => {
    const { onsubmit } = show(
      data({
        chains: [chain('t1', 'src/a.rs', {}, true)],
        review: { ...open().review, status: 'changes_requested' },
        can: SENT_BACK,
      }),
    );
    await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
    const approve = screen.getByRole('button', { name: 'Approve' });
    expect(approve).toBeEnabled();
    expect(approve).not.toHaveAttribute('aria-describedby');
    await fireEvent.click(approve);
    expect(onsubmit.mock.calls).toEqual([['approve', '']]);
  });

  it('sent back with a comment open: Approve is disabled, saying so', async () => {
    show(openAs('changes_requested'));
    await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
    expect(screen.getByRole('button', { name: 'Approve' })).toHaveAccessibleDescription(OPEN_WHY);
  });

  it('Submit left open is there again on its tab, as it was; not on another, nor in the browser', async () => {
    const first = show(open(), { appTab: 't1' });
    await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: 'Half written' } });
    first.unmount();
    const other = show(open(), { appTab: 't2' });
    expect(screen.queryByLabelText('Summary')).toBeNull();
    other.unmount();
    show(open(), { appTab: 't1' });
    expect(screen.getByLabelText('Summary')).toHaveValue('Half written');
  });

  it('in the browser (no tab), a form left open isn’t kept', async () => {
    const first = show(open());
    await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: 'Gone' } });
    first.unmount();
    show(open());
    expect(screen.queryByLabelText('Summary')).toBeNull();
  });

  it('a refresh keeps the summary being written; a decision made (the review updated) empties it', async () => {
    const { rerender } = show(open());
    await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: 'Half written' } });
    await rerender({ page: open() });
    expect(screen.getByLabelText('Summary')).toHaveValue('Half written');
    const replied = open();
    replied.review = { ...replied.review, updated: '2026-11-17T10:30:00Z' };
    await rerender({ page: replied });
    expect(screen.getByLabelText('Summary')).toHaveValue('Half written');
    await fireEvent.click(screen.getByRole('button', { name: 'Comment' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
    const decided = open();
    decided.review = { ...decided.review, updated: '2026-11-17T11:00:00Z' };
    await rerender({ page: decided });
    expect(screen.getByLabelText('Summary')).toHaveValue('');
  });

  it('a review sent back still takes the reviewer’s words, as Publish comments; it isn’t sent back again (ATM-597, CR-2)', async () => {
    const { onsubmit } = show(openAs('changes_requested'));
    expect(screen.getByRole('button', { name: 'Comment on the review' })).toBeEnabled();
    await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
    expect(screen.queryByRole('button', { name: 'Request changes' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Comment' })).toBeNull();
    const publish = screen.getByRole('button', { name: 'Publish comments' });
    expect(publish).toBeDisabled();
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: 'Still the title.' } });
    await fireEvent.click(publish);
    expect(onsubmit.mock.calls).toEqual([['comment', 'Still the title.']]);
  });

  it('a live review (ATM-576): approved, commented on or closed with why, never sent back', async () => {
    const onclose = vi.fn();
    const { onsubmit } = show(openAs('live'), { onclose });
    expect(screen.queryByRole('button', { name: 'Request changes' })).toBeNull();
    await more('close');
    const close = decision('close');
    expect(close).toBeDisabled();
    await fireEvent.input(screen.getByLabelText('Why'), { target: { value: ' Wrong turn. ' } });
    await fireEvent.click(close);
    expect(screen.queryByLabelText(/also reject/)).toBeNull();
    expect(onclose).toHaveBeenCalledWith('Wrong turn.', false);
    expect(onsubmit).not.toHaveBeenCalled();
  });

  describe('Close on a waiting review, as atm allows it', () => {
    const AUTHOR: Permissions = {
      ...REVIEWER,
      approve: no('CR-7 is yours: a reviewer approves it'),
      request_changes: no('CR-7 is yours: a reviewer sends it back'),
      round: yes,
    };
    const SOMEONE_ELSE: Permissions = {
      ...REVIEWER,
      approve: no('not a reviewer of CR-7'),
      request_changes: no('not a reviewer of CR-7'),
      close: no('only its author or a reviewer closes CR-7'),
    };

    it.each([
      ['a reviewer', REVIEWER],
      ['its author', AUTHOR],
    ])('%s: Close under Actions, with why; and the option to reject its task too', async (_, can) => {
      const onclose = vi.fn();
      show(open({ can: { ...can, approve: no(OPEN_WHY) } }), { onclose });
      await more('close');
      expect(document.querySelector('section.review-submit')).toHaveAttribute('data-intent', 'close');
      expect(decisions()).toEqual(['close']);
      const close = decision('close');
      expect(close).toHaveTextContent('Close review');
      expect(close).toBeDisabled();
      await fireEvent.input(screen.getByLabelText('Why'), { target: { value: 'Not needed after all.' } });
      expect(close).toBeEnabled();
      const reject = screen.getByLabelText('Closing, also reject its task');
      expect(reject).not.toBeChecked();
      await fireEvent.click(reject);
      expect(close).toHaveAttribute('title', expect.stringContaining('reject its tasks in review'));
      await fireEvent.click(close);
      expect(onclose).toHaveBeenCalledWith('Not needed after all.', true);
    });

    it('closed without the option: its tasks left as they are', async () => {
      const onclose = vi.fn();
      show(open(), { onclose });
      await more('close');
      await fireEvent.input(screen.getByLabelText('Why'), { target: { value: 'Superseded by CR-9.' } });
      await fireEvent.click(decision('close'));
      expect(onclose).toHaveBeenCalledWith('Superseded by CR-9.', false);
    });

    it('several tasks: the option names them all', async () => {
      const page = open();
      show({ ...page, review: { ...page.review, tasks: ['ATM-1', 'ATM-2'] } }, { onclose: vi.fn() });
      await more('close');
      expect(screen.getByLabelText('Closing, also reject its tasks in review')).toBeTruthy();
    });

    it('someone else, or a decided review: no Close, and no option', async () => {
      const { unmount } = show(open({ can: { ...SOMEONE_ELSE, approve: no(OPEN_WHY) } }), { onclose: vi.fn() });
      expect(screen.queryByRole('button', { name: /^Actions/ })).toBeNull();
      await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
      expect(screen.queryByRole('button', { name: 'Close review' })).toBeNull();
      expect(screen.queryByLabelText(/also reject/)).toBeNull();
      unmount();
      const page = open({ can: ENDED });
      show({ ...page, review: { ...page.review, status: 'approved' } }, { onclose: vi.fn() });
      expect(screen.queryByRole('button', { name: /^Submit|Close review/ })).toBeNull();
    });

    it('a review of no task: Close without the option', async () => {
      const page = open();
      show({ ...page, review: { ...page.review, tasks: [] } }, { onclose: vi.fn() });
      await more('close');
      expect(decisions()).toEqual(['close']);
      expect(screen.queryByLabelText(/also reject/)).toBeNull();
    });
  });

  it('an ended review (atm allows nothing) takes no decision and no poke; a busy page none until it is done', async () => {
    for (const page of [open(), data()]) {
      for (const status of ['approved', 'closed'] as const) {
        const { unmount } = show({ ...page, review: { ...page.review, status }, can: ENDED }, { onpoke: vi.fn() });
        expect(screen.queryByRole('button', { name: /^Submit|Approve|Poke/ })).toBeNull();
        unmount();
      }
    }
    show(open(), { busy: true });
    await fireEvent.click(screen.getByRole('button', { name: 'Submit' }));
    expect(screen.getByRole('button', { name: 'Approve' })).toBeDisabled();
    for (const button of screen.getAllByRole('button', { name: 'Request changes' })) expect(button).toBeDisabled();
  });

  it('an ended review a person may reopen: Reopen asks why, then reopens; no poke, no decision', async () => {
    const onreopen = vi.fn().mockResolvedValueOnce('CR-7 is waiting: it can’t be reopened').mockResolvedValueOnce(null);
    show(
      { ...data(), review: { ...data().review, status: 'approved' }, can: REOPENABLE },
      { onreopen, onpoke: vi.fn() },
    );
    expect(screen.queryByRole('button', { name: /^Submit|Approve|Poke/ })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: /Reopen/ }));
    const form = screen.getByRole('form', { name: 'Reopen' });
    const send = within(form).getByRole('button', { name: 'Reopen' });
    expect(send).toBeDisabled();
    await fireEvent.input(screen.getByLabelText('Why reopen'), { target: { value: ' Missed a case. ' } });
    await fireEvent.click(send);
    expect(await screen.findByRole('alert')).toHaveTextContent('it can’t be reopened');
    expect(screen.getByLabelText('Why reopen')).toHaveValue(' Missed a case. ');
    await fireEvent.click(send);
    await vi.waitFor(() => expect(screen.queryByLabelText('Why reopen')).toBeNull());
    expect(onreopen.mock.calls).toEqual([['Missed a case.'], ['Missed a case.']]);
  });

  it('no Reopen where atm allows none (its agent, a review not ended) or the host offers none', () => {
    for (const [can, onreopen] of [
      [ENDED, vi.fn()],
      [REVIEWER, vi.fn()],
      [REOPENABLE, undefined],
    ] as const) {
      const { unmount } = show({ ...data(), can }, { onreopen });
      expect(screen.queryByRole('button', { name: /Reopen/ })).toBeNull();
      unmount();
    }
  });

  it('Skip task: offered where atm allows it, the summary its reason; it sends that and closes the form', async () => {
    const onskip = vi.fn();
    show({ ...data(), can: SKIPPABLE }, { onskip });
    await more('skip');
    expect(decisions()).toEqual(['skip']);
    const skip = decision('skip');
    expect(skip).toHaveTextContent('Skip task');
    expect(skip).toBeDisabled();
    await fireEvent.input(screen.getByLabelText('Why'), { target: { value: ' Not needed after all. ' } });
    await fireEvent.click(skip);
    expect(onskip.mock.calls).toEqual([['Not needed after all.']]);
    await vi.waitFor(() => expect(screen.queryByLabelText('Why')).toBeNull());
  });

  it('Skip tasks for a review of several; none where atm allows none or the host offers none', async () => {
    const several = { ...data(), review: { ...data().review, tasks: ['ATM-1', 'ATM-2'] }, can: SKIPPABLE };
    let shown = show(several, { onskip: vi.fn() });
    await fireEvent.click(screen.getByRole('button', { name: /^Actions/ }));
    await settled();
    expect(document.querySelector('#review-more-menu [data-more="skip"]')).toHaveTextContent(/^Skip tasks/);
    shown.unmount();
    for (const [can, onskip] of [
      [REVIEWER, vi.fn()],
      [SKIPPABLE, undefined],
    ] as const) {
      shown = show({ ...data(), can }, { onskip, onclose: vi.fn() });
      await fireEvent.click(screen.getByRole('button', { name: /^Actions/ }));
      await settled();
      expect(document.querySelector('#review-more-menu [data-more="skip"]')).toBeNull();
      shown.unmount();
    }
  });

  it('every comment resolved (or none made): still Submit, never a one-click Approve; its form approves (CR-656)', async () => {
    const { onsubmit, unmount } = show(data({ chains: [chain('t1', 'src/a.rs', {}, true)] }));
    expect(screen.queryByRole('button', { name: 'Approve' })).toBeNull();
    const toggle = screen.getByRole('button', { name: 'Submit' });
    await fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
    await fireEvent.click(form().getByRole('button', { name: 'Approve' }));
    expect(onsubmit).toHaveBeenCalledWith('approve', '');
    unmount();
    show(data({ chains: [] }), { busy: true });
    expect(screen.getByRole('button', { name: 'Submit' })).toBeDisabled();
  });

  it('a comment on the review the page couldn’t save stays, with why', async () => {
    const oncomment = vi.fn().mockResolvedValueOnce('the review is closed').mockResolvedValueOnce(null);
    show(data(), { oncomment });
    await fireEvent.click(screen.getByRole('button', { name: 'Comment on the review' }));
    await fireEvent.input(screen.getByLabelText('Comment'), { target: { value: 'Keep me.' } });
    const save = within(document.querySelector('.review-composer') as HTMLElement).getByRole('button', {
      name: 'Comment',
    });
    await fireEvent.click(save);
    expect(await screen.findByText('Not saved: the review is closed')).toBeTruthy();
    expect(screen.getByLabelText('Comment')).toHaveValue('Keep me.');
    await fireEvent.click(save);
    await vi.waitFor(() => expect(screen.queryByLabelText('Comment')).toBeNull());
  });
});
