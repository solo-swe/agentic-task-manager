import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { DocumentResult } from '../../src/lib/documents';
import type { DocumentSource } from '../../src/lib/documents/source';
import ReviewPage from '../../src/lib/reviews/ReviewPage.svelte';
import type { PlacedChain, PlacedDraft, ReviewPageData, ViewFile } from '../../src/lib/reviews/types';
import { forgetAllUnsent } from '../../src/lib/reviews/unsent';

// A review's page (lib/reviews/ReviewPage.svelte, ATM-574): its data and its sides are given, what the user does is
// reported through the handlers (stubs). CompMD doesn't load in these tests (its fallback text shows, 20 px a line);
// jsdom has no IntersectionObserver, so every file's diff is made at once.
const loadCompmd = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/compmd', async (actual) => ({ ...(await actual()), loadCompmd }));

const PATCH = '@@ -1,2 +1,2 @@\n one\n-two\n+TWO\n';

const file = (path: string, more: Partial<ViewFile> = {}): ViewFile => ({
  path,
  old_path: path,
  status: 'modified',
  binary: false,
  patch: PATCH,
  before: 'base1',
  after: 'head2',
  ...more,
});

const chain = (id: string, path: string | null, more: Partial<PlacedChain> = {}, resolved = false): PlacedChain => ({
  id,
  anchor: { round: 1, path, side: 'new', lines: path ? [2, 2] : null, quote: null },
  comments: [
    { id: `c-${id}`, author: 'Ana', at: '2026-11-17T10:00:00Z', body: `Comment ${id}`, resolved, replies: [] },
  ],
  placed: path ? [2, 2] : null,
  drifted: null,
  in_view: true,
  ...more,
});

type Permissions = ReviewPageData['can'];
const yes = { ok: true };
const no = (why: string) => ({ ok: false, why });
/** atm's answer (`can`) for a reviewer of a waiting review: every decision, and closing; rounds are its author's */
const REVIEWER: Permissions = {
  approve: yes,
  request_changes: yes,
  comment: yes,
  round: no('rounds are its author’s'),
  close: yes,
  reopen: no('CR-7 is waiting: it can’t be reopened (only an approved or closed review is)'),
  skip: no('CR-7 has no task in review to skip'),
};
/** The same, its task in review (ATM-1111): a person may skip it */
const SKIPPABLE: Permissions = { ...REVIEWER, skip: yes };
/** atm's answer for a reviewer of a review sent back, or a live one: never sent back (again) */
const SENT_BACK: Permissions = { ...REVIEWER, request_changes: no('CR-7 is changes requested: it can’t be sent back') };
const LIVE: Permissions = { ...REVIEWER, request_changes: no('CR-7 is live: it can’t be sent back') };
/** atm's answer while a comment is open */
const OPEN_WHY = 'CR-7 can’t be approved while comments are open: c-t1';
/** atm's answer on an ended review, to someone who can't reopen it (its agent): nothing */
const ENDED: Permissions = Object.fromEntries(
  ['approve', 'request_changes', 'comment', 'round', 'close', 'reopen', 'skip'].map((a) => [
    a,
    no('CR-7 is approved: it can’t be'),
  ]),
) as Permissions;
/** atm's answer on an ended review to a person (ATM-1111): no decision, but reopening */
const REOPENABLE: Permissions = { ...ENDED, reopen: yes };

function data(more: Partial<ReviewPageData> = {}, view: Partial<ReviewPageData['view']> = {}): ReviewPageData {
  return {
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
      // Round 2 of commits made in a submodule (ATM-583)
      submodule: number === 2 ? 'lib' : undefined,
      files: [{ path: 'src/a.rs', binary: false }],
      by: 'claude:a',
      at: `2026-11-1${number}`,
    })),
    chains: [],
    view: { round: 3, against: null, files: [file('src/b.rs'), file('README.md'), file('src/a.rs')], ...view },
    needs_you: true,
    you: 'Ana',
    can: REVIEWER,
    ...more,
  };
}

/** A side: every file it is asked for, as two lines */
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

const tab = (name: RegExp | string) => screen.getByRole('tab', { name });
const card = (container: HTMLElement, path: string) =>
  container.querySelector(`.review-file-card[data-file="${path}"]`) as HTMLElement;

beforeEach(() => {
  localStorage.clear();
  vi.spyOn(console, 'error').mockImplementation(() => {});
  loadCompmd.mockRejectedValue(new Error('no CompMD in these tests'));
  Element.prototype.scrollIntoView = vi.fn();
});
afterEach(() => vi.restoreAllMocks());

describe('ReviewPage: the top bar', () => {
  it('names its task, the reference and the title; the status, needs-you, and a link back to the reviews', async () => {
    const onback = vi.fn();
    const { container } = show(data(), { backHref: '/projects/p1/reviews', onback });
    const top = within(container.querySelector('.review-top') as HTMLElement);
    // The task's key names the project: the project's isn't said again
    expect(top.getByRole('heading').textContent?.replace(/\s+/g, ' ').trim()).toBe('[ATM-1] CR-7 Trim the names');
    expect(container.querySelector('.review-top .review-project')).toBeNull();
    expect(top.getByText('Waiting for review')).toBeTruthy();
    expect(top.getByText('Needs you')).toBeTruthy();
    const back = top.getByRole('link', { name: 'Code Reviews' });
    expect(back.getAttribute('title')).toBe('Back to Code Reviews');
    expect(back.querySelector('.icon-arrow-left')).not.toBeNull();
    expect(back.getAttribute('href')).toBe('/projects/p1/reviews');
    await fireEvent.click(back);
    expect(onback).toHaveBeenCalledOnce();
  });

  it('its task in the heading is a link: a click opens it as the facts’ link does, ⌘-click in a tab of its own', async () => {
    const open = vi.fn();
    const { container } = show(data(), { tasks: { known: () => true, open } });
    const link = within(container.querySelector('.review-title') as HTMLElement).getByRole('link', { name: 'ATM-1' });
    expect(link.getAttribute('href')).toBe('/projects/p1/list?task=ATM-1');
    await fireEvent.click(link);
    expect(open).toHaveBeenLastCalledWith('ATM-1', false);
    await fireEvent.click(link, { metaKey: true });
    expect(open).toHaveBeenLastCalledWith('ATM-1', true);
  });

  it('several tasks: one bracket, each a link; a review of no task names its project instead', () => {
    const page = data();
    page.review = { ...page.review, tasks: ['ATM-1', 'ATM-2'] };
    const { container, unmount } = show(page);
    const title = container.querySelector('.review-title') as HTMLElement;
    expect(title.textContent?.replace(/\s+/g, ' ').trim()).toBe('[ATM-1, ATM-2] CR-7 Trim the names');
    expect([...title.querySelectorAll('a')].map((a) => a.textContent)).toEqual(['ATM-1', 'ATM-2']);
    unmount();
    const none = data();
    none.review = { ...none.review, tasks: [] };
    show(none);
    expect(screen.getByRole('heading', { level: 1 }).textContent?.replace(/\s+/g, ' ').trim()).toBe(
      'ATM CR-7 Trim the names',
    );
  });

  it('without tasks, a project name, a needs-you mark or a way back: the reference and title alone', () => {
    const page = data({ needs_you: false });
    page.review = { ...page.review, tasks: [] };
    show(page, { project: null });
    expect(screen.getByRole('heading', { level: 1 }).textContent?.replace(/\s+/g, ' ').trim()).toBe(
      'CR-7 Trim the names',
    );
    expect(screen.queryByText('Needs you')).toBeNull();
    expect(screen.queryByRole('link', { name: 'Code Reviews' })).toBeNull();
  });

  it('shows a problem as an alert', () => {
    show(data(), { problem: "the review's author can't decide it" });
    expect(screen.getByRole('alert').textContent).toBe("the review's author can't decide it");
  });

  it('three tabs, with the files and the comments counted; Overview first, Diffs when the address names a file', async () => {
    const { container, unmount } = show(data({ chains: [chain('t1', 'src/a.rs'), chain('t2', null)] }));
    expect(
      screen
        .getAllByRole('tab')
        .map((t) => [t.querySelector('.review-tab-label')?.textContent, t.querySelector('.review-count')?.textContent]),
    ).toEqual([
      ['Overview', undefined],
      ['Diffs', '3'],
      ['Comments', '2'],
    ]);
    expect(tab('Overview')).toHaveAttribute('aria-selected', 'true');
    expect(container.querySelector('#review-page')).toHaveAttribute('data-tab', 'overview');
    await fireEvent.click(tab(/^Comments/));
    expect(container.querySelector('#review-page')).toHaveAttribute('data-tab', 'comments');
    unmount();
    show(data(), { file: 'src/a.rs' });
    await vi.waitFor(() => expect(tab(/^Diffs/)).toHaveAttribute('aria-selected', 'true'));
  });
});

describe('ReviewPage: Overview', () => {
  it('the facts across the top, the description and the rounds, the conversation beside them', async () => {
    const { container, onround } = show(data({ chains: [chain('t1', 'src/a.rs'), chain('t2', null, {}, true)] }));
    // CompMD's to draw; without it, the text as written
    await vi.waitFor(() => expect(container.querySelector('.review-summary')?.textContent).toContain('What changed'));
    const facts = [...container.querySelectorAll('.review-facts dt')].map((dt) => [
      dt.textContent?.trim(),
      dt.nextElementSibling?.textContent?.replace(/\s+/g, ' ').trim(),
    ]);
    expect(facts).toEqual([
      ['Author', 'claude:a'],
      ['Decided by', 'Ana'],
      ['Branch', 'dev/1'],
      ['Tasks', 'ATM-1'],
      ['Changes', '3 files +3 −3'],
      ['Comments', '1 open · 1 resolved'],
    ]);
    expect(
      within(container.querySelector('.review-facts') as HTMLElement)
        .getByRole('link', { name: 'ATM-1' })
        .getAttribute('href'),
    ).toBe('/projects/p1/list?task=ATM-1');
    // The facts first, then the description beside the conversation
    const overview = container.querySelector('.review-overview') as HTMLElement;
    expect(overview.firstElementChild).toHaveClass('review-facts');
    expect(overview.querySelector('.review-overview-body > .review-main .review-summary')).not.toBeNull();
    expect(overview.querySelector('.review-overview-body > .review-conversation [data-chain="t2"]')).not.toBeNull();
    // The rounds, the latest first
    expect(
      [...container.querySelectorAll('.review-round-list li')].map((li) => li.textContent?.replace(/\s+/g, ' ').trim()),
    ).toEqual([
      expect.stringMatching(/^Round 3 1 file · claude:a · .+ shown$/),
      expect.stringMatching(/^Round 2 1 file in the submodule lib · claude:a · /),
      expect.stringMatching(/^Round 1 1 file · claude:a · /),
    ]);
    // A round opens its whole change on the Diffs tab
    await fireEvent.click(screen.getByRole('button', { name: 'Round 2' }));
    expect(onround).toHaveBeenCalledWith(2, null);
    expect(tab(/^Diffs/)).toHaveAttribute('aria-selected', 'true');
  });

  it('says when nobody is named, and that there is no description; no branch, tasks as text without links', () => {
    const page = data({ summary: '  ', branch: null });
    page.review = { ...page.review, author: null, reviewers: [] };
    const { container } = show(page, { taskHref: undefined });
    expect(screen.getByText('No description.')).toBeTruthy();
    expect(screen.getByText('nobody yet')).toBeTruthy();
    expect(screen.getByText('anyone but its author')).toBeTruthy();
    expect([...container.querySelectorAll('.review-facts dt')].map((dt) => dt.textContent)).not.toContain('Branch');
    expect(screen.queryByRole('link', { name: 'ATM-1' })).toBeNull();
    expect(screen.getByText('ATM-1')).toBeTruthy();
  });

  it('the review’s own chains, and a comment of one’s own on it; an empty one isn’t sent, Cancel sends nothing', async () => {
    const { oncomment, container } = show(data({ chains: [chain('t3', null), chain('t4', 'src/a.rs')] }));
    expect(container.querySelector('.review-conversation [data-comment="c-t3"]')).not.toBeNull();
    // A file's chain is the Diffs tab's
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
  const diffs = async (page = data(), more: Record<string, unknown> = {}) => {
    const shown = show(page, more);
    await fireEvent.click(tab(/^Diffs/));
    return shown;
  };

  it('picks a round (its whole change), and a round to compare it against: only earlier ones', async () => {
    const { onround } = await diffs();
    const round = screen.getByLabelText('Round') as HTMLSelectElement;
    const against = screen.getByLabelText('Showing') as HTMLSelectElement;
    expect([...round.options].map((o) => o.textContent)).toEqual(['1 of 3', '2 of 3', '3 of 3']);
    expect(round.value).toBe('3');
    expect([...against.options].map((o) => o.value)).toEqual(['', '1', '2']);
    await fireEvent.change(round, { target: { value: '2' } });
    await fireEvent.change(against, { target: { value: '1' } });
    await fireEvent.change(against, { target: { value: '' } });
    expect(onround.mock.calls).toEqual([
      [2, null],
      [3, 1],
      [3, null],
    ]);
  });

  // ATM-1115: the round shown's own note under the bar, folded; none for a round without one, nor on the Overview
  it('the round shown’s note under the bar, folded to its first line; a round without one: none', async () => {
    const page = data();
    page.rounds = page.rounds.map((r) => ({ ...r, note: r.number === 3 ? 'Fixed c1.\n\nAnd the lexer.' : null }));
    const first = await diffs(page);
    const note = document.getElementById('review-round-note') as HTMLDetailsElement;
    expect(note.open).toBe(false);
    expect(note.querySelector('summary')?.textContent?.replace(/\s+/g, ' ').trim()).toBe("Round 3's note Fixed c1.");
    await fireEvent.click(tab(/^Overview/));
    expect(document.getElementById('review-round-note')).toBeNull();
    first.unmount();
    await diffs(data({}, { round: 2 }));
    expect(document.getElementById('review-round-note')).toBeNull();
  });

  it('a live review (ATM-576): Now, its working copy, is picked first and says so; a round picked is that round', async () => {
    const live = data({}, { round: 4, now: true });
    live.review = { ...live.review, status: 'live' };
    const { onround, unmount } = await diffs(live);
    const round = screen.getByLabelText('Round') as HTMLSelectElement;
    expect([...round.options].map((o) => o.textContent)).toEqual([
      'Now, as it is being made',
      '1 of 3',
      '2 of 3',
      '3 of 3',
    ]);
    expect(round.value).toBe('now');
    expect(screen.getByText('Following the working copy')).toBeTruthy();
    await fireEvent.change(round, { target: { value: '2' } });
    await fireEvent.change(round, { target: { value: 'now' } });
    expect(onround.mock.calls).toEqual([
      [2, null],
      [null, null],
    ]);
    unmount();
    // A round named: not following
    const named = data({}, { round: 2, now: false });
    named.review = { ...named.review, status: 'live' };
    await diffs(named);
    expect((screen.getByLabelText('Round') as HTMLSelectElement).value).toBe('2');
    expect(screen.queryByText('Following the working copy')).toBeNull();
  });

  it('round 1 has nothing to compare against', async () => {
    await diffs(data({}, { round: 1 }));
    expect([...(screen.getByLabelText('Showing') as HTMLSelectElement).options].map((o) => o.value)).toEqual(['']);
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
    // The view lists src/b.rs, README.md, src/a.rs; the cards follow the tree (ATM-596): the folder first, by name
    expect([...container.querySelectorAll('.review-file-card')].map((c) => (c as HTMLElement).dataset.file)).toEqual([
      'src/a.rs',
      'src/b.rs',
      'README.md',
    ]);
    await vi.waitFor(() => expect(container.querySelectorAll('.diff-view')).toHaveLength(2));
    expect(card(container, 'README.md')).toHaveClass('folded');
    expect(card(container, 'README.md').querySelector('.diff-view')).toBeNull();
    // Each side read at its revision, once per card made
    expect(sides.mock.calls.map(([r]) => r).sort()).toEqual(['base1', 'base1', 'head2', 'head2']);
  });

  it('the fold opens a file viewed, and folds one not; ticking a file viewed folds it again', async () => {
    const { container, onviewed } = await diffs();
    await fireEvent.click(screen.getByRole('button', { name: 'Show README.md' }));
    expect(card(container, 'README.md')).not.toHaveClass('folded');
    await fireEvent.click(screen.getByRole('button', { name: 'Hide src/b.rs' }));
    expect(card(container, 'src/b.rs')).toHaveClass('folded');
    // The card's Viewed: the page is told, and the file follows its tick again
    await fireEvent.click(within(card(container, 'README.md')).getByLabelText('Viewed README.md'));
    expect(onviewed).toHaveBeenCalledWith(expect.objectContaining({ path: 'README.md' }));
    expect(card(container, 'README.md')).toHaveClass('folded');
  });

  /** A layout for the list, which jsdom has none of: each card 1,000 px below the one before (plus `grown`, as if the
   * cards above it grew), the list at the window's top; what `scrollTop` the page sets moves them all (ATM-656: the
   * list is scrolled by the card's distance from its top, not `scrollIntoView`) */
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
    /** The card's top, against the list's */
    const topOf = (path: string) => card(container, path).getBoundingClientRect().top;
    return { list, grown, topOf };
  }

  it('a click in the tree goes to the file’s card and puts it in the address; a tick there marks it viewed', async () => {
    const { container, onfile, onviewed } = await diffs();
    const { topOf } = laidOut(container);
    await fireEvent.click(within(container.querySelector('.review-files') as HTMLElement).getByText('a.rs'));
    // The address follows once the page is idle
    expect(onfile).not.toHaveBeenCalled();
    await vi.waitFor(() => expect(onfile).toHaveBeenCalledWith('src/a.rs'));
    expect(topOf('src/a.rs')).toBe(0);
    expect(container.querySelector('.review-file.current [data-file]')?.getAttribute('data-file')).toBe('src/a.rs');
    await fireEvent.click(
      within(container.querySelector('.review-files') as HTMLElement).getByLabelText('Viewed src/b.rs'),
    );
    expect(onviewed).toHaveBeenCalledWith(expect.objectContaining({ path: 'src/b.rs' }));
  });

  it('the file gone to stays at the top while the cards around it grow, until the user scrolls', async () => {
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
      /** The cards above grow by `by`, and the list's observers hear of it */
      const grow = (by: number) => {
        grown.by += by;
        resized.forEach((callback) => callback([], {} as ResizeObserver));
      };
      expect(topOf('src/a.rs')).toBe(0);
      grow(300);
      expect(topOf('src/a.rs')).toBe(0);
      // The user scrolls the list: it stays where they put it
      await fireEvent.wheel(list);
      grow(300);
      expect(topOf('src/a.rs')).toBe(300);
      // Another file gone to is pinned in its turn; Next unpins it
      await fireEvent.keyDown(window, { key: ']' });
      grow(300);
      expect(topOf('src/b.rs')).toBe(0);
      await fireEvent.click(screen.getByRole('button', { name: 'Next change' }));
      const at = list.scrollTop;
      grow(300);
      expect(list.scrollTop).toBe(at);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('the address’s file is gone to when the page opens, without writing the address again', async () => {
    // A layout from the start (the page goes to the file as it opens): each card 1,000 px below the one before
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

  // ATM-595: the tree's folders fold, by click and keys, all at once, kept for the session; a jump opens them
  describe('the tree’s folders fold', () => {
    const treeRows = (container: HTMLElement) =>
      [...container.querySelectorAll('.review-files li')].map((li) => li.textContent?.replace(/\s+/g, ' ').trim());
    beforeEach(() => sessionStorage.clear());

    it('a folder collapses and expands by a click, or ← and →; folded, it sums its files', async () => {
      const { container } = await diffs(data({ chains: [chain('k1', 'src/a.rs')] }));
      const folder = () => container.querySelector('.review-folder[data-folder="src"]') as HTMLElement;
      expect(container.querySelector('[role="tree"]')).not.toBeNull();
      expect(folder()).toHaveAttribute('aria-expanded', 'true');
      await fireEvent.click(screen.getByRole('button', { name: 'Collapse src' }));
      expect(folder()).toHaveAttribute('aria-expanded', 'false');
      // Its two files hidden; the sum says how many, how many have comments, and that none of them is viewed yet
      expect(treeRows(container)).toEqual(['src 2 files · 1 with comments · none viewed', 'M README.md +1 −1']);
      await fireEvent.keyDown(screen.getByRole('button', { name: 'Expand src' }), { key: 'ArrowRight' });
      expect(folder()).toHaveAttribute('aria-expanded', 'true');
      expect(treeRows(container)).toHaveLength(4);
      await fireEvent.keyDown(screen.getByRole('button', { name: 'Collapse src' }), { key: 'ArrowLeft' });
      expect(folder()).toHaveAttribute('aria-expanded', 'false');
      // Other keys are left alone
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
      // Opened again: still folded
      const again = await diffs();
      expect(screen.getByRole('button', { name: 'Expand src' })).toBeTruthy();
      again.unmount();
      // Another review: nothing folded
      const other = data();
      other.review = { ...other.review, id: 'another' };
      const elsewhere = await diffs(other);
      expect(screen.getByRole('button', { name: 'Collapse src' })).toBeTruthy();
      elsewhere.unmount();
      // The address names a file in the folded folder: the folder opens, the file marked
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

  it('a comment written on a file’s lines goes to the page with the file', async () => {
    const { container, oncomment } = await diffs();
    await vi.waitFor(() => expect(card(container, 'src/a.rs').querySelector('[aria-label="Line 2"]')).not.toBeNull());
    const two = [...card(container, 'src/a.rs').querySelectorAll('.diff-new [aria-label="Line 2"]')][0];
    await fireEvent.mouseDown(two, { button: 0 });
    await fireEvent.mouseUp(window);
    await fireEvent.input(screen.getByRole('textbox', { name: 'Comment on line 2' }), { target: { value: 'Why?' } });
    await fireEvent.click(within(card(container, 'src/a.rs')).getByRole('button', { name: 'Comment' }));
    expect(oncomment).toHaveBeenCalledWith({
      path: 'src/a.rs',
      picked: { side: 'new', lines: [2, 2], quote: 'TWO' },
      body: 'Why?',
    });
  });

  it('keys: ] and [ go to the next and previous file, none past either end; v marks the file at the top viewed', async () => {
    const { onfile, onviewed, container } = await diffs();
    const current = () => container.querySelector('.review-file.current [data-file]')?.getAttribute('data-file');
    await fireEvent.keyDown(window, { key: '[' });
    expect(current()).toBeUndefined();
    // In the tree's order (ATM-596): src/a.rs, src/b.rs, README.md
    await fireEvent.keyDown(window, { key: ']' });
    expect(current()).toBe('src/b.rs');
    await fireEvent.keyDown(window, { key: ']' });
    await fireEvent.keyDown(window, { key: ']' });
    expect(current()).toBe('README.md');
    // Two jumps before the page is idle: the address is written once, with the last
    await vi.waitFor(() => expect(onfile).toHaveBeenCalled());
    expect(onfile.mock.calls).toEqual([['README.md']]);
    await fireEvent.keyDown(window, { key: 'v' });
    expect(onviewed).toHaveBeenCalledWith(expect.objectContaining({ path: 'README.md' }));
    await fireEvent.keyDown(window, { key: '[' });
    expect(current()).toBe('src/b.rs');
    await vi.waitFor(() => expect(onfile.mock.calls.at(-1)).toEqual(['src/b.rs']));
  });

  it('keys are the Diffs tab’s: not on another tab, not while typing', async () => {
    const { onfile } = show();
    await fireEvent.keyDown(window, { key: ']' });
    expect(onfile).not.toHaveBeenCalled();
    await fireEvent.click(tab(/^Diffs/));
    await fireEvent.keyDown(screen.getByLabelText('Round'), { key: ']' });
    expect(onfile).not.toHaveBeenCalled();
  });

  // ATM-588: Wrap, in Unified; ATM-616: in Split too, its two sides kept level (the measuring: e2e)
  it('Wrap: in Unified and in Split it wraps every file’s lines, kept for the next page', async () => {
    localStorage.removeItem('atm-review-layout');
    const { container, unmount } = await diffs(data({}, { files: [file('src/a.rs')] }));
    await vi.waitFor(() => expect(container.querySelector('.diff-view')).not.toBeNull());
    const wrap = () => screen.getByRole('button', { name: 'Wrap' });
    await fireEvent.click(screen.getByRole('button', { name: 'Unified' }));
    expect(wrap()).toBeEnabled();
    expect(wrap()).toHaveAttribute('aria-pressed', 'false');
    await fireEvent.click(wrap());
    expect(wrap()).toHaveAttribute('aria-pressed', 'true');
    await vi.waitFor(() => expect(container.querySelector('.diff-code.wrap')).not.toBeNull());
    // Split: still wrapped, both sides
    await fireEvent.click(screen.getByRole('button', { name: 'Split' }));
    expect(wrap()).toBeEnabled();
    expect(wrap()).toHaveAttribute('aria-pressed', 'true');
    await vi.waitFor(() => expect(container.querySelectorAll('.diff-old .diff-code.wrap').length).toBeGreaterThan(0));
    expect(container.querySelectorAll('.diff-new .diff-code.wrap').length).toBeGreaterThan(0);
    await fireEvent.click(screen.getByRole('button', { name: 'Unified' }));
    unmount();
    await diffs(data({}, { files: [file('src/a.rs')] }));
    expect(screen.getByRole('button', { name: 'Wrap' })).toHaveAttribute('aria-pressed', 'true');
  });

  it('Split or Unified for every file, kept for the next review page; Source or Rendered only with a Markdown file', async () => {
    const { container, unmount } = await diffs(data({}, { files: [file('src/b.rs'), file('src/a.rs')] }));
    await vi.waitFor(() => expect(container.querySelectorAll('.diff-view')).toHaveLength(2));
    expect(screen.queryByRole('button', { name: 'Rendered' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Unified' }));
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
    expect(screen.getByRole('separator')).toHaveAttribute('aria-valuenow', '176');
  });
});

describe('ReviewPage: Comments', () => {
  const chains = [
    chain('t1', 'src/a.rs'),
    chain('t2', null, {}, true),
    chain('t3', 'src/b.rs', { drifted: { round: 1, lines: [4, 5] }, placed: null }, false),
  ];

  it('every chain, open or resolved, each counted; an empty filter says so', async () => {
    const { container } = show(data({ chains }));
    await fireEvent.click(tab(/^Comments/));
    const listed = () =>
      [...container.querySelectorAll('.review-comments .chain')].map((c) => c.getAttribute('data-chain'));
    expect(
      [...container.querySelectorAll('.review-filter button')].map((b) => b.textContent?.replace(/\s+/g, ' ').trim()),
    ).toEqual(['All 3', 'Open 2', 'Resolved 1']);
    expect(listed()).toEqual(['t1', 't2', 't3']);
    await fireEvent.click(screen.getByRole('button', { name: /^Open/ }));
    expect(listed()).toEqual(['t1', 't3']);
    await fireEvent.click(screen.getByRole('button', { name: /^Resolved/ }));
    expect(listed()).toEqual(['t2']);
    // A drifted chain shows where it was made
    await fireEvent.click(screen.getByRole('button', { name: /^All/ }));
    expect(container.querySelector('[data-chain="t3"] .chain-where')?.textContent).toContain('src/b.rs · Lines 4–5');
  });

  it('nothing yet, nothing open, nothing resolved', async () => {
    show(data({ chains: [] }));
    await fireEvent.click(tab(/^Comments/));
    expect(screen.getByText('No comments yet.')).toBeTruthy();
    show(data({ chains: [chain('t2', null, {}, true)] }));
    await fireEvent.click(screen.getAllByRole('tab', { name: /^Comments/ })[1]);
    await fireEvent.click(screen.getAllByRole('button', { name: /^Open/ })[0]);
    expect(screen.getByText('Nothing open.')).toBeTruthy();
  });

  it('a chain’s place goes to it: its file on the Diffs tab, the review’s to the Overview', async () => {
    const { onfile } = show(data({ chains }));
    await fireEvent.click(tab(/^Comments/));
    await fireEvent.click(screen.getByRole('button', { name: 'src/a.rs · Line 2' }));
    expect(tab(/^Diffs/)).toHaveAttribute('aria-selected', 'true');
    // The file and the chain's first comment, for the address (ATM-697: the comment in view)
    await vi.waitFor(() => expect(onfile).toHaveBeenCalledWith('src/a.rs', 'c-t1'));
    await fireEvent.click(tab(/^Comments/));
    await fireEvent.click(screen.getByRole('button', { name: 'The review' }));
    expect(tab('Overview')).toHaveAttribute('aria-selected', 'true');
  });

  it('resolving, reopening and replying are the page’s', async () => {
    const { container, onresolve, onreply } = show(data({ chains }));
    await fireEvent.click(tab(/^Comments/));
    const t1 = container.querySelector('[data-chain="t1"]') as HTMLElement;
    await fireEvent.click(within(t1).getByRole('button', { name: /Resolve/ }));
    expect(onresolve).toHaveBeenCalledWith('c-t1', true);
    const t2 = container.querySelector('[data-chain="t2"]') as HTMLElement;
    await fireEvent.click(within(t2).getByRole('button', { name: 'Show' }));
    await fireEvent.click(within(t2).getByRole('button', { name: 'Reopen' }));
    expect(onresolve).toHaveBeenCalledWith('c-t2', false);
    await fireEvent.click(within(t1).getByRole('button', { name: 'Reply' }));
    await fireEvent.input(within(t1).getByRole('textbox'), { target: { value: 'Done.' } });
    await fireEvent.click(within(t1.querySelector('form') as HTMLElement).getByRole('button', { name: 'Reply' }));
    expect(onreply).toHaveBeenCalledWith('c-t1', 'Done.');
  });
});

describe('ReviewPage: the Comments tab’s counts (ATM-614)', () => {
  it('the total, and the open ones beside it, named for screen readers; none open, the total alone', async () => {
    const { rerender } = show(
      data({ chains: [chain('t1', 'src/a.rs'), chain('t2', null), chain('t3', 'src/b.rs', {}, true)] }),
    );
    expect(tab('Comments: 3, 2 open')).toHaveTextContent(/Comments\s*3\s*\(2 open\)/);
    await rerender({ page: data({ chains: [chain('t3', 'src/b.rs', {}, true)] }) });
    const comments = tab(/Comments/);
    expect(comments).not.toHaveAttribute('aria-label');
    expect(comments).toHaveTextContent(/^Comments\s*1$/);
  });
});

describe('ReviewPage: drafts (ATM-612)', () => {
  const drafted = (id: string, path: string | null = 'src/a.rs'): PlacedDraft => ({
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

  it('the drafts show among the comments, marked, counted on Submit review, and said in its box', async () => {
    const can = { ...REVIEWER, approve: no('CR-7 can’t be approved while comments are open: d1 (your draft)') };
    const { container } = show(data({ drafts: [drafted('d1'), drafted('d2', null)], can }), {
      ondrafts: handlers(),
    });
    expect(screen.getByRole('button', { name: /Submit review/ })).toHaveTextContent('2');
    expect(container.querySelector('#review-pending')).toHaveTextContent('2');
    // On the review, in the conversation; the other on its file's lines
    expect(container.querySelector('.review-conversation [data-comment="d2"] .chain-draft')).toBeTruthy();
    await fireEvent.click(tab(/Comments/));
    expect(tab(/Comments/)).toHaveTextContent('2');
    await fireEvent.click(screen.getByRole('button', { name: /Submit review/ }));
    // The form is drawn at the page's top level, under its button (ATM-863)
    expect(document.querySelector('#review-pending-note')).toHaveTextContent('2 drafts will be sent with it');
  });

  it('with drafts, Comment needs no summary: it sends them; Approve is blocked by drafted comments, saying so', async () => {
    const why = 'CR-7 can’t be approved while comments are open: d1 (your draft)';
    const can = { ...REVIEWER, approve: no(why) };
    const { onsubmit } = show(data({ drafts: [drafted('d1')], can }), { ondrafts: handlers() });
    await fireEvent.click(screen.getByRole('button', { name: /Submit review/ }));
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

  // ATM-883: what a box held as it was typed, kept as an unfinished draft
  describe('unfinished drafts', () => {
    beforeEach(() => vi.useFakeTimers());
    afterEach(() => {
      vi.useRealTimers();
      forgetAllUnsent();
    });
    const store = () => ({
      add: vi.fn(async () => 'd9'),
      update: vi.fn(async () => true),
      remove: vi.fn(async () => {}),
    });

    it('not counted nor shown as drafts; the comment on the review opens again with its text, and goes on being kept', async () => {
      const onautosave = store();
      const unfinished = { ...drafted('d3', null), body: 'Half a thought', unfinished: true };
      const can = { ...REVIEWER, approve: no('CR-7 can’t be approved while comments are open: d1 (your draft)') };
      const { container } = show(data({ drafts: [unfinished, drafted('d1')], can }), {
        ondrafts: handlers(),
        onautosave,
      });
      expect(container.querySelector('#review-pending')).toHaveTextContent('1');
      expect(container.querySelector('[data-comment="d3"]')).toBeNull();
      const box = screen.getByLabelText('Comment');
      expect(box).toHaveValue('Half a thought');
      await fireEvent.input(box, { target: { value: 'Half a thought, done' } });
      await vi.advanceTimersByTimeAsync(1000);
      expect(onautosave.update).toHaveBeenCalledWith('d3', 'Half a thought, done');
      // Canceled: its draft goes
      await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
      await vi.advanceTimersByTimeAsync(0);
      expect(onautosave.remove).toHaveBeenCalledWith('d3');
    });

    it('a comment typed on the review is kept after a pause, on the review; sent, its draft goes; two for one box, the older removed', async () => {
      const onautosave = store();
      const older = { ...drafted('d4', null), at: '2026-11-19T09:00:00Z', unfinished: true };
      const newer = { ...drafted('d5', null), at: '2026-11-19T11:00:00Z', unfinished: true };
      show(data({ drafts: [older, newer] }), { ondrafts: handlers(), onautosave });
      await vi.advanceTimersByTimeAsync(0);
      expect(onautosave.remove).toHaveBeenCalledWith('d4');
      expect(screen.getByLabelText('Comment')).toHaveValue('Draft d5');
      onautosave.remove.mockClear();
      await fireEvent.input(screen.getByLabelText('Comment'), { target: { value: '' } });
      await vi.advanceTimersByTimeAsync(0);
      expect(onautosave.remove).toHaveBeenCalledWith('d5');
      await fireEvent.input(screen.getByLabelText('Comment'), { target: { value: 'Fresh' } });
      await vi.advanceTimersByTimeAsync(1000);
      expect(onautosave.add).toHaveBeenCalledWith({ kind: 'comment', path: null, picked: null }, 'Fresh');
      await fireEvent.click(screen.getByRole('button', { name: 'Comment now' }));
      await vi.advanceTimersByTimeAsync(0);
      expect(onautosave.remove).toHaveBeenCalledWith('d9');
    });
  });

  it('a page with drafts but no way to keep them (an older atm) shows none of the draft actions', async () => {
    show(data());
    await fireEvent.click(screen.getByRole('button', { name: /Comment on the review/ }));
    expect(screen.queryByRole('button', { name: 'Add to my review' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Comment' })).toBeTruthy();
  });
});

describe('ReviewPage: submit', () => {
  /** A review with a comment still open, atm refusing Approve: the decision is Submit review's */
  const open = (more: Partial<ReviewPageData> = {}) =>
    data({ chains: [chain('t1', 'src/a.rs')], can: { ...REVIEWER, approve: no(OPEN_WHY) }, ...more });
  /** The same, sent back, or live: atm's answer for each */
  const openAs = (status: 'changes_requested' | 'live') => {
    const page = open();
    return {
      ...page,
      review: { ...page.review, status },
      can: { ...(status === 'live' ? LIVE : SENT_BACK), approve: no(OPEN_WHY) },
    };
  };

  it('Submit review opens the decision: request changes, with or without a summary; comment only with one', async () => {
    const { onsubmit } = show(open());
    expect(screen.queryByRole('button', { name: 'Approve' })).toBeNull();
    const toggle = screen.getByRole('button', { name: 'Submit review' });
    await fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
    expect(screen.getByRole('button', { name: 'Comment' })).toBeDisabled();
    await fireEvent.click(screen.getByRole('button', { name: 'Request changes' }));
    // A decision made closes it
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await vi.waitFor(() => expect(screen.queryByRole('button', { name: 'Request changes' })).toBeNull());
    await fireEvent.click(toggle);
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: ' Two things. ' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Request changes' }));
    await fireEvent.click(toggle);
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: ' Two things. ' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Comment' }));
    expect(onsubmit.mock.calls).toEqual([
      ['request_changes', ''],
      ['request_changes', 'Two things.'],
      ['comment', 'Two things.'],
    ]);
  });

  // ATM-863: tab-focused, the bar holding the button is the app's title bar, where the app drew none of a form inside
  // it. The form is drawn at the page's top level, out of the bar; Escape closes it (a click outside: the e2e spec's)
  it('the decision’s form is drawn out of the bar its button is in, and closes on Escape', async () => {
    const { container } = show(open());
    const toggle = screen.getByRole('button', { name: 'Submit review' });
    await fireEvent.click(toggle);
    const form = screen.getByRole('region', { name: 'Submit' });
    expect(container.querySelector('.review-top')!.contains(form)).toBe(false);
    await fireEvent.keyDown(screen.getByLabelText('Summary'), { key: 'Escape' });
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
  });

  // ATM-601, ATM-723: atm refusing it, Approve is disabled with atm's words (a refusal without words still says so)
  it.each([
    ['its comments are open', OPEN_WHY, OPEN_WHY],
    ['with no reason given', undefined, 'not allowed now'],
  ])('atm refusing Approve (%s), it is disabled and says why', async (_, given, why) => {
    const { onsubmit } = show(open({ can: { ...REVIEWER, approve: { ok: false, why: given } } }));
    // No one-click Approve either
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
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
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    expect(screen.queryByRole('button', { name: /^(Request changes|Close review)$/ })).toBeNull();
    expect(screen.getByRole('button', { name: 'Comment' })).toBeTruthy();
    unmount();
    show(open({ can: { ...can, comment: no('not yours'), request_changes: yes } }));
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    expect(screen.queryByRole('button', { name: 'Comment' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Request changes' })).toBeTruthy();
  });

  it('nothing allowed (an ended review, or not yours to decide): no decisions at all', () => {
    show(open({ can: ENDED }), { onpoke: vi.fn() });
    expect(screen.queryByRole('button', { name: /Submit review|Approve|Poke/ })).toBeNull();
  });

  it('nothing standing in the way, Approve in the panel is enabled, with no reason shown', async () => {
    show(data({ chains: [chain('t1', 'src/a.rs', {}, true)] }));
    await fireEvent.click(screen.getByRole('button', { name: 'Other decisions' }));
    const approve = screen.getAllByRole('button', { name: 'Approve' }).at(-1)!;
    expect(approve).toBeEnabled();
    expect(approve).not.toHaveAttribute('aria-describedby');
    expect(screen.queryByText(/still open|Sent back/)).toBeNull();
  });

  // ATM-609: a reviewer may approve a review they sent back, its comments resolved; with one open, still not
  it('sent back, everything resolved: Approve is one click, and sends the approval', async () => {
    const { onsubmit } = show(
      data({
        chains: [chain('t1', 'src/a.rs', {}, true)],
        review: { ...open().review, status: 'changes_requested' },
        can: SENT_BACK,
      }),
    );
    const approve = screen.getByRole('button', { name: 'Approve' });
    expect(approve).toBeEnabled();
    expect(approve).not.toHaveAttribute('aria-describedby');
    await fireEvent.click(approve);
    expect(onsubmit.mock.calls).toEqual([['approve', '']]);
  });

  it('sent back with a comment open: Approve is disabled, saying so', async () => {
    show(openAs('changes_requested'));
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    expect(screen.getByRole('button', { name: 'Approve' })).toHaveAccessibleDescription(OPEN_WHY);
  });

  // ATM-700: a question left open belongs to its tab; a switch takes the page away and back
  it('Submit review left open is there again on its tab, as it was; not on another, nor in the browser', async () => {
    const first = show(open(), { appTab: 't1' });
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: 'Half written' } });
    first.unmount();
    // Another tab's page of the same review: its own, closed
    const other = show(open(), { appTab: 't2' });
    expect(screen.queryByLabelText('Summary')).toBeNull();
    other.unmount();
    show(open(), { appTab: 't1' });
    expect(screen.getByLabelText('Summary')).toHaveValue('Half written');
  });

  it('in the browser (no tab), a form left open isn’t kept', async () => {
    const first = show(open());
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: 'Gone' } });
    first.unmount();
    show(open());
    expect(screen.queryByLabelText('Summary')).toBeNull();
  });

  it('a refresh keeps the summary being written; a decision made (the review updated) empties it', async () => {
    const { rerender } = show(open());
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: 'Half written' } });
    // The same review, asked for again: a new object, nothing changed
    await rerender({ page: open() });
    expect(screen.getByLabelText('Summary')).toHaveValue('Half written');
    // ATM-863: someone else's change moves `updated` (an agent's reply): what is being written stays
    const replied = open();
    replied.review = { ...replied.review, updated: '2026-11-17T10:30:00Z' };
    await rerender({ page: replied });
    expect(screen.getByLabelText('Summary')).toHaveValue('Half written');
    // The user's own decision sent, then seen back: it starts empty
    await fireEvent.click(screen.getByRole('button', { name: 'Comment' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    const decided = open();
    decided.review = { ...decided.review, updated: '2026-11-17T11:00:00Z' };
    await rerender({ page: decided });
    expect(screen.getByLabelText('Summary')).toHaveValue('');
  });

  it('a review sent back still takes the reviewer’s words, as Publish comments; it isn’t sent back again (ATM-597, CR-2)', async () => {
    const { onsubmit } = show(openAs('changes_requested'));
    expect(screen.getByRole('button', { name: 'Comment on the review' })).toBeEnabled();
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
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
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    expect(screen.queryByRole('button', { name: 'Request changes' })).toBeNull();
    const close = screen.getByRole('button', { name: 'Close review' });
    expect(close).toBeDisabled();
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: ' Wrong turn. ' } });
    await fireEvent.click(close);
    // A live review has no task in review to reject: no such option
    expect(screen.queryByLabelText(/also reject/)).toBeNull();
    expect(onclose).toHaveBeenCalledWith('Wrong turn.', false);
    expect(onsubmit).not.toHaveBeenCalled();
  });

  // ATM-747: Close wherever atm's `can` allows it, on a waiting review too, never by the page's own rule
  describe('Close on a waiting review, as atm allows it', () => {
    /** atm's answer for a waiting review's author: no decision of a reviewer's, its rounds and closing */
    const AUTHOR: Permissions = {
      ...REVIEWER,
      approve: no('CR-7 is yours: a reviewer approves it'),
      request_changes: no('CR-7 is yours: a reviewer sends it back'),
      round: yes,
    };
    /** Someone neither its author nor a reviewer: comment, nothing more */
    const SOMEONE_ELSE: Permissions = {
      ...REVIEWER,
      approve: no('not a reviewer of CR-7'),
      request_changes: no('not a reviewer of CR-7'),
      close: no('only its author or a reviewer closes CR-7'),
    };

    it.each([
      ['a reviewer', REVIEWER],
      ['its author', AUTHOR],
    ])('%s: Close beside the decisions, with why; and the option to reject its task too', async (_, can) => {
      const onclose = vi.fn();
      show(open({ can: { ...can, approve: no(OPEN_WHY) } }), { onclose });
      await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
      const close = screen.getByRole('button', { name: 'Close review' });
      expect(close).toBeDisabled();
      await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: 'Not needed after all.' } });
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
      await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
      await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: 'Superseded by CR-9.' } });
      await fireEvent.click(screen.getByRole('button', { name: 'Close review' }));
      expect(onclose).toHaveBeenCalledWith('Superseded by CR-9.', false);
    });

    it('several tasks: the option names them all', async () => {
      const page = open();
      show({ ...page, review: { ...page.review, tasks: ['ATM-1', 'ATM-2'] } }, { onclose: vi.fn() });
      await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
      expect(screen.getByLabelText('Closing, also reject its tasks in review')).toBeTruthy();
    });

    it('someone else, or a decided review: no Close, and no option', async () => {
      const { unmount } = show(open({ can: { ...SOMEONE_ELSE, approve: no(OPEN_WHY) } }), { onclose: vi.fn() });
      await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
      expect(screen.queryByRole('button', { name: 'Close review' })).toBeNull();
      expect(screen.queryByLabelText(/also reject/)).toBeNull();
      unmount();
      const page = open({ can: ENDED });
      show({ ...page, review: { ...page.review, status: 'approved' } }, { onclose: vi.fn() });
      expect(screen.queryByRole('button', { name: /Submit review|Close review/ })).toBeNull();
    });

    it('a review of no task: Close without the option', async () => {
      const page = open();
      show({ ...page, review: { ...page.review, tasks: [] } }, { onclose: vi.fn() });
      await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
      expect(screen.getByRole('button', { name: 'Close review' })).toBeTruthy();
      expect(screen.queryByLabelText(/also reject/)).toBeNull();
    });
  });

  it('an ended review (atm allows nothing) takes no decision and no poke; a busy page none until it is done', async () => {
    for (const page of [open(), data()]) {
      for (const status of ['approved', 'closed'] as const) {
        const { unmount } = show({ ...page, review: { ...page.review, status }, can: ENDED }, { onpoke: vi.fn() });
        expect(screen.queryByRole('button', { name: /Submit review|Approve|Poke/ })).toBeNull();
        unmount();
      }
    }
    show(open(), { busy: true });
    await fireEvent.click(screen.getByRole('button', { name: 'Submit review' }));
    expect(screen.getByRole('button', { name: 'Approve' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Request changes' })).toBeDisabled();
  });

  // ATM-1111: a person opens an ended review again, with why; no decision, but the poke goes on
  it('an ended review a person may reopen: Reopen asks why, then reopens; the poke stays, no decision', async () => {
    const onreopen = vi.fn().mockResolvedValueOnce('CR-7 is waiting: it can’t be reopened').mockResolvedValueOnce(null);
    show(
      { ...data(), review: { ...data().review, status: 'approved' }, can: REOPENABLE },
      { onreopen, onpoke: vi.fn() },
    );
    expect(screen.queryByRole('button', { name: /Submit review|Approve/ })).toBeNull();
    expect(screen.getByRole('button', { name: /Poke/ })).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: /Reopen/ }));
    const form = screen.getByRole('form', { name: 'Reopen' });
    const send = within(form).getByRole('button', { name: 'Reopen' });
    // A reason first
    expect(send).toBeDisabled();
    await fireEvent.input(screen.getByLabelText('Why reopen'), { target: { value: ' Missed a case. ' } });
    // Refused: the box keeps it, with why
    await fireEvent.click(send);
    expect(await screen.findByRole('alert')).toHaveTextContent('it can’t be reopened');
    expect(screen.getByLabelText('Why reopen')).toHaveValue(' Missed a case. ');
    // Reopened: the box closes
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

  // ATM-1111: Skip task, a person's decision on the task in one step, beside the review's decisions; the summary says why
  it('Skip task: offered where atm allows it, the summary its reason; it sends that and closes the form', async () => {
    const onskip = vi.fn();
    show({ ...data(), can: SKIPPABLE }, { onskip });
    await fireEvent.click(screen.getByRole('button', { name: 'Other decisions' }));
    const skip = screen.getByRole('button', { name: 'Skip task' });
    expect(skip).toBeDisabled();
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: ' Not needed after all. ' } });
    await fireEvent.click(skip);
    expect(onskip.mock.calls).toEqual([['Not needed after all.']]);
    await vi.waitFor(() => expect(screen.queryByLabelText('Summary')).toBeNull());
  });

  it('Skip tasks for a review of several; none where atm allows none or the host offers none', async () => {
    const several = { ...data(), review: { ...data().review, tasks: ['ATM-1', 'ATM-2'] }, can: SKIPPABLE };
    let shown = show(several, { onskip: vi.fn() });
    await fireEvent.click(screen.getByRole('button', { name: 'Other decisions' }));
    expect(screen.getByRole('button', { name: 'Skip tasks' })).toBeTruthy();
    shown.unmount();
    for (const [can, onskip] of [
      [REVIEWER, vi.fn()],
      [SKIPPABLE, undefined],
    ] as const) {
      shown = show({ ...data(), can }, { onskip });
      await fireEvent.click(screen.getByRole('button', { name: 'Other decisions' }));
      expect(screen.queryByRole('button', { name: /Skip task/ })).toBeNull();
      shown.unmount();
    }
  });

  it('every comment resolved (or none made): Submit review is Approve, one click; the other decisions beside it', async () => {
    const { onsubmit, unmount } = show(data({ chains: [chain('t1', 'src/a.rs', {}, true)] }));
    expect(screen.queryByRole('button', { name: 'Submit review' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Approve' }));
    expect(onsubmit).toHaveBeenCalledWith('approve', '');
    const more = screen.getByRole('button', { name: 'Other decisions' });
    await fireEvent.click(more);
    expect(more).toHaveAttribute('aria-expanded', 'true');
    await fireEvent.input(screen.getByLabelText('Summary'), { target: { value: 'One more thing.' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Request changes' }));
    expect(onsubmit).toHaveBeenLastCalledWith('request_changes', 'One more thing.');
    unmount();
    // No comments at all: nothing left open either
    show(data({ chains: [] }), { busy: true });
    expect(screen.getByRole('button', { name: 'Approve' })).toBeDisabled();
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
