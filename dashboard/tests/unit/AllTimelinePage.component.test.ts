import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ProjectEntry } from '../../src/lib/load';
import type { ProjectsTimeline, SprintSpan } from '$generated/api';
import { dashboard } from '../../src/lib/state.svelte';
import AllTimelinePage from '../../src/lib/timeline/AllTimelinePage.svelte';

// All projects' Timeline (lib/timeline/AllTimelinePage.svelte, ATM-818, docs/timeline-design.md §3): the client
// (api/timeline.ts) is a stub here, as are the address and the navigation; the clock is fixed. The frame it shares with
// a project's (moving in time, asking for three windows) is TimelinePage.component.test.ts's

const NOW = Date.parse('2026-11-20T12:00:00Z');
const DAY = 86_400_000;
const where = vi.hoisted(() => ({ address: '/timeline' }));
const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', async (actual) => ({
  ...(await actual()),
  navigate,
  currentAddress: () => where.address,
}));
const loadAllTimeline = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/api/timeline', () => ({ loadAllTimeline }));

const NOVEMBER = '/timeline?from=2026-11-01&to=2026-11-30';
/** A sprint, closed at `end`, or active to now (where atm ends one going) */
const sprint = (id: string, start: string, end: string | null, extra = {}): SprintSpan => ({
  id,
  name: `Sprint ${id}`,
  state: end ? 'closed' : 'active',
  start,
  end: end ?? new Date(NOW).toISOString(),
  due: null,
  release: null,
  ...extra,
});
const TIMELINE: ProjectsTimeline = {
  from: '2026-11-01T00:00:00Z',
  to: '2026-11-30T23:59:00Z',
  projects: [
    {
      id: 'p1',
      name: 'ATM',
      sprints: [
        sprint('S1', '2026-11-02T09:00:00Z', '2026-11-09T09:00:00Z', { release: '1.0' }),
        sprint('S2', '2026-11-10T09:00:00Z', null),
      ],
      releases: [{ id: '1.0', name: '1.0', state: 'released', at: '2026-11-09T10:00:00Z', planned: false }],
    },
    {
      id: 'p2',
      name: 'LFB',
      sprints: [sprint('L1', '2026-11-05T00:00:00Z', '2026-11-12T00:00:00Z')],
      releases: [{ id: '2.0', name: '2.0', state: 'planned', at: '2026-11-26T00:00:00Z', planned: true }],
    },
    // Left out by the project filter: not given to the page
    { id: 'p3', name: 'OUT', sprints: [sprint('O1', '2026-11-05T00:00:00Z', null)], releases: [] },
  ],
};
const answer = (timeline: Partial<ProjectsTimeline> = {}) => ({
  unchanged: false,
  timeline: { ...TIMELINE, ...timeline },
  validators: { etag: '"t1"' },
});

/** Days since 1970, as the summaries' burndowns count them */
const day = (iso: string) => Math.floor(Date.parse(iso) / DAY);
/** A listed project, its burndown [day, scope, remaining] each day */
const entry = (id: string, name: string, burndown: number[][]): ProjectEntry =>
  ({
    id,
    name,
    path: `/x/${id}`,
    missing: false,
    summary: { progress: { done: 0, total: 0, open_releases: [], done_days: [], burndown, forecast: null } },
  }) as unknown as ProjectEntry;
const PROJECTS = [
  entry('p1', 'Agentic Task Manager', [
    [day('2026-11-02'), 10, 10],
    [day('2026-11-05'), 10, 10],
    [day('2026-11-10'), 10, 6],
  ]),
  entry('p2', 'Lifebook', [
    [day('2026-11-05'), 4, 4],
    [day('2026-11-10'), 4, 4],
  ]),
  // Not in atm's answer (it couldn't be read): its lane is empty
  entry('p4', 'Quiet', []),
];

function at(address: string) {
  where.address = address;
  dashboard.address = address;
}

describe('AllTimelinePage', () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ['Date'], now: NOW });
    dashboard.projects = PROJECTS;
    dashboard.loadedAt = NOW;
    dashboard.projectId = null;
    at(NOVEMBER);
    loadAllTimeline.mockReset();
    loadAllTimeline.mockResolvedValue(answer());
    navigate.mockClear();
  });
  afterEach(() => {
    dashboard.projects = [];
    vi.useRealTimers();
  });

  const drawn = async (container: HTMLElement) =>
    waitFor(() => expect(container.querySelectorAll('[data-sprint]').length).toBeGreaterThan(0));
  const lanes = (container: HTMLElement) =>
    [...container.querySelectorAll<HTMLElement>('.tl-track[data-lane="project"]')].map((l) => l.dataset.project);

  it('asks for the window and one more on each side, never a bucket', async () => {
    const { container } = render(AllTimelinePage, { projects: PROJECTS });
    await drawn(container);
    expect(loadAllTimeline).toHaveBeenCalledWith('2026-10-02T00:00:00Z', '2026-12-31T00:00:00Z', undefined, undefined);
  });

  it('a lane per project given, in their order, named by its key, in its color; one atm left out is empty', async () => {
    const { container } = render(AllTimelinePage, { projects: PROJECTS });
    await drawn(container);
    expect(lanes(container)).toEqual(['p1', 'p2', 'p4']);
    const names = [...container.querySelectorAll('.tl-project-name')].map((n) => n.textContent);
    expect(names).toEqual(['ATM', 'LFB', 'Quiet']);
    const lane = (id: string) => container.querySelector<HTMLElement>(`.tl-track[data-project="${id}"]`)!;
    // Each its own color, from the palette
    const colors = ['p1', 'p2', 'p4'].map((id) => lane(id).style.getPropertyValue('--project-color'));
    expect(colors.every((c) => c.startsWith('var('))).toBe(true);
    expect(new Set(colors).size).toBe(3);
    expect([...lane('p1').querySelectorAll<HTMLElement>('[data-sprint]')].map((s) => s.dataset.sprint)).toEqual([
      'S1',
      'S2',
    ]);
    expect(lane('p2').querySelector('[data-release="2.0"]')?.classList.contains('planned')).toBe(true);
    expect(lane('p4').querySelectorAll('button')).toHaveLength(0);
    // The project filter left p3 out: not drawn though atm answered it
    expect(container.querySelector('[data-sprint="O1"]')).toBeNull();
  });

  it('only sprints and releases: no tasks, reviews or inbox lanes', async () => {
    const { container } = render(AllTimelinePage, { projects: PROJECTS });
    await drawn(container);
    const kinds = [...container.querySelectorAll<HTMLElement>('.tl-track')].map((t) => t.dataset.lane);
    expect(new Set(kinds)).toEqual(new Set(['burndown', 'project']));
  });

  it('an event’s hover text names its project', async () => {
    const { container } = render(AllTimelinePage, { projects: PROJECTS });
    await drawn(container);
    expect(container.querySelector('[data-sprint="L1"]')?.getAttribute('title')).toMatch(/^LFB · Sprint Sprint L1: /);
    expect(container.querySelector('[data-release="1.0"]')?.getAttribute('aria-label')).toMatch(
      /^ATM · Release 1\.0: made /,
    );
  });

  it('the open tasks of the projects given, summed, on top: its line and the count now', async () => {
    const { container } = render(AllTimelinePage, { projects: PROJECTS });
    await drawn(container);
    const line = container.querySelector('#timeline-burndown')!;
    // p1's 10 then 6, with p2's 4 from the 5th: 14, then 10 now
    expect(line.getAttribute('aria-label')).toBe('Open tasks in the projects shown: 10 now');
    expect(container.querySelector('.tl-burndown-top')?.textContent).toBe('14');
    expect(line.querySelector('path')?.getAttribute('d')).toMatch(/^M\S+ \S+( H\S+ V\S+)+$/);
  });

  it('only the projects given count in it', async () => {
    const { container } = render(AllTimelinePage, { projects: PROJECTS.slice(1) });
    await drawn(container);
    expect(container.querySelector('#timeline-burndown')?.getAttribute('aria-label')).toBe(
      'Open tasks in the projects shown: 4 now',
    );
  });

  it('no line without figures', async () => {
    const { container } = render(AllTimelinePage, { projects: [entry('p1', 'A', [])] });
    await drawn(container);
    expect(container.querySelector('#timeline-burndown')).toBeNull();
  });

  it('a project’s name opens its own Timeline at the same window', async () => {
    const { container } = render(AllTimelinePage, { projects: PROJECTS });
    await drawn(container);
    await fireEvent.click(container.querySelector('.tl-project-name[data-project="p2"]')!);
    const [address] = navigate.mock.lastCall as [string];
    const url = new URL(address, 'http://x');
    expect(url.pathname).toBe('/projects/p2/timeline');
    expect(url.searchParams.get('from')).toBe('2026-11-01');
    expect(url.searchParams.get('to')).toBe('2026-11-30');
  });

  it('a sprint opens its project’s Board on it; a release, the sprint it closed, else its project’s Progress', async () => {
    const { container } = render(AllTimelinePage, { projects: PROJECTS });
    await drawn(container);
    const opened = () => {
      const url = new URL((navigate.mock.lastCall as [string])[0], 'http://x');
      return { path: url.pathname, sprint: url.searchParams.get('sprint') };
    };
    await fireEvent.click(container.querySelector('[data-sprint="L1"]')!);
    expect(opened()).toEqual({ path: '/projects/p2/kanban', sprint: 'L1' });
    await fireEvent.click(container.querySelector('[data-release="1.0"]')!);
    expect(opened()).toEqual({ path: '/projects/p1/kanban', sprint: 'S1' });
    await fireEvent.click(container.querySelector('[data-release="2.0"]')!);
    expect(opened().path).toBe('/projects/p2/progress');
  });

  it('says so when no sprint or release is in the window', async () => {
    at('/timeline?from=2026-06-01&to=2026-06-30');
    const { container } = render(AllTimelinePage, { projects: PROJECTS });
    await drawn(container);
    expect(container.querySelector('#timeline-empty')).not.toBeNull();
  });
});
