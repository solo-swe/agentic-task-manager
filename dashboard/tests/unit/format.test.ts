import { describe, expect, it } from 'vitest';
import {
  elapsedIn,
  formatAgo,
  formatAgoOrDate,
  formatElapsed,
  formatMinutes,
  formatMinutesRange,
  formatWhen,
} from '../../src/lib/format';

// ATM-911: how long, in its largest whole unit, rounded down, at each boundary
const MIN = 60;
const H = 3600;
const D = 86_400;
const BOUNDARIES: [number, string][] = [
  [0, 'just now'],
  [59, 'just now'],
  [MIN, '1 m'],
  [59 * MIN, '59 m'],
  [59 * MIN + 59, '59 m'],
  [60 * MIN, '1 h'],
  [61 * MIN, '1 h'],
  [26 * H + 13 * MIN, '1 d'],
  [23 * H + 59 * MIN, '23 h'],
  [24 * H, '1 d'],
  [47 * H, '1 d'],
  [48 * H, '2 d'],
  [30 * D, '30 d'],
  [400 * D, '400 d'],
];

describe('elapsedIn', () => {
  it('the largest whole unit, rounded down; nothing under a minute, nor for what is no time', () => {
    expect(elapsedIn(59)).toBeNull();
    expect(elapsedIn(-5 * MIN)).toBeNull();
    expect(elapsedIn(Number.NaN)).toBeNull();
    expect(elapsedIn(Number.POSITIVE_INFINITY)).toBeNull();
    expect(elapsedIn(MIN)).toEqual({ count: 1, unit: 'minute' });
    expect(elapsedIn(H - 1)).toEqual({ count: 59, unit: 'minute' });
    expect(elapsedIn(H)).toEqual({ count: 1, unit: 'hour' });
    expect(elapsedIn(D - 1)).toEqual({ count: 23, unit: 'hour' });
    expect(elapsedIn(D)).toEqual({ count: 1, unit: 'day' });
    expect(elapsedIn(400 * D)).toEqual({ count: 400, unit: 'day' });
  });
});

describe('formatElapsed', () => {
  it.each(BOUNDARIES)('%i s: %s', (seconds, text) => {
    expect(formatElapsed(seconds / 60)).toBe(text);
  });
});

describe('formatAgo', () => {
  const now = Date.parse('2026-05-01T12:00:00Z');
  it.each(BOUNDARIES)('%i s ago: %s', (seconds, text) => {
    expect(formatAgo(new Date(now - seconds * 1000).toISOString(), now)).toBe(
      text === 'just now' ? text : `${text} ago`,
    );
  });
  it('a time in the future, or none, is just now', () => {
    expect(formatAgo('2026-05-01T13:00:00Z', now)).toBe('just now');
    expect(formatAgo('soon', now)).toBe('just now');
  });
});

describe('formatAgoOrDate', () => {
  const now = Date.parse('2026-05-01T12:00:00Z');
  const before = (seconds: number) => new Date(now - seconds * 1000).toISOString();
  it.each([
    [30, 'just now'],
    [60, '1 min ago'],
    [3599, '59 min ago'],
    [3600, '1 h ago'],
    [3660, '1 h ago'],
    [86_399, '23 h ago'],
    [86_400, '1 d ago'],
    [86_400 * 30 - 1, '29 d ago'],
  ])('%i s ago: %s', (seconds, text) => {
    expect(formatAgoOrDate(before(seconds), now)).toBe(text);
  });

  it('its date after 30 days; the text as it is when it is no time', () => {
    expect(formatAgoOrDate('2026-03-01T10:00:00Z', now)).toBe('2026-03-01');
    expect(formatAgoOrDate('soon', now)).toBe('soon');
  });
});

describe('formatMinutes', () => {
  it('rounds to whole minutes and switches to hours', () => {
    expect(formatMinutes(0.2)).toBe('< 1 m');
    expect(formatMinutes(8.5)).toBe('9 m');
    expect(formatMinutes(59.4)).toBe('59 m');
    expect(formatMinutes(60)).toBe('1 h');
    expect(formatMinutes(70)).toBe('1 h 10 m');
    expect(formatMinutes(63)).toBe('1 h 3 m');
  });
});

describe('formatMinutesRange', () => {
  it('joins both ends, or collapses equal ones', () => {
    expect(formatMinutesRange(45, 63)).toBe('45 m – 1 h 3 m');
    expect(formatMinutesRange(8.2, 7.9)).toBe('8 m');
  });
});

describe('formatWhen', () => {
  const now = new Date(2026, 3, 6, 12, 0).getTime();

  it('shows only the time for today', () => {
    const ts = new Date(2026, 3, 6, 12, 51).getTime();
    expect(formatWhen(ts, now)).toBe(
      new Date(ts).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' }),
    );
  });

  it('adds the date for other days', () => {
    const ts = new Date(2026, 3, 1, 9, 30).getTime();
    const out = formatWhen(ts, now);
    expect(out).toContain(new Date(ts).toLocaleDateString(undefined, { month: 'short', day: 'numeric' }));
    expect(out).toContain(new Date(ts).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' }));
  });
});
