import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Timeline } from '../../src/lib/project-timeline';
import TimelineStrip from '../../src/lib/timeline/TimelineStrip.svelte';

// The Overview's last two weeks (lib/timeline/TimelineStrip.svelte, ATM-819, docs/timeline-design.md §5): the client
// (api/timeline.ts) is a stub here, as are the address and the navigation; the clock is fixed

const NOW = Date.parse('2026-11-20T12:00:30Z');
const where = vi.hoisted(() => ({ address: '/projects/fixture/project' }));
const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', async (actual) => ({
  ...(await actual()),
  navigate,
  currentAddress: () => where.address,
}));
const loadTimeline = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/api/timeline', () => ({ loadTimeline }));

const TIMELINE: Timeline = {
  from: '2026-11-06T12:00:00Z',
  to: '2026-11-20T12:00:00Z',
  bucket: 'day',
  sprints: [
    // Started before the window: drawn from its left edge
    {
      id: 'S1',
      name: 'First',
      state: 'closed',
      start: '2026-11-01T09:00:00Z',
      end: '2026-11-09T09:00:00Z',
      due: '',
      release: '1.0',
    },
    { id: 'S2', name: 'Second', state: 'active', start: '2026-11-10T09:00:00Z', end: null, due: '', release: '' },
    // Planned, from now: not in the last two weeks
    {
      id: 'S3',
      name: 'Next',
      state: 'planned',
      start: '2026-11-20T12:00:00Z',
      end: '2026-11-24T00:00:00Z',
      due: '2026-11-24',
      release: '2.0',
    },
  ],
  releases: [
    { id: '1.0', name: '1.0', state: 'released', at: '2026-11-09T10:00:00Z', planned: false },
    { id: '2.0', name: '2.0', state: 'planned', at: '2026-11-24T00:00:00Z', planned: true },
  ],
  tasks: [
    { start: '2026-11-12T00:00:00Z', started: 2, done: 1 },
    { start: '2026-11-13T00:00:00Z', started: 0, done: 4 },
  ],
  reviews: [],
  inbox: [],
};
const answer = (timeline: Partial<Timeline> = {}) => ({
  unchanged: false,
  timeline: { ...TIMELINE, ...timeline },
  validators: { etag: '"t1"' },
});

describe('TimelineStrip', () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ['Date'], now: NOW });
    loadTimeline.mockReset();
    loadTimeline.mockResolvedValue(answer());
    navigate.mockClear();
  });
  afterEach(() => vi.useRealTimers());

  const strip = async (container: HTMLElement) => {
    await waitFor(() => expect(container.querySelector('#overview-timeline')?.getAttribute('aria-busy')).toBe('false'));
    return container.querySelector<HTMLElement>('#overview-timeline')!;
  };
  const left = (el: Element | null) => parseFloat((el as HTMLElement).style.left);
  const width = (el: Element | null) => parseFloat((el as HTMLElement).style.width);

  it('asks atm for the last two weeks to the minute, the tasks per day', async () => {
    const { container } = render(TimelineStrip, { project: 'fixture' });
    await strip(container);
    expect(loadTimeline).toHaveBeenCalledWith(
      'fixture',
      '2026-11-06T12:00:00Z',
      '2026-11-20T12:00:00Z',
      'day',
      undefined,
      undefined,
    );
  });

  it('the sprint bars, kept inside the strip, the one going to now; the releases; a bar per day sized by its count', async () => {
    const { container } = render(TimelineStrip, { project: 'fixture' });
    await strip(container);
    const s1 = container.querySelector('[data-sprint="S1"]');
    expect(left(s1)).toBe(0);
    // To the 9th, 09:00: 2 days 21 hours of 14 days
    expect(width(s1)).toBeCloseTo(((2 * 24 + 21) / (14 * 24)) * 100, 3);
    const s2 = container.querySelector('[data-sprint="S2"]');
    expect(left(s2) + width(s2)).toBeCloseTo(100, 3);
    expect(s2?.getAttribute('title')).toMatch(/^Sprint Second: .+ – now$/);
    expect(container.querySelector('[data-release="1.0"]')?.getAttribute('title')).toMatch(/^Release 1\.0: made /);
    // What is planned from now on isn't drawn
    expect(container.querySelector('[data-sprint="S3"]')).toBeNull();
    expect(container.querySelector('[data-release="2.0"]')).toBeNull();
    const days = [...container.querySelectorAll<HTMLElement>('.tl-recent-count')];
    expect(days.map((d) => d.dataset.start)).toEqual(['2026-11-12T00:00:00Z', '2026-11-13T00:00:00Z']);
    // The busiest day fills it: 4 done on the 13th
    const heights = (d: HTMLElement) =>
      [d.querySelector<HTMLElement>('.tl-count-started')!, d.querySelector<HTMLElement>('.tl-count-done')!].map(
        (s) => s.style.height,
      );
    expect(heights(days[0])).toEqual(['50%', '25%']);
    expect(heights(days[1])).toEqual(['0%', '100%']);
    expect(width(days[0])).toBeCloseTo(100 / 14, 3);
  });

  it('one button, read as a sum of the two weeks, that opens the Timeline at them', async () => {
    const { container } = render(TimelineStrip, { project: 'fixture' });
    const button = await strip(container);
    expect(container.querySelectorAll('button')).toHaveLength(1);
    expect(button.getAttribute('aria-label')).toBe(
      'The last 14 days: 2 tasks started, 5 done, sprint Second, 1 release. Open the Timeline',
    );
    await fireEvent.click(button);
    expect(navigate).toHaveBeenCalledWith('/projects/fixture/timeline?from=2026-11-06T12:00Z&to=2026-11-20T12:00Z');
  });

  it('a quiet two weeks: nothing drawn, and says so', async () => {
    loadTimeline.mockResolvedValue(answer({ sprints: [], releases: [], tasks: [] }));
    const { container } = render(TimelineStrip, { project: 'fixture' });
    const button = await strip(container);
    expect(button.querySelectorAll('[data-sprint], [data-release], .tl-recent-count')).toHaveLength(0);
    expect(button.getAttribute('aria-label')).toBe('The last 14 days: 0 tasks started, 0 done. Open the Timeline');
  });

  it('asks again for another project', async () => {
    const { container, rerender } = render(TimelineStrip, { project: 'fixture' });
    await strip(container);
    await rerender({ project: 'other' });
    await waitFor(() =>
      expect(loadTimeline).toHaveBeenLastCalledWith(
        'other',
        expect.any(String),
        expect.any(String),
        'day',
        undefined,
        undefined,
      ),
    );
  });

  it('an error says the timeline couldn’t be read, with no strip', async () => {
    loadTimeline.mockRejectedValue(new Error('HTTP 500'));
    const { container } = render(TimelineStrip, { project: 'fixture' });
    await waitFor(() => expect(container.textContent).toContain('The timeline couldn’t be read: HTTP 500'));
    expect(container.querySelector('#overview-timeline')).toBeNull();
  });
});
