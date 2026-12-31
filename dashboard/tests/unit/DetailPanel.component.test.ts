import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import DetailPanel from '../../src/lib/details/DetailPanel.svelte';
import { defaultCustomization, everything, withFeature } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import { compmdSettled } from './compmd.helpers';
import { dashboard } from '../../src/lib/state.svelte';
import type { DerivedFacts } from '$generated/api';
import type { Task, TasksFile } from '../../src/lib/types';
import { derived } from './views';
import archiveFile from '../fixtures/archive.json';
import sprints from '../fixtures/sprints.json';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard, loadStored } from './components.helpers';
import { failDetails, holdDetails, shown } from './task-detail.fakes';

vi.mock('../../src/lib/compmd', async (actual) => ({
  ...(await actual()),
  loadCompmd: (await import('./compmd.helpers')).realCompmd,
}));
vi.mock('../../src/lib/task-detail', async (actual) => ({
  ...(await actual()),
  loadTaskDetail: (await import('./task-detail.fakes')).fromLoaded,
}));

const archive = archiveFile as unknown as TasksFile;

const atmSays = (facts: Partial<DerivedFacts>) => ({ derived: derived(facts) });
const forReview = atmSays({ kind: 'review', waiting: { on: 'reviewer' } });

async function open(fields: Record<string, unknown>, id = 'T-005') {
  const tasks = standard.tasks.map((t) => (t.id === id ? { ...t, ...fields } : t));
  loadIntoDashboard({ ...standard, tasks });
  const result = render(DetailPanel);
  dashboard.showDetail(id);
  await shown();
  return result.container;
}

describe('DetailPanel', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
    dashboard.projectId = 'p1';
  });
  afterEach(() => {
    dashboard.projectId = null;
  });

  const railGroups = (container: HTMLElement) =>
    [...container.querySelectorAll<HTMLElement>('#detail-rail .detail-rail-item')].map((b) => b.dataset.group);
  const bodyGroups = (container: HTMLElement) =>
    [...container.querySelectorAll<HTMLElement>('#detail-body [data-group]')].map((g) => g.dataset.group);

  describe('a task opened from its card, before atm answers', () => {
    const card = () => ({ ...standard.tasks.find((t) => t.id === 'T-005')!, name: 'As the card has it' }) as Task;

    it('should show the card’s head at once, with no edit, then atm’s details in its place', async () => {
      const release = holdDetails();
      const { container } = render(DetailPanel);
      dashboard.showDetail('T-005', card());
      await shown();
      expect(container.querySelector('.detail-title')?.textContent).toContain('As the card has it');
      expect(container.querySelector('#detail-loading')).not.toBeNull();
      expect(container.querySelector('#detail-edit')).toBeNull();
      expect(container.querySelector('#detail-comment')).toBeNull();
      expect(container.querySelector('#detail-body')).toBeNull();
      release();
      await shown();
      expect(container.querySelector('#detail-loading')).toBeNull();
      expect(container.querySelector('#detail-body')).not.toBeNull();
      expect(container.querySelector('.detail-title')?.textContent).not.toContain('As the card has it');
    });

    it('should say a failed load failed, with Try again, and show the details once it loads', async () => {
      const error = vi.spyOn(console, 'error').mockImplementation(() => {});
      failDetails();
      const { container } = render(DetailPanel);
      dashboard.showDetail('T-005', card());
      await shown();
      expect(container.querySelector('.detail-title')?.textContent).toContain('As the card has it');
      expect(container.querySelector('#detail-failed')).not.toBeNull();
      expect(container.querySelector('#detail-loading')).toBeNull();
      failDetails(false);
      await fireEvent.click(container.querySelector('#detail-retry')!);
      await shown();
      expect(container.querySelector('#detail-failed')).toBeNull();
      expect(container.querySelector('#detail-body')).not.toBeNull();
      error.mockRestore();
    });

    it('should say a failed load failed with no card to show', async () => {
      const error = vi.spyOn(console, 'error').mockImplementation(() => {});
      failDetails();
      const { container } = render(DetailPanel);
      dashboard.showDetail('T-005');
      await shown();
      expect(container.querySelector('.detail-title')).toBeNull();
      expect(container.querySelector('#detail-failed')).not.toBeNull();
      failDetails(false);
      error.mockRestore();
    });

    it('should drop the card once atm has answered', async () => {
      render(DetailPanel);
      dashboard.showDetail('T-005', card());
      await shown();
      expect(dashboard.cardOf('T-005')).toBeNull();
    });

    it('should show nothing of a card that names another task', async () => {
      const release = holdDetails();
      const { container } = render(DetailPanel);
      dashboard.showDetail('T-004', card());
      await shown();
      expect(container.querySelector('.detail-title')).toBeNull();
      release();
      await shown();
      expect(container.querySelector('#detail-body')).not.toBeNull();
    });
  });

  it('a task should offer to open as a page, and an inbox item should not, as no task page can find it', async () => {
    const asTask = await open({});
    expect(asTask.querySelector('#detail-open-page')).not.toBeNull();
    dashboard.collection = 'inbox';
    try {
      const asItem = await open({});
      expect(asItem.querySelector('.detail-title')).not.toBeNull();
      expect(asItem.querySelector('#detail-open-page')).toBeNull();
    } finally {
      dashboard.collection = 'tasks';
    }
  });

  it('a conversation group only with a conversation; Comment starts one', async () => {
    const quiet = await open({});
    expect(bodyGroups(quiet)).not.toContain('conversation');
    await fireEvent.click(quiet.querySelector('#detail-comment')!);
    expect(bodyGroups(quiet)).toContain('conversation');
    expect(quiet.querySelector('#detail-comment')).toBeNull();
    expect(quiet.querySelector('#conversation-new')).not.toBeNull();
    const talked = await open(
      { comments: [{ id: 'c1', at: '2026-01-01T00:00:00Z', text: 'Why?', issue: true }] },
      'T-004',
    );
    expect(bodyGroups(talked)).toContain('conversation');
    expect(railGroups(talked)).toContain('conversation');
    expect(talked.querySelector('#detail-comment')).toBeNull();
  });

  it('Escape closes the open panel, not one a composer or menu already handled, and does nothing when closed', async () => {
    await open({});
    const handled = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
    handled.preventDefault();
    document.dispatchEvent(handled);
    expect(dashboard.detailOpen).toBe(true);
    fireEvent.keyDown(document, { key: 'Enter' });
    expect(dashboard.detailOpen).toBe(true);
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(dashboard.detailOpen).toBe(false);
    const close = vi.spyOn(dashboard, 'closeDetail');
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(close).not.toHaveBeenCalled();
  });

  it('opening should take the focus from the card it was opened from, and closing should give it back (ATM-1430)', async () => {
    const card = document.createElement('a');
    card.href = '#';
    document.body.append(card);
    card.focus();
    await open({});
    expect(document.activeElement).toBe(document.body);
    fireEvent.keyDown(document, { key: 'Escape' });
    await Promise.resolve();
    expect(document.activeElement).toBe(card);
    card.remove();
  });

  it('closing should leave the focus alone when the card it was opened from is gone (ATM-1430)', async () => {
    const card = document.createElement('a');
    card.href = '#';
    document.body.append(card);
    card.focus();
    await open({});
    card.remove();
    fireEvent.keyDown(document, { key: 'Escape' });
    await Promise.resolve();
    expect(document.activeElement).not.toBe(card);
  });

  it('shows its sprint and release, and the sprints it was carried through, flagged from twice (SR-7.6, SR-4.5)', async () => {
    loadStored(sprints);
    const { container } = render(DetailPanel);
    dashboard.showDetail('T-003');
    await shown();
    expect(container.querySelector('#detail-sprint')).toHaveTextContent('Ada Lovelace');
    expect(container.querySelector('#detail-release')).toHaveTextContent('release 1.0');
    const items = [...container.querySelectorAll('#detail-sprint-history li strong')].map((s) => s.textContent);
    expect(items).toEqual(['Foundations', 'Ada Lovelace']);
    expect(container.querySelector('.detail-carried')).toBeNull();

    dashboard.showDetail('T-005');
    await shown();
    expect(container.querySelector('#detail-sprint')).toHaveTextContent('Backlog');
    expect(container.querySelector('#detail-release')).toBeNull();
    expect(container.querySelector('#detail-sprint-history')).toBeNull();
  });

  it('shows the review mode and state, the sprint review, with you and components (SR-7.6)', async () => {
    const container = await open({
      status: 'in_review',
      review: 'blocker',
      review_state: 'changes_requested',
      with: 'user',
      components: ['ui', 'api'],
      sprint_review: 'pending',
      derived: {
        kind: 'review',
        ready: false,
        waiting_for: [],
        priority: 'P2',
        archived: false,
        effective_review: 'blocker',
      },
    });
    expect(container.querySelector('#detail-review-mode')).toHaveTextContent('review: blocker');
    expect(container.querySelector('.task-meta [data-review-state]')).toHaveTextContent('Changes requested');
    expect(container.querySelector('#detail-sprint-review')).toHaveTextContent('waits for the sprint review');
    expect(container.querySelector('#detail-with-user')).toHaveTextContent('with you');
    expect([...container.querySelectorAll('.task-meta .component-chip')].map((c) => c.textContent)).toEqual([
      'review: blocker',
      'api',
      'ui',
    ]);
    const plain = await open({});
    expect(plain.querySelector('#detail-review-mode')).toBeNull();
    expect(plain.querySelector('#detail-with-user')).toBeNull();
    const unreviewed = await open({
      derived: {
        kind: 'todo',
        ready: true,
        waiting_for: [],
        priority: 'P2',
        archived: false,
        effective_review: 'none',
      },
    });
    expect(unreviewed.querySelector('#detail-review-mode')).toHaveTextContent('review: none');
  });

  it('shows the links, resolution and release atm gives, not what the fields would say', async () => {
    const fields: Record<string, Record<string, unknown>> = {
      'T-002': {
        status: 'skipped',
        release: '9.9',
        derived: {
          kind: 'skipped',
          resolution: 'obsolete',
          required_by: ['T-004'],
          related_by: ['T-001'],
          duplicated_by: ['T-003'],
          effective_release: '2.0',
        },
      },
    };
    loadIntoDashboard({ ...standard, tasks: standard.tasks.map((t) => ({ ...t, ...fields[t.id] })) });
    const { container } = render(DetailPanel);
    const ids = (selector: string) =>
      [...container.querySelectorAll(`${selector} .detail-dep-item strong`)].map((s) => s.textContent);
    dashboard.showDetail('T-002');
    await shown();
    expect(ids('#detail-related')).toEqual(['T-001']);
    expect(ids('#detail-duplicated-by')).toEqual(['T-003']);
    expect(container.querySelector('#detail-resolution')).toHaveTextContent('obsolete');
    expect(container.textContent).toContain('Required By');
    expect(container.textContent).toContain('2.0');
    expect(container.textContent).not.toContain('9.9');
  });

  it('shows how it ended when not done, what it duplicates or is duplicated by, and related tasks both ways (SR-7.6)', async () => {
    const fields: Record<string, Record<string, unknown>> = {
      'T-001': { related: ['T-002'] },
      'T-003': { status: 'skipped', resolution: 'duplicate', duplicate_of: 'T-002' },
      'T-004': { related: ['T-002', 'T-099'] },
    };
    loadIntoDashboard({ ...standard, tasks: standard.tasks.map((t) => ({ ...t, ...fields[t.id] })) });
    const { container } = render(DetailPanel);
    const ids = (selector: string) =>
      [...container.querySelectorAll(`${selector} .detail-dep-item strong`)].map((s) => s.textContent);

    dashboard.showDetail('T-002');
    await shown();
    expect(ids('#detail-related')).toEqual(['T-001', 'T-004']);
    expect(ids('#detail-duplicated-by')).toEqual(['T-003']);
    expect(container.querySelector('#detail-resolution')).toBeNull();
    expect(railGroups(container)).toContain('dependencies');

    dashboard.showDetail('T-003');
    await shown();
    expect(container.querySelector('#detail-resolution')).toHaveTextContent('duplicate');
    expect(ids('#detail-duplicate-of')).toEqual(['T-002']);

    dashboard.showDetail('T-004');
    await shown();
    expect(container.querySelector('#detail-related [data-archived="T-099"]')).toHaveTextContent('not found');
    container.querySelector<HTMLElement>('#detail-related .detail-dep-item:not(.archived)')!.click();
    await shown();
    expect(dashboard.detailId).toBe('T-002');
  });

  it('a skipped task shows won’t do, its default resolution', async () => {
    const container = await open({ status: 'skipped' });
    expect(container.querySelector('#detail-resolution')).toHaveTextContent("won't do");
  });

  it('a task carried twice or more is flagged, as atm counts it (derived.carried)', async () => {
    const tasks = sprints.tasks.map((t) =>
      t.id === 'T-003' ? { ...t, derived: { carried: 2 } as Task['derived'] } : t,
    );
    loadStored({ ...sprints, tasks });
    const { container } = render(DetailPanel);
    dashboard.showDetail('T-003');
    await shown();
    expect(container.querySelector('.detail-carried')).toHaveTextContent('carried 2 times');
  });

  it('has a rail entry per group, in the order of the groups, Notes only with notes', async () => {
    const plain = await open({ notes: [] });
    expect(railGroups(plain)).not.toContain('notes');
    expect(railGroups(plain)).toEqual(bodyGroups(plain));
    expect(railGroups(plain)[0]).toBe('info');
    expect(railGroups(plain).at(-1)).toBe('ref');

    const noted = await open({ notes: [{ at: '2026-04-01T08:00:00Z', kind: 'outcome', text: 'Done' }] });
    expect(railGroups(noted)).toContain('notes');
    expect(railGroups(noted)).toEqual(bodyGroups(noted));
    const labels = [...noted.querySelectorAll('#detail-rail .detail-rail-label')].map((l) => l.textContent);
    expect(labels).toContain('Notes');
  });

  it('lists the notes newest first, with kind, author and time; a legacy last_failure among them', async () => {
    const container = await open({
      notes: [
        { at: '2026-04-01T08:00:00Z', by: 'claude:aaaa', kind: 'handoff', text: 'Toolbar done; links left' },
        { at: '2026-04-02T08:00:00Z', by: 'Hakan', kind: 'rejection', text: 'Use the icon set' },
      ],
      last_failure: { at: '2026-04-01T12:00:00Z', reason: 'lint failed' },
    });
    await compmdSettled();
    const items = [...container.querySelectorAll('#detail-notes .detail-note')];
    expect(items.map((n) => (n as HTMLElement).dataset.kind)).toEqual(['rejection', 'failure', 'handoff']);
    expect(items[0].querySelector('.note-kind')).toHaveTextContent('Rejected');
    expect(items[0].querySelector('.note-meta')).toHaveTextContent(/^Hakan · /);
    expect(items[0].querySelector('.note-text')).toHaveTextContent('Use the icon set');
    expect(items[1].querySelector('.note-text')).toHaveTextContent('lint failed');
  });

  it('shows the commit, short, with the full SHA on hover; without a repository address a click says how to set one', async () => {
    const container = await open({ commit: 'e4969ae0123456789abcdef' });
    expect(container.querySelector('#detail-commit code')).toHaveTextContent(/^e4969ae$/);
    const ref = container.querySelector('#detail-commit .repo-ref')!;
    expect(ref).toHaveAttribute('title', 'e4969ae0123456789abcdef');
    expect(ref.tagName).toBe('BUTTON');
    await fireEvent.click(ref);
    expect(container.querySelector('#detail-commit .repo-hint')).toHaveTextContent('atm repository set <url>');
  });

  it('links the commit to GitHub when meta.repository is a GitHub repository', async () => {
    const tasks = standard.tasks.map((t) => (t.id === 'T-005' ? { ...t, commit: 'e4969ae0123' } : t));
    loadIntoDashboard({ ...standard, meta: { ...standard.meta, repository: 'https://github.com/acme/demo' }, tasks });
    const { container } = render(DetailPanel);
    dashboard.showDetail('T-005');
    await shown();
    const link = container.querySelector('#detail-commit a.repo-ref')!;
    expect(link).toHaveAttribute('href', 'https://github.com/acme/demo/commit/e4969ae0123');
    expect(link).toHaveAttribute('target', '_blank');
    expect(container.querySelector('#detail-commit-note')).toHaveTextContent(
      'The link works once the commit is pushed',
    );
  });

  it('no push warning when the task is in a PR, or without a link', async () => {
    const tasks = standard.tasks.map((t) =>
      t.id === 'T-005' ? { ...t, commit: 'e4969ae0123', pr: { number: 3 } } : t,
    );
    loadIntoDashboard({ ...standard, meta: { ...standard.meta, repository: 'https://github.com/acme/demo' }, tasks });
    const { container } = render(DetailPanel);
    dashboard.showDetail('T-005');
    await shown();
    expect(container.querySelector('#detail-commit a.repo-ref')).not.toBeNull();
    expect(container.querySelector('#detail-commit-note')).toBeNull();
    expect((await open({ commit: 'e4969ae0123' })).querySelector('#detail-commit-note')).toBeNull();
  });

  it('a blocked task lists its questions and how to answer them', async () => {
    const questions = ['REST or GraphQL?', 'Which DB?'];
    const container = await open({
      status: 'blocked',
      waiting_on: 'user',
      questions,
      ...atmSays({ kind: 'blocked', waiting: { on: 'user', questions } }),
    });
    await compmdSettled();
    const section = container.querySelector('#detail-blocked')!;
    expect(section).toHaveTextContent('Waiting on you · 2 questions');
    expect([...section.querySelectorAll('.block-questions li')].map((li) => li.textContent?.trim())).toEqual([
      'REST or GraphQL?',
      'Which DB?',
    ]);
    expect(section).toHaveTextContent("atm task state T-005 todo --answer '…'");
  });

  it('says who created, started and completed it, and who tried before', async () => {
    const container = await open({
      created_by: 'Hakan',
      started_by: 'claude:cccc',
      completed_by: 'Hakan',
      notes: [{ at: '2026-04-01T08:00:00Z', by: 'claude:aaaa', kind: 'handoff', text: 'half done' }],
    });
    const who = container.querySelector('#detail-actors')!;
    expect(who).toHaveTextContent('Created by Hakan · started by claude:cccc · completed by Hakan');
    expect(who).toHaveTextContent('Earlier attempts: claude:aaaa');
  });

  it('a dependency on an archived task is a stub', async () => {
    const tasks = standard.tasks.map((t) => (t.id === 'T-001' ? { ...t, dependencies: ['T-090'] } : t));
    loadIntoDashboard({ ...standard, meta: { ...standard.meta, archived: 3 }, tasks }, archive);
    const { container } = render(DetailPanel);
    dashboard.showDetail('T-001');
    await shown();
    expect(container.querySelector('.detail-dep-item[data-archived="T-090"]')).toHaveTextContent(
      /T-090\s*· archived, done/,
    );
  });

  it('opens an archived task, marked as archived', async () => {
    loadIntoDashboard(standard, archive);
    const { container } = render(DetailPanel);
    dashboard.showDetail('T-091');
    await shown();
    expect(container.querySelector('#detail-archived')).toHaveTextContent('archived');
  });

  it('renders the description with CompMD: GFM, HTML outside the allowlist kept as text, links in a new tab', async () => {
    const container = await open({
      description:
        '## Goal\n\nLog **every** sign-in.\n\n- the IP\n- the time\n\n```\natm show T-005\n```\n\n' +
        '| a | b |\n|---|---|\n| 1 | 2 |\n\n- [x] done\n\n' +
        'See [the spec](https://example.com/spec). <i>not italic</i> <script>bad()</script>',
    });
    await compmdSettled();
    const desc = container.querySelector('#detail-description')!;
    expect(desc.querySelector('h2')).toHaveTextContent('Goal');
    expect(desc.querySelector('strong')).toHaveTextContent('every');
    expect([...desc.querySelectorAll('ul:not(:has(.compmd-task)) > li')].map((li) => li.textContent)).toEqual([
      'the IP',
      'the time',
    ]);
    expect(desc.querySelector('pre code')).toHaveTextContent('atm show T-005');
    expect(desc.querySelectorAll('table td')).toHaveLength(2);
    expect(desc.querySelector('.compmd-task input[type=checkbox]')).toBeChecked();
    expect(desc.querySelector('a')).toHaveAttribute('target', '_blank');
    expect(desc.querySelector('i')).toBeNull();
    expect(desc.querySelector('script')).toBeNull();
    expect(desc).toHaveTextContent('<i>not italic</i>');
  });

  it('lists use cases and requirements one a line; one written as a link is a link, a bare ID text (T-403)', async () => {
    const container = await open({
      use_cases: [],
      requirements: ['[the phrase that defines it](docs/x.md#:~:text=SR%2D2.1)', 'SR-9'],
    });
    await compmdSettled();
    const entries = (label: string) => {
      const section = [...container.querySelectorAll('.detail-section')].find(
        (s) => s.querySelector('.label')?.textContent === label,
      )!;
      return [...section.querySelectorAll('.detail-refs > .detail-ref')];
    };
    expect(entries('Requirements').map((e) => e.textContent?.trim())).toEqual(['the phrase that defines it', 'SR-9']);
    expect(entries('Requirements')[0].querySelector('a')).toHaveTextContent('the phrase that defines it');
    expect(entries('Requirements')[1].querySelector('a')).toBeNull();
    expect(entries('Use Cases')).toEqual([]);
    expect(container.querySelector('.req-badge, .uc-badge')).toBeNull();
  });

  it('the task’s own data is md.data.task (T-284)', async () => {
    const container = await open({
      description: 'This is {{md.data.task.id}}, {{md.data.task.status}}.',
      status: 'todo',
    });
    await compmdSettled();
    expect(container.querySelector('#detail-description')).toHaveTextContent('This is T-005, todo.');
  });

  it('a # link scrolls to the heading in the same text; a link atm wouldn’t follow isn’t one', async () => {
    const container = await open({ description: '[jump](#setup) [bad](javascript:x)\n\n## Setup\n\nThere.' });
    await compmdSettled();
    const desc = container.querySelector('#detail-description')!;
    const heading = desc.querySelector('h2')!;
    const scrolled = vi.fn();
    heading.scrollIntoView = scrolled;
    await fireEvent.click(desc.querySelector('a[href="#setup"]')!);
    expect(scrolled).toHaveBeenCalled();
    expect(desc.querySelector('a[href^="javascript"]')).toBeNull();
    expect(desc).toHaveTextContent('jump bad');
  });

  it('renders notes, the review note and questions with CompMD, with HTML kept as text (T-219)', async () => {
    const container = await open({
      status: 'in_review',
      ...forReview,
      notes: [
        { at: '2026-04-01T08:00:00Z', by: 'Hakan', kind: 'done', text: 'Ran `npm test`; see [CI](https://ci.example)' },
        { at: '2026-04-02T08:00:00Z', by: 'claude:aaaa', kind: 'review', text: 'Check **the toolbar** <i>x</i>' },
      ],
    });
    await compmdSettled();
    const notes = [...container.querySelectorAll('#detail-notes .note-text')];
    expect(notes.map((n) => n.textContent!.trim())).toEqual(['Check the toolbar <i>x</i>', 'Ran npm test; see CI']);
    expect(notes[0].querySelector('strong')).toHaveTextContent('the toolbar');
    expect(notes[0].querySelector('i')).toBeNull();
    expect(notes[1].querySelector('code')).toHaveTextContent('npm test');
    expect(notes[1].querySelector('a')).toHaveAttribute('href', 'https://ci.example');
    expect(notes[1].querySelector('a')).toHaveAttribute('target', '_blank');
    expect(container.querySelector('#detail-review .review-note strong')).toHaveTextContent('the toolbar');

    const asked = ['Keep `--force`? [why](javascript:x)'];
    const blocked = await open({
      status: 'blocked',
      waiting_on: 'user',
      questions: asked,
      ...atmSays({ kind: 'blocked', waiting: { on: 'user', questions: asked } }),
    });
    await compmdSettled();
    const question = blocked.querySelector('.block-questions li')!;
    expect(question.querySelector('code')).toHaveTextContent('--force');
    expect(question.querySelector('a')).toBeNull();
    expect(question).toHaveTextContent('Keep --force? why');
  });

  describe('its code reviews', () => {
    const links = (container: HTMLElement, section: string) =>
      [...container.querySelectorAll<HTMLAnchorElement>(`${section} .review-link`)].map((a) => [
        a.dataset.review,
        a.classList.contains('prominent'),
        a.getAttribute('href'),
      ]);
    const reviews = [
      { id: 'u1', ref: 'CR-3' },
      { id: 'u2', ref: 'CR-7' },
    ];
    beforeEach(() => {
      dashboard.projectId = 'p1';
      customization.value = everything();
    });
    afterEach(() => {
      dashboard.projectId = null;
      customization.value = defaultCustomization();
    });

    it('with Review off: no review link, in review or not; in review, still why it waits', async () => {
      customization.value = withFeature(everything(), 'reviews', false);
      const inReview = await open({ status: 'in_review', ...forReview, code_reviews: reviews });
      expect(inReview.querySelector('#detail-review')).not.toBeNull();
      expect(inReview.querySelector('.review-link')).toBeNull();
      const done = await open({ status: 'done', code_reviews: reviews });
      expect(done.querySelector('#detail-code-reviews')).toBeNull();
    });

    it('in review with one: it, prominent, linking to its page; with two, the latest first and the other after it', async () => {
      const one = await open({ status: 'in_review', ...forReview, code_reviews: reviews.slice(1) });
      expect(links(one, '#detail-review')).toEqual([['CR-7', true, '/projects/p1/reviews/CR-7']]);
      const two = await open({ status: 'in_review', ...forReview, code_reviews: reviews });
      expect(links(two, '#detail-review')).toEqual([
        ['CR-7', true, '/projects/p1/reviews/CR-7'],
        ['CR-3', false, '/projects/p1/reviews/CR-3'],
      ]);
      expect(two.querySelector('#detail-code-reviews')).toBeNull();
    });

    it('in review: the review atm says it waits on first, prominent, the others after it', async () => {
      const waitsOnOlder = atmSays({
        kind: 'review',
        waiting: { on: 'reviewer' },
        review: { id: 'u1', ref: 'CR-3', status: 'waiting' },
      });
      const container = await open({ status: 'in_review', ...waitsOnOlder, code_reviews: reviews });
      expect(links(container, '#detail-review')).toEqual([
        ['CR-3', true, '/projects/p1/reviews/CR-3'],
        ['CR-7', false, '/projects/p1/reviews/CR-7'],
      ]);
    });

    it('in review without one: no link, as before', async () => {
      const container = await open({ status: 'in_review', ...forReview });
      expect(container.querySelector('#detail-review')).not.toBeNull();
      expect(container.querySelector('.review-link')).toBeNull();
    });

    it('not in review: its reviews in a section of their own, none prominent, oldest first', async () => {
      const container = await open({ status: 'done', code_reviews: reviews });
      expect(container.querySelector('#detail-review')).toBeNull();
      expect(links(container, '#detail-code-reviews')).toEqual([
        ['CR-3', false, '/projects/p1/reviews/CR-3'],
        ['CR-7', false, '/projects/p1/reviews/CR-7'],
      ]);
      expect((await open({ status: 'done' })).querySelector('#detail-code-reviews')).toBeNull();
    });

    it('the status the page knows, never asked for; needs you when the project’s summary says so', async () => {
      const { learnReviews } = await import('../../src/lib/reviews/known.svelte');
      const container = await open({ status: 'in_review', ...forReview, code_reviews: reviews });
      const latest = () => container.querySelector('#detail-review .review-link.prominent')!;
      expect(latest().textContent).toBe('CR-7');
      learnReviews('p1', [{ reference: 'CR-7', status: 'waiting' }]);
      await shown();
      expect(latest().textContent).toBe('CR-7Waiting for review');
      dashboard.projects = [
        {
          id: 'p1',
          name: 'P',
          path: '/p',
          missing: false,
          summary: { needs_you_reviews: [{ reference: 'CR-7', title: 'T', why: 'review' }] } as never,
        },
      ];
      await shown();
      expect(latest().querySelector('.review-link-needs')).toHaveTextContent('needs you');
      dashboard.projects = [];
    });

    it('a review atm can’t read says so, with why, instead of its status; readable again, its status', async () => {
      const { learnReviews, learnUnreadable } = await import('../../src/lib/reviews/known.svelte');
      learnReviews('p1', [{ reference: 'CR-7', status: 'waiting' }]);
      const container = await open({ status: 'in_review', ...forReview, code_reviews: reviews });
      const latest = () => container.querySelector('#detail-review .review-link.prominent')!;
      learnUnreadable('p1', [{ reference: 'CR-7', problem: 'no status frozen' }]);
      learnUnreadable('p2', [{ reference: 'CR-3', problem: 'another project’s' }]);
      await shown();
      expect(latest().textContent).toBe("CR-7can't be read");
      expect(latest().querySelector('.review-link-unreadable')).toHaveAttribute('title', 'no status frozen');
      expect(container.querySelector('[data-review="CR-3"] .review-link-unreadable')).toBeNull();
      learnUnreadable('p1', []);
      await shown();
      expect(latest().textContent).toBe('CR-7Waiting for review');
      learnUnreadable('p2', []);
    });
  });

  it('a reference that names no task says so, as atm answered (ATM-1239)', async () => {
    const { container } = render(DetailPanel);
    dashboard.showDetail('T-999');
    await shown();
    expect(container.querySelector('#detail-missing')?.textContent).toBe('No task T-999 in this project.');
    expect(container.querySelector('.detail-title')).toBeNull();
  });

  it('a plain description is one paragraph, as before', async () => {
    const container = await open({ description: 'Add the editor.' });
    await compmdSettled();
    const paragraphs = container.querySelectorAll('#detail-description .compmd-page p');
    expect([...paragraphs].map((p) => p.textContent)).toEqual(['Add the editor.']);
  });

  it('has no notes, commit or blocked section when the task has none', async () => {
    const container = await open({});
    expect(container.querySelector('#detail-actors')).toBeNull();
    expect(container.querySelector('#detail-notes')).toBeNull();
    expect(container.querySelector('#detail-commit')).toBeNull();
    expect(container.querySelector('#detail-blocked')).toBeNull();
  });
});
