import { describe, expect, it } from 'vitest';
import {
  bucketFor,
  burndownPath,
  inboxText,
  isTaskCount,
  keepingWindow,
  MIN_SPAN,
  packRows,
  panTimeline,
  presetWindow,
  RANGES,
  RECENT_DAYS,
  recentWindow,
  releaseText,
  shownNames,
  reviewText,
  sprintText,
  taskCountText,
  taskEventText,
  timelineTicks,
  timelineWindowOf,
  towardNow,
  windowText,
  withTimelineWindow,
  zoomTimeline,
  type TimelineReview,
  type TimelineSprint,
} from '../../src/lib/project-timeline';

const HOUR = 3_600_000;
const DAY = 24 * HOUR;
const NOW = Date.parse('2026-11-20T12:00:00Z');
const PAGE = '/projects/demo/timeline';

describe('presetWindow', () => {
  it.each(['week', 'month', 'quarter', 'year'] as const)('%s: its span, with now 85%% of the way across', (range) => {
    const w = presetWindow(range, NOW);
    expect(w.end - w.start).toBe(RANGES[range]);
    expect((NOW - w.start) / (w.end - w.start)).toBeCloseTo(0.85);
  });

  it('all: from the first task, now 85% across', () => {
    const first = NOW - 100 * DAY;
    const w = presetWindow('all', NOW, first);
    expect(w.start).toBeCloseTo(first);
    expect((NOW - w.start) / (w.end - w.start)).toBeCloseTo(0.85);
  });

  it('all: a year back without a first task, and at least a day back with one just made', () => {
    expect(presetWindow('all', NOW).start).toBeCloseTo(NOW - RANGES.year);
    expect(presetWindow('all', NOW, NOW - HOUR).start).toBeCloseTo(NOW - DAY);
  });
});

describe('timelineWindowOf', () => {
  it('a window of dates: from the first day’s start to the last one’s last second, in UTC', () => {
    expect(timelineWindowOf(`${PAGE}?from=2026-11-01&to=2026-11-30`, NOW)).toEqual({
      start: Date.parse('2026-11-01T00:00:00Z'),
      end: Date.parse('2026-11-30T23:59:59Z'),
      range: null,
    });
  });

  it('a window of times', () => {
    expect(timelineWindowOf(`${PAGE}?from=2026-11-01T09:30Z&to=2026-11-02T10:00Z`, NOW)).toEqual({
      start: Date.parse('2026-11-01T09:30:00Z'),
      end: Date.parse('2026-11-02T10:00:00Z'),
      range: null,
    });
  });

  it('a preset by its name', () => {
    expect(timelineWindowOf(`${PAGE}?range=year`, NOW)).toEqual({ ...presetWindow('year', NOW), range: 'year' });
    expect(timelineWindowOf(`${PAGE}?range=all`, NOW, NOW - 50 * DAY)).toEqual({
      ...presetWindow('all', NOW, NOW - 50 * DAY),
      range: 'all',
    });
  });

  it.each([
    ['nothing', ''],
    ['a range that isn’t one', '?range=decade'],
    ['a from without a to', '?from=2026-11-01'],
    ['a date that isn’t one', '?from=yesterday&to=2026-11-30'],
    ['a window that ends before it starts', '?from=2026-11-30&to=2026-11-01'],
    ['a number', '?from=1700000000&to=1800000000'],
  ])('%s: the last month', (_, query) => {
    expect(timelineWindowOf(`${PAGE}${query}`, NOW)).toEqual({ ...presetWindow('month', NOW), range: 'month' });
  });

  it('a window of the address wins over its range', () => {
    expect(timelineWindowOf(`${PAGE}?range=year&from=2026-11-01&to=2026-11-02`, NOW).range).toBeNull();
  });
});

describe('withTimelineWindow', () => {
  it('a preset by its name, the default without one, replacing a window', () => {
    expect(withTimelineWindow(`${PAGE}?from=2026-11-01&to=2026-11-02`, 'year')).toBe(`${PAGE}?range=year`);
    expect(withTimelineWindow(`${PAGE}?range=year`, 'month')).toBe(PAGE);
  });

  it('a window by its times, to the minute, replacing a preset', () => {
    const next = { start: Date.parse('2026-11-01T09:30:20Z'), end: Date.parse('2026-11-03T00:00:00Z') };
    expect(withTimelineWindow(`${PAGE}?range=year`, next)).toBe(`${PAGE}?from=2026-11-01T09:30Z&to=2026-11-03T00:00Z`);
  });

  it('keeps the rest of the address, and reads back as the same window', () => {
    const next = { start: Date.parse('2026-11-01T09:30:00Z'), end: Date.parse('2026-11-03T00:00:00Z') };
    const address = withTimelineWindow('/w/work/projects/demo/timeline?task=ATM-1', next);
    expect(address.startsWith('/w/work/projects/demo/timeline?')).toBe(true);
    expect(address).toContain('task=ATM-1');
    expect(timelineWindowOf(address, NOW)).toEqual({ ...next, range: null });
  });
});

describe('keepingWindow (ATM-818: All’s timeline opens a project’s at its window)', () => {
  it.each([
    ['a preset', '/timeline?range=year', `${PAGE}?range=year`],
    [
      'a window of times',
      '/timeline?from=2026-11-01T09:30Z&to=2026-11-03T00:00Z',
      `${PAGE}?from=2026-11-01T09:30Z&to=2026-11-03T00:00Z`,
    ],
    ['the default (none)', '/timeline', PAGE],
  ])('%s', (_, shown, expected) => {
    expect(keepingWindow(PAGE, shown)).toBe(expected);
  });

  it('replaces the window the address had, and keeps the rest of it', () => {
    expect(keepingWindow(`${PAGE}?range=week&task=ATM-1`, '/timeline?hide=p2')).toBe(`${PAGE}?task=ATM-1`);
    expect(keepingWindow(`${PAGE}?range=week`, '/timeline?range=all&hide=p2')).toBe(`${PAGE}?range=all`);
  });
});

describe('recentWindow (ATM-819: the Overview’s strip)', () => {
  it('the last two weeks to now, to the minute', () => {
    const now = Date.parse('2026-11-20T12:34:56.789Z');
    expect(recentWindow(now)).toEqual({
      start: Date.parse('2026-11-06T12:34:00Z'),
      end: Date.parse('2026-11-20T12:34:00Z'),
    });
    expect(RECENT_DAYS).toBe(14);
  });

  it('the same window within a minute', () => {
    expect(recentWindow(NOW + 59_000)).toEqual(recentWindow(NOW));
    expect(recentWindow(NOW + 60_000).end).toBe(NOW + 60_000);
  });
});

describe('burndownPath (ATM-818)', () => {
  const base = NOW - 10 * DAY;

  it('none without points', () => {
    expect(burndownPath([], base, 10)).toBe('');
  });

  it('one point: where it starts, in hours from the base across and the share of the top left down', () => {
    expect(burndownPath([{ t: base + 2 * HOUR, remaining: 5 }], base, 10)).toBe('M2.000 0.5000');
  });

  it('a step per point: each count held until the next', () => {
    const points = [
      { t: base, remaining: 10 },
      { t: base + DAY, remaining: 8 },
      { t: base + 2 * DAY, remaining: 0 },
    ];
    expect(burndownPath(points, base, 10)).toBe('M0.000 0.0000 H24.000 V0.2000 H48.000 V1.0000');
  });

  it('a top of none counts as one, so nothing divides by zero', () => {
    expect(burndownPath([{ t: base, remaining: 0 }], base, 0)).toBe('M0.000 1.0000');
  });
});

describe('bucketFor', () => {
  it.each([
    [7 * DAY, null],
    [45 * DAY, null],
    [46 * DAY, 'day'],
    [200 * DAY, 'day'],
    [201 * DAY, 'week'],
    [3650 * DAY, 'week'],
  ])('a window of %d ms: %s', (span, bucket) => {
    expect(bucketFor(span)).toBe(bucket);
  });
});

describe('zoom, pan and Home', () => {
  const w = { start: NOW - 10 * DAY, end: NOW + 10 * DAY };

  it('zooms in around its anchor, keeping the time there in place', () => {
    expect(zoomTimeline(w, 2, 0.5, NOW)).toEqual({ start: NOW - 5 * DAY, end: NOW + 5 * DAY });
    const z = zoomTimeline(w, 2, 0, NOW);
    expect(z.start).toBe(w.start);
    expect(z.end - z.start).toBe(10 * DAY);
  });

  it('zooms out', () => {
    expect(zoomTimeline(w, 0.5, 0.5, NOW)).toEqual({ start: NOW - 20 * DAY, end: NOW + 20 * DAY });
  });

  it('stops at an hour', () => {
    const narrow = { start: NOW, end: NOW + 1.2 * HOUR };
    expect(zoomTimeline(narrow, 2, 0.5, NOW)).toBe(narrow);
    expect(zoomTimeline(narrow, 1.2, 0.5, NOW).end - zoomTimeline(narrow, 1.2, 0.5, NOW).start).toBeCloseTo(MIN_SPAN);
  });

  it('pans either way, keeping its span', () => {
    expect(panTimeline(w, -DAY, NOW)).toEqual({ start: w.start - DAY, end: w.end - DAY });
    expect(panTimeline(w, 3 * DAY, NOW)).toEqual({ start: w.start + 3 * DAY, end: w.end + 3 * DAY });
  });

  it('Home: its span, with now where a preset puts it', () => {
    const far = { start: NOW - 400 * DAY, end: NOW - 370 * DAY };
    const home = towardNow(far, NOW);
    expect(home.end - home.start).toBe(30 * DAY);
    expect((NOW - home.start) / (home.end - home.start)).toBeCloseTo(0.85);
  });
});

describe('packRows', () => {
  const span = (s: [number, number]) => s;

  it('one row while none overlaps, in order of start', () => {
    expect(
      packRows<[number, number]>(
        [
          [5, 8],
          [0, 5],
        ],
        span,
      ),
    ).toEqual([
      { item: [0, 5], row: 0 },
      { item: [5, 8], row: 0 },
    ]);
  });

  it('an overlapping one in the first row it fits in', () => {
    const rows = packRows<[number, number]>(
      [
        [0, 10],
        [2, 4],
        [5, 12],
        [11, 13],
      ],
      span,
    ).map((r) => r.row);
    expect(rows).toEqual([0, 1, 1, 0]);
  });

  it('what doesn’t fit in `max` rows goes in the last one', () => {
    const rows = packRows<[number, number]>(
      [
        [0, 10],
        [1, 10],
        [2, 10],
      ],
      span,
      2,
    ).map((r) => r.row);
    expect(rows).toEqual([0, 1, 1]);
  });

  it('none', () => {
    expect(packRows([], span)).toEqual([]);
  });
});

describe('shownNames (CR-222: close releases drew their names over each other)', () => {
  // A window of 100 hours over 1000 px: a name needs 64 px, 6.4 hours
  const span = 100 * HOUR;

  it('in time order, each name at least its room after the last one drawn', () => {
    const times = [0, 3, 7, 8, 20].map((h) => h * HOUR);
    expect([...shownNames(times, span, 1000)].sort()).toEqual([0, 2, 4]);
  });

  it('whatever their order in the list', () => {
    expect([...shownNames([20 * HOUR, 0, 3 * HOUR], span, 1000)].sort()).toEqual([0, 1]);
  });

  it('zoomed in, all of them; every one while the width isn’t known; none of none', () => {
    const times = [0, 3, 7].map((h) => h * HOUR);
    expect(shownNames(times, 10 * HOUR, 1000).size).toBe(3);
    expect(shownNames(times, span, 0).size).toBe(3);
    expect(shownNames([], span, 1000).size).toBe(0);
  });
});

describe('timelineTicks', () => {
  it('a month: dates, no more than eight', () => {
    const ticks = timelineTicks(NOW - 30 * DAY, NOW);
    expect(ticks.length).toBeGreaterThan(1);
    expect(ticks.length).toBeLessThanOrEqual(8);
    expect(ticks.every((t) => t.t >= NOW - 30 * DAY && t.t <= NOW)).toBe(true);
  });

  it('a year: months, each the first of one, a January named by its year', () => {
    const ticks = timelineTicks(Date.parse('2026-01-15T00:00:00'), Date.parse('2027-01-15T00:00:00'));
    expect(ticks.length).toBeGreaterThan(3);
    expect(ticks.length).toBeLessThanOrEqual(8);
    expect(ticks.every((t) => new Date(t.t).getDate() === 1)).toBe(true);
    expect(ticks.find((t) => new Date(t.t).getMonth() === 0)?.label).toBe('2027');
  });

  it('ten years: years', () => {
    const ticks = timelineTicks(Date.parse('2016-06-01T00:00:00'), Date.parse('2026-06-01T00:00:00'));
    expect(ticks.length).toBeLessThanOrEqual(8);
    expect(ticks.every((t) => /^\d{4}$/.test(t.label))).toBe(true);
  });
});

describe('the events’ text', () => {
  const sprint: TimelineSprint = {
    id: 'S1',
    name: 'First',
    state: 'closed',
    start: '2026-11-02T09:00:00Z',
    end: '2026-11-09T09:00:00Z',
    due: '',
    release: '1.0',
  };

  it('a sprint: its name, dates and release; one going runs to now; a planned one to its due date', () => {
    expect(sprintText(sprint, NOW)).toMatch(/^Sprint First: .+ – .+, release 1\.0$/);
    expect(sprintText({ ...sprint, state: 'active', end: '2026-11-20T12:00:00Z' }, NOW)).toMatch(/ – now/);
    expect(sprintText({ ...sprint, state: 'planned', due: '2026-12-10', release: '' }, NOW)).toMatch(
      /^Sprint First: planned, .+ – 2026-12-10$/,
    );
  });

  it('a release, made or planned', () => {
    const release = { id: '1.0', name: '1.0', state: 'released', at: '2026-11-09T10:00:00Z', planned: false };
    expect(releaseText(release, NOW)).toMatch(/^Release 1\.0: made /);
    expect(releaseText({ ...release, planned: true }, NOW)).toMatch(/^Release 1\.0: planned for /);
  });

  it('a task’s event, and a bucket’s counts', () => {
    expect(taskEventText({ at: '2026-11-03T10:00:00Z', kind: 'done', key: 'T-2', name: 'In it' }, NOW)).toMatch(
      /^T-2 In it: done /,
    );
    const count = { start: '2026-11-02T00:00:00Z', started: 2, done: 1 };
    expect(isTaskCount(count)).toBe(true);
    expect(taskCountText(count, 'week')).toMatch(/^Week of .+: 2 started, 1 done$/);
    expect(taskCountText(count, 'day')).toMatch(/^Nov 2: 2 started, 1 done$/);
  });

  it('a review: decided, or where it stands, with its rounds', () => {
    const review: TimelineReview = {
      reference: 'CR-7',
      title: 'Timeline',
      status: 'approved',
      opened: '2026-11-03T10:00:00Z',
      decided: '2026-11-04T10:00:00Z',
      rounds: ['2026-11-03T10:00:00Z', '2026-11-04T09:00:00Z'],
    };
    expect(reviewText(review, NOW)).toMatch(/^CR-7 Timeline: opened .+, approved .+, 2 rounds$/);
    expect(reviewText({ ...review, status: 'changes_requested', decided: null, rounds: ['x'] }, NOW)).toMatch(
      /, changes requested, 1 round$/,
    );
  });

  it('the window’s dates, in UTC as the address names them', () => {
    expect(windowText({ start: Date.parse('2026-11-01T00:00:00Z'), end: Date.parse('2026-11-30T23:59:59Z') })).toBe(
      'Nov 1, 2026 – Nov 30, 2026',
    );
  });

  it('an inbox item', () => {
    expect(inboxText({ at: '2026-11-06T08:00:00Z', kind: 'added', id: 'IN-1' }, NOW)).toMatch(/^IN-1 added /);
    // By its name, with its project's key, when atm gives one (ATM-831)
    expect(inboxText({ at: '2026-11-06T08:00:00Z', kind: 'added', id: 'IN-1', key: 'ATM-IN-1' }, NOW)).toMatch(
      /^ATM-IN-1 added /,
    );
  });
});
