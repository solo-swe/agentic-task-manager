import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ProjectEntry } from '../../src/lib/load';
import type { Timeline } from '$generated/api';
import AllTimelineStrip from '../../src/lib/timeline/AllTimelineStrip.svelte';

// All projects' last two weeks (lib/timeline/AllTimelineStrip.svelte, ATM-829): each project shown asked for its own,
// summed and drawn by RecentStrip. The client (api/timeline.ts) is a stub, as are the address and the navigation; the
// clock is fixed
const NOW = Date.parse('2026-11-20T12:00:30Z');
const where = vi.hoisted(() => ({ address: '/projects?hide=gone' }));
const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', async (actual) => ({
  ...(await actual()),
  navigate,
  currentAddress: () => where.address,
}));
const loadTimeline = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/api/timeline', () => ({ loadTimeline }));

const base: Timeline = {
  from: '2026-11-06T12:00:00Z',
  to: '2026-11-20T12:00:00Z',
  bucket: 'day',
  sprints: [],
  releases: [],
  tasks: [],
  reviews: [],
  inbox: [],
};
const TIMELINES: Record<string, Timeline> = {
  atm: {
    ...base,
    sprints: [
      {
        id: 'S1',
        name: 'Tabs',
        state: 'active',
        start: '2026-11-10T09:00:00Z',
        end: '2026-11-20T12:00:00Z',
        due: '',
        release: '',
      },
      // Planned from now: not drawn
      {
        id: 'S2',
        name: 'Next',
        state: 'planned',
        start: '2026-11-21T00:00:00Z',
        end: '2026-11-30T00:00:00Z',
        due: '2026-11-30',
        release: '',
      },
    ],
    releases: [{ id: '1.0', name: '1.0', state: 'released', at: '2026-11-09T10:00:00Z', planned: false }],
    tasks: [
      { start: '2026-11-12T00:00:00Z', started: 2, done: 1 },
      { start: '2026-11-13T00:00:00Z', started: 0, done: 3 },
    ],
  },
  lfb: {
    ...base,
    sprints: [
      {
        id: 'S1',
        name: 'Pages',
        state: 'closed',
        start: '2026-11-01T09:00:00Z',
        end: '2026-11-11T09:00:00Z',
        due: '',
        release: '',
      },
    ],
    tasks: [{ start: '2026-11-12T00:00:00Z', started: 1, done: 1 }],
  },
  // Nothing in the two weeks: no row
  idle: base,
};
const project = (id: string, key: string): ProjectEntry => ({
  id,
  name: `${id} project`,
  path: `/work/${id}`,
  missing: false,
  summary: { key } as ProjectEntry['summary'],
});
const PROJECTS = [project('atm', 'ATM'), project('lfb', 'LFB'), project('idle', 'IDL')];

describe('AllTimelineStrip', () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ['Date'], now: NOW });
    loadTimeline.mockReset();
    loadTimeline.mockImplementation(async (id: string) => ({
      unchanged: false,
      timeline: TIMELINES[id],
      validators: { etag: `"${id}"` },
    }));
    navigate.mockClear();
  });
  afterEach(() => vi.useRealTimers());

  const chart = async (container: HTMLElement) => {
    await waitFor(() => expect(container.querySelector('#all-recent-chart')?.getAttribute('aria-busy')).toBe('false'));
    return container.querySelector<HTMLElement>('#all-recent-chart')!;
  };

  it('asks atm for each project shown, its two weeks to the minute, the tasks per day', async () => {
    const { container } = render(AllTimelineStrip, { projects: PROJECTS });
    await chart(container);
    expect(loadTimeline.mock.calls.map((c) => c.slice(0, 4))).toEqual(
      ['atm', 'lfb', 'idle'].map((id) => [id, '2026-11-06T12:00:00Z', '2026-11-20T12:00:00Z', 'day']),
    );
  });

  it('the days summed; each project with something on a row of its own, named on hover; the planned left out', async () => {
    const { container } = render(AllTimelineStrip, { projects: PROJECTS });
    const strip = await chart(container);
    const days = [...strip.querySelectorAll<HTMLElement>('.tl-recent-count')];
    expect(days.map((d) => d.title)).toEqual([
      expect.stringMatching(/: 3 started, 2 done$/),
      expect.stringMatching(/: 0 started, 3 done$/),
    ]);
    const sprints = [...strip.querySelectorAll<HTMLElement>('[data-sprint]')];
    expect(sprints.map((s) => [s.textContent, s.style.top])).toEqual([
      ['Tabs', '0px'],
      ['Pages', '20px'],
    ]);
    expect(sprints[0].title).toMatch(/^ATM · Sprint Tabs: /);
    expect(sprints[1].title).toMatch(/^LFB · Sprint Pages: /);
    // Each row says whose it is (Hakan, CR-230); the columns have a legend
    expect(
      [...strip.querySelectorAll<HTMLElement>('[data-row-label]')].map((l) => [l.textContent, l.style.top]),
    ).toEqual([
      ['ATM', '0px'],
      ['LFB', '20px'],
    ]);
    expect(strip.querySelector('.tl-recent-legend')?.textContent).toBe('Tasks started Tasks done');
    expect(strip.querySelector('[data-release="1.0"]')?.getAttribute('title')).toMatch(/^ATM · Release 1\.0: made /);
    expect(strip.getAttribute('aria-label')).toBe('The last 14 days: 3 tasks started, 5 done, 2 sprints, 1 release');
    expect(container.querySelector('#all-recent-summary')?.textContent?.replace(/\s+/g, ' ').trim()).toBe(
      '3 started 5 done',
    );
  });

  it('its link opens All projects’ Timeline at the two weeks, with the projects the page shows', async () => {
    const { container } = render(AllTimelineStrip, { projects: PROJECTS });
    await chart(container);
    const link = container.querySelector<HTMLAnchorElement>('#all-overview-timeline')!;
    const href = link.getAttribute('href')!;
    expect(href).toMatch(/^\/timeline\?/);
    expect(href).toContain('hide=gone');
    expect(href).toContain('from=2026-11-06T12:00Z');
    await fireEvent.click(link);
    expect(navigate).toHaveBeenCalledWith(href);
  });

  // ATM-1039: a remote project whose machine is away is one
  it('one project that couldn’t be read is left out; the others drawn', async () => {
    loadTimeline.mockImplementation(async (id: string) => {
      if (id === 'lfb') throw new Error('HTTP 503');
      return { unchanged: false, timeline: TIMELINES[id], validators: { etag: `"${id}"` } };
    });
    const { container } = render(AllTimelineStrip, { projects: PROJECTS });
    const strip = await chart(container);
    expect([...strip.querySelectorAll('[data-sprint]')].map((s) => s.textContent)).toEqual(['Tabs']);
    expect(container.textContent).not.toContain('couldn’t be read');
  });

  it('no project that could be read says why, with no strip', async () => {
    loadTimeline.mockRejectedValue(new Error('HTTP 500'));
    const { container } = render(AllTimelineStrip, { projects: PROJECTS });
    await waitFor(() => expect(container.textContent).toContain('The timeline couldn’t be read: HTTP 500'));
    expect(container.querySelector('#all-recent-chart')).toBeNull();
  });

  it('a missing project isn’t asked for', async () => {
    const { container } = render(AllTimelineStrip, {
      projects: [project('atm', 'ATM'), { ...project('gone', 'GON'), missing: true }],
    });
    await chart(container);
    expect(loadTimeline.mock.calls.map((c) => c[0])).toEqual(['atm']);
  });
});
