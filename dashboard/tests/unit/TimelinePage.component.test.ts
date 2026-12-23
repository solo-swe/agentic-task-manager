import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Timeline } from '$generated/api';
import { dashboard } from '../../src/lib/state.svelte';
import TimelinePage from '../../src/lib/timeline/TimelinePage.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

// A project's Timeline (lib/timeline/TimelinePage.svelte, ATM-817, docs/timeline-design.md §3): the client
// (api/timeline.ts) is a stub here, as are the address and the navigation; the clock is fixed

const NOW = Date.parse('2026-11-20T12:00:00Z');
const where = vi.hoisted(() => ({ address: '/projects/fixture/timeline' }));
const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', async (actual) => ({
  ...(await actual()),
  navigate,
  currentAddress: () => where.address,
}));
const loadTimeline = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/api/timeline', () => ({ loadTimeline }));

const NOVEMBER = '/projects/fixture/timeline?from=2026-11-01&to=2026-11-30';
const TIMELINE: Timeline = {
  from: '2026-11-01T00:00:00Z',
  to: '2026-11-30T23:59:00Z',
  bucket: null,
  sprints: [
    {
      id: 'S1',
      name: 'First',
      state: 'closed',
      start: '2026-11-02T09:00:00Z',
      end: '2026-11-09T09:00:00Z',
      due: '',
      release: '1.0',
    },
    {
      id: 'S2',
      name: 'Second',
      state: 'active',
      start: '2026-11-10T09:00:00Z',
      end: '2026-11-20T12:00:00Z',
      due: '',
      release: '',
    },
    {
      id: 'S3',
      name: 'Next',
      state: 'planned',
      start: '2026-11-25T00:00:00Z',
      end: '2026-11-28T00:00:00Z',
      due: '2026-11-28',
      release: '',
    },
  ],
  releases: [{ id: '1.0', name: '1.0', state: 'released', at: '2026-11-09T10:00:00Z', planned: false }],
  tasks: [
    { at: '2026-11-03T10:00:00Z', kind: 'started', key: 'T-001', name: 'Setup' },
    { at: '2026-11-04T10:00:00Z', kind: 'done', key: 'T-001', name: 'Setup' },
    { at: '2026-11-05T10:00:00Z', kind: 'done', key: 'ATM-9', name: 'Archived long ago' },
  ],
  reviews: [
    {
      reference: 'CR-1',
      title: 'Setup',
      status: 'approved',
      opened: '2026-11-04T10:00:00Z',
      decided: '2026-11-05T10:00:00Z',
      rounds: ['2026-11-04T10:00:00Z', '2026-11-05T09:00:00Z'],
    },
    {
      reference: 'CR-2',
      title: 'More',
      status: 'waiting',
      opened: '2026-11-04T12:00:00Z',
      decided: null,
      rounds: ['2026-11-04T12:00:00Z'],
    },
  ],
  inbox: [{ at: '2026-11-06T08:00:00Z', kind: 'added', id: 'IN-1', key: 'IN-1' }],
};
const answer = (timeline: Partial<Timeline>) => ({
  unchanged: false,
  timeline: { ...TIMELINE, ...timeline },
  validators: { etag: '"t1"' },
});

function at(address: string) {
  where.address = address;
  dashboard.address = address;
}

describe('TimelinePage', () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ['Date'], now: NOW });
    loadIntoDashboard(standard);
    dashboard.projectId = 'fixture';
    at(NOVEMBER);
    loadTimeline.mockReset();
    loadTimeline.mockResolvedValue(answer({}));
    navigate.mockClear();
  });
  afterEach(() => {
    dashboard.projectId = null;
    vi.useRealTimers();
  });

  const drawn = async (container: HTMLElement) =>
    waitFor(() => expect(container.querySelectorAll('[data-sprint]').length).toBeGreaterThan(0));
  /** The timers faked too, from here on (the clock stays where it is): the window is written to the address once it
   * has rested 400 ms, which `rests` runs at once instead of waiting it out */
  const fakeTimers = () => vi.useFakeTimers({ toFake: ['Date', 'setTimeout', 'clearTimeout'], now: Date.now() });
  const rests = () => vi.advanceTimersByTimeAsync(400);
  /** The window last written to the address, once it settled */
  const written = () => {
    const [address, options] = navigate.mock.lastCall as [string, { replace?: boolean } | undefined];
    const params = new URL(address, 'http://x').searchParams;
    return { from: Date.parse(params.get('from')!), to: Date.parse(params.get('to')!), replace: options?.replace };
  };

  it('asks for the window the address names and one more on each side, and its bucket: none for a month, weeks for a year', async () => {
    const { container, unmount } = render(TimelinePage);
    await drawn(container);
    // November, and its 30 days before and after, to the minute
    expect(loadTimeline).toHaveBeenCalledWith(
      'fixture',
      '2026-10-02T00:00:00Z',
      '2026-12-31T00:00:00Z',
      null,
      undefined,
      undefined,
    );
    expect(container.querySelector('#timeline-range')).toHaveTextContent(/Nov 1, 2026 – Nov 30, 2026/);
    unmount();
    at('/projects/fixture/timeline?range=year');
    loadTimeline.mockClear();
    render(TimelinePage);
    await waitFor(() => expect(loadTimeline).toHaveBeenCalled());
    const [, from, to, bucket] = loadTimeline.mock.calls[0] as [string, string, string, string];
    expect(bucket).toBe('week');
    expect(Date.parse(to) - Date.parse(from)).toBe(3 * 365 * 86_400_000);
  });

  it('a pan or a zoom within what it has asks for nothing; one past it, or much narrower, asks again', async () => {
    const { container } = render(TimelinePage);
    await drawn(container);
    const region = container.querySelector<HTMLElement>('.tl-lanes')!;
    expect(loadTimeline).toHaveBeenCalledTimes(1);
    // A fifth of the window back, written once it rests: still inside October 2 to December 31
    fakeTimers();
    await fireEvent.keyDown(region, { key: 'ArrowLeft' });
    await rests();
    expect(navigate).toHaveBeenCalled();
    at(navigate.mock.lastCall![0] as string);
    await vi.advanceTimersByTimeAsync(50);
    expect(loadTimeline).toHaveBeenCalledTimes(1);
    vi.useRealTimers();
    // Past it: asked again around the new window
    at('/projects/fixture/timeline?from=2026-08-01&to=2026-08-30');
    await waitFor(() => expect(loadTimeline).toHaveBeenCalledTimes(2));
    expect(loadTimeline.mock.lastCall![1]).toBe('2026-07-02T00:00:00Z');
    // Much narrower (a day of a month's answer): asked again, for that day and the ones around it
    at('/projects/fixture/timeline?from=2026-08-10&to=2026-08-10');
    await waitFor(() => expect(loadTimeline).toHaveBeenCalledTimes(3));
    expect(loadTimeline.mock.lastCall![1]).toBe('2026-08-09T00:00:00Z');
  });

  it('each event placed by CSS on its lane’s strip, as wide as the answer, moved against the window', async () => {
    const { container } = render(TimelinePage);
    await drawn(container);
    const strips = [...container.querySelectorAll<HTMLElement>('.tl-strip')];
    expect(strips).toHaveLength(5);
    // The answer (as the stub gives it): November 1 to 30, 23:59, a little less than the window's 30 days; at its
    // start, so not moved
    const strip = strips[0];
    expect(Number(strip.style.getPropertyValue('--cover'))).toBeCloseTo(719.98, 2);
    expect(parseFloat(strip.style.width)).toBeCloseTo((719.9833 / 719.9997) * 100, 2);
    expect(strip.style.transform).toBe('translateX(0%)');
    expect(container.querySelector<HTMLElement>('[data-sprint="S1"]')!.style.getPropertyValue('--t')).toBe('33.0000');
    expect(container.querySelector<HTMLElement>('[data-sprint="S1"]')!.style.getPropertyValue('--e')).toBe('201.0000');
    expect(container.querySelector<HTMLElement>('[data-key="T-001"]')!.style.getPropertyValue('--t')).toBe('58.0000');
  });

  it('a lane per kind, each event a button named by its hover text, in order', async () => {
    const { container } = render(TimelinePage);
    await drawn(container);
    const lanes = [...container.querySelectorAll<HTMLElement>('.tl-track')].map((l) => l.dataset.lane);
    expect(lanes).toEqual(['sprints', 'releases', 'tasks', 'reviews', 'inbox']);
    const sprint = (id: string) => container.querySelector<HTMLElement>(`[data-sprint="${id}"]`)!;
    expect(sprint('S1')).toHaveTextContent('First');
    expect(sprint('S1').getAttribute('aria-label')).toMatch(/^Sprint First: .+, release 1\.0$/);
    expect(sprint('S1').title).toBe(sprint('S1').getAttribute('aria-label'));
    expect(sprint('S2').getAttribute('aria-label')).toMatch(/ – now$/);
    expect(sprint('S3')).toHaveClass('planned');
    expect(container.querySelector('[data-release="1.0"]')?.getAttribute('aria-label')).toMatch(/^Release 1\.0: made/);
    expect(
      [...container.querySelectorAll<HTMLElement>('.tl-task')].map((t) => [t.dataset.key, t.dataset.kind]),
    ).toEqual([
      ['T-001', 'started'],
      ['T-001', 'done'],
      ['ATM-9', 'done'],
    ]);
    // Two reviews open at once: a row each; a tick per round
    const review = (ref: string) => container.querySelector<HTMLElement>(`[data-review="${ref}"]`)!;
    expect(review('CR-1').style.getPropertyValue('--row')).toBe('0');
    expect(review('CR-2').style.getPropertyValue('--row')).toBe('1');
    expect(review('CR-1').querySelectorAll('.tl-round')).toHaveLength(2);
    expect(container.querySelector('[data-item="IN-1"]')?.getAttribute('aria-label')).toMatch(/^IN-1 added /);
  });

  it('a name renders as text, never as markup', async () => {
    loadTimeline.mockResolvedValue(
      answer({ tasks: [{ at: '2026-11-03T10:00:00Z', kind: 'started', key: 'T-9', name: '<img src=x onerror=1>' }] }),
    );
    const { container } = render(TimelinePage);
    await drawn(container);
    expect(container.querySelector('img')).toBeNull();
    expect(container.querySelector('[data-key="T-9"]')?.getAttribute('aria-label')).toContain('<img src=x onerror=1>');
  });

  it('now: a labeled line across every lane, and the future dimmed (placed by --n)', async () => {
    const { container } = render(TimelinePage);
    await drawn(container);
    const lines = [...container.querySelectorAll<HTMLElement>('.tl-now')];
    // November 20, noon: 19.5 days into the answer
    expect(lines.map((l) => l.style.getPropertyValue('--n'))).toEqual(Array(5).fill('468.0000'));
    expect(container.querySelector<HTMLElement>('.tl-future')!.style.getPropertyValue('--n')).toBe('468.0000');
    expect(container.querySelectorAll('.tl-future')).toHaveLength(5);
    expect(container.querySelector('#timeline-now-label')).toHaveTextContent('now');
  });

  it('a window all in the past: no now label (its line and the dimming are past the window’s end)', async () => {
    at('/projects/fixture/timeline?from=2026-10-01&to=2026-10-31');
    loadTimeline.mockResolvedValue(
      answer({
        from: '2026-10-01T00:00:00Z',
        to: '2026-10-31T23:59:00Z',
        sprints: [{ ...TIMELINE.sprints[0], start: '2026-10-02T00:00:00Z', end: '2026-10-09T00:00:00Z' }],
      }),
    );
    const { container } = render(TimelinePage);
    await drawn(container);
    // Now is past the answer's end: its line and the dimming are past the strip's
    const strip = container.querySelector<HTMLElement>('.tl-strip')!;
    const now = Number(container.querySelector<HTMLElement>('.tl-now')!.style.getPropertyValue('--n'));
    expect(now).toBeGreaterThan(Number(strip.style.getPropertyValue('--cover')));
    expect(container.querySelector('#timeline-now-label')).toBeNull();
  });

  it('a line follows the pointer over the lanes, with its time; gone when it leaves', async () => {
    const { container } = render(TimelinePage);
    await drawn(container);
    const region = container.querySelector<HTMLElement>('.tl-lanes')!;
    await fireEvent.pointerMove(region, { clientX: 0 });
    expect(container.querySelector('#timeline-pointer')).not.toBeNull();
    expect(container.querySelector('#timeline-pointer')?.textContent).toMatch(/\d/);
    await fireEvent.pointerLeave(region);
    expect(container.querySelector('#timeline-pointer')).toBeNull();
  });

  it('events outside the window shown (asked for around it) are left out of Tab and screen readers', async () => {
    loadTimeline.mockResolvedValue(
      answer({ tasks: [{ at: '2026-12-05T10:00:00Z', kind: 'started', key: 'T-002', name: 'Later' }] }),
    );
    const { container } = render(TimelinePage);
    await drawn(container);
    const later = container.querySelector<HTMLElement>('[data-key="T-002"]')!;
    expect(later).toHaveAttribute('tabindex', '-1');
    expect(later).toHaveAttribute('aria-hidden', 'true');
    expect(container.querySelector('[data-sprint="S1"]')).toHaveAttribute('tabindex', '0');
  });

  it('a click opens what it is, in place', async () => {
    const show = vi.spyOn(dashboard, 'showDetail').mockImplementation(() => {});
    const { container } = render(TimelinePage);
    await drawn(container);
    await fireEvent.click(container.querySelector('[data-sprint="S1"]')!);
    expect(navigate).toHaveBeenLastCalledWith('/projects/fixture/kanban?sprint=S1');
    await fireEvent.click(container.querySelector('[data-release="1.0"]')!);
    expect(navigate).toHaveBeenLastCalledWith('/projects/fixture/kanban?sprint=S1');
    await fireEvent.click(container.querySelector('[data-review="CR-2"]')!);
    expect(navigate).toHaveBeenLastCalledWith('/projects/fixture/reviews/CR-2');
    await fireEvent.click(container.querySelector('[data-item="IN-1"]')!);
    expect(navigate).toHaveBeenLastCalledWith('/projects/fixture/inbox');
    // A task the page has: its details; one it doesn't (archived): the address names it, for the page to find
    await fireEvent.click(container.querySelector('[data-key="T-001"]')!);
    expect(show).toHaveBeenCalledWith('T-001');
    await fireEvent.click(container.querySelector('[data-key="ATM-9"]')!);
    expect(navigate.mock.lastCall?.[0]).toMatch(/[?&]task=ATM-9/);
    show.mockRestore();
  });

  it('a release without a sprint of its own opens Progress', async () => {
    loadTimeline.mockResolvedValue(answer({ sprints: [], releases: [{ ...TIMELINE.releases[0], name: '0.9' }] }));
    const { container } = render(TimelinePage);
    await waitFor(() => expect(container.querySelector('[data-release="0.9"]')).not.toBeNull());
    await fireEvent.click(container.querySelector('[data-release="0.9"]')!);
    expect(navigate).toHaveBeenLastCalledWith('/projects/fixture/progress');
  });

  it('a wide window: the tasks a bar per bucket, sized by their counts; a click opens the bucket', async () => {
    at('/projects/fixture/timeline?range=year');
    loadTimeline.mockResolvedValue(
      answer({
        bucket: 'week',
        tasks: [
          { start: '2026-11-02T00:00:00Z', started: 2, done: 2 },
          { start: '2026-11-09T00:00:00Z', started: 0, done: 1 },
        ],
      }),
    );
    const { container } = render(TimelinePage);
    await drawn(container);
    const bars = [...container.querySelectorAll<HTMLElement>('.tl-count')];
    expect(bars.map((b) => b.dataset.start)).toEqual(['2026-11-02T00:00:00Z', '2026-11-09T00:00:00Z']);
    expect(bars[0].style.getPropertyValue('--done')).toBe('0.5');
    expect(bars[1].style.getPropertyValue('--done')).toBe('0.25');
    expect(bars[0].getAttribute('aria-label')).toMatch(/^Week of Nov 2: 2 started, 2 done$/);
    expect(container.querySelector('.tl-task')).toBeNull();
    fakeTimers();
    await fireEvent.click(bars[0]);
    await rests();
    expect(written()).toEqual({
      from: Date.parse('2026-11-02T00:00:00Z'),
      to: Date.parse('2026-11-09T00:00:00Z'),
      replace: true,
    });
  });

  it('the presets: each its range in the address, a new entry for Back; the shown one pressed', async () => {
    at('/projects/fixture/timeline?range=quarter');
    const { container } = render(TimelinePage);
    await drawn(container);
    const preset = (name: string) => container.querySelector<HTMLElement>(`[data-range="${name}"]`)!;
    expect(preset('quarter')).toHaveAttribute('aria-pressed', 'true');
    expect(preset('month')).toHaveAttribute('aria-pressed', 'false');
    await fireEvent.click(preset('year'));
    expect(navigate).toHaveBeenLastCalledWith('/projects/fixture/timeline?range=year');
    await fireEvent.click(preset('month'));
    expect(navigate).toHaveBeenLastCalledWith('/projects/fixture/timeline');
  });

  it('the keys: ← → move a fifth of the window, + − zoom around its middle, Home back to now; written once settled', async () => {
    const { container } = render(TimelinePage);
    await drawn(container);
    const region = container.querySelector<HTMLElement>('.tl-lanes')!;
    const start = Date.parse('2026-11-01T00:00:00Z');
    const end = Date.parse('2026-11-30T23:59:59Z');
    const span = end - start;
    fakeTimers();
    await fireEvent.keyDown(region, { key: 'ArrowRight' });
    await rests();
    expect(written().replace).toBe(true);
    expect(written().from).toBeCloseTo(start + span / 5, -5);
    navigate.mockClear();
    await fireEvent.keyDown(region, { key: '+' });
    await rests();
    expect(written().to - written().from).toBeCloseTo(span / 1.5, -5);
    navigate.mockClear();
    await fireEvent.keyDown(region, { key: 'Home' });
    await rests();
    const home = written();
    expect((NOW - home.from) / (home.to - home.from)).toBeCloseTo(0.85, 2);
    // Another key does nothing, however long the window rests
    navigate.mockClear();
    await fireEvent.keyDown(region, { key: 'x' });
    await vi.advanceTimersByTimeAsync(500);
    expect(navigate).not.toHaveBeenCalled();
  });

  it('Ctrl + the wheel zooms; a sideways scroll pans', async () => {
    const { container } = render(TimelinePage);
    await drawn(container);
    const region = container.querySelector<HTMLElement>('.tl-lanes')!;
    const span = Date.parse('2026-11-30T23:59:59Z') - Date.parse('2026-11-01T00:00:00Z');
    fakeTimers();
    region.dispatchEvent(new WheelEvent('wheel', { deltaY: -100, ctrlKey: true, cancelable: true }));
    await rests();
    expect(written().to - written().from).toBeLessThan(span);
    navigate.mockClear();
    const plain = new WheelEvent('wheel', { deltaY: 100, cancelable: true });
    region.dispatchEvent(plain);
    expect(plain.defaultPrevented).toBe(false);
  });

  it('nothing in the window says so; a read that fails says why', async () => {
    loadTimeline.mockResolvedValue(answer({ sprints: [], releases: [], tasks: [], reviews: [], inbox: [] }));
    const { container, unmount } = render(TimelinePage);
    await waitFor(() =>
      expect(container.querySelector('#timeline-empty')).toHaveTextContent('Nothing happened in this window.'),
    );
    unmount();
    loadTimeline.mockRejectedValue(new Error('HTTP 500'));
    const failed = render(TimelinePage);
    await waitFor(() =>
      expect(failed.container.querySelector('[role="alert"]')).toHaveTextContent(
        'The timeline couldn’t be read: HTTP 500',
      ),
    );
  });
});
