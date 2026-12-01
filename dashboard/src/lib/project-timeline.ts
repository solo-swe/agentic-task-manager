// A project's timeline (docs/timeline-design.md §2–§3, ATM-817): what atm answers for a window (ATM-816), the window
// itself (in the address, from a preset or zoomed and panned), the bucket its zoom asks for, and how the lanes lay it
// out: overlapping bars in rows, the axis's ticks, each event's text for its hover and for a screen reader.
import { addressParams, formatAddress } from './address';
import { timeTickLabel, timeTicks } from './chart';
import { formatWhen } from './format';
import { panWindow, zoomWindow, type TimeWindow } from './time-window';

const HOUR = 3_600_000;
const DAY = 24 * HOUR;

/** A sprint the window overlaps: from its start to its close (to now while it runs); a planned one only with dates */
export interface TimelineSprint {
  id: string;
  name: string;
  state: string;
  start: string;
  end: string | null;
  due: string;
  release: string;
}

/** A release made in the window, or planned in it (its target) */
export interface TimelineRelease {
  id: string;
  name: string;
  state: string;
  at: string;
  planned: boolean;
}

/** A task started or done in the window */
export interface TimelineTaskEvent {
  at: string;
  kind: 'started' | 'done';
  key: string;
  name: string;
}

/** The tasks started and done in one bucket (a day or a week from `start`) */
export interface TimelineTaskCount {
  start: string;
  started: number;
  done: number;
}

/** A review open at some time in the window, its rounds in it, and its decision */
export interface TimelineReview {
  reference: string;
  title: string;
  status: string;
  opened: string;
  decided: string | null;
  rounds: string[];
}

/** An inbox item added, injected or discarded in the window */
export interface TimelineInboxEvent {
  at: string;
  kind: string;
  id: string;
  /** Its name, with its project's key (`ATM-IN-3`, ATM-831) */
  key?: string;
}

export type Bucket = 'day' | 'week';

/** A project's timeline for a window, as its route answers it */
export interface Timeline {
  from: string;
  to: string;
  bucket: Bucket | null;
  sprints: TimelineSprint[];
  releases: TimelineRelease[];
  /** Each event without a bucket; the counts per bucket with one */
  tasks: (TimelineTaskEvent | TimelineTaskCount)[];
  reviews: TimelineReview[];
  inbox: TimelineInboxEvent[];
}

export const isTaskCount = (t: TimelineTaskEvent | TimelineTaskCount): t is TimelineTaskCount => 'start' in t;

/** A project on All projects' timeline (ATM-818): its sprints and releases only; `name` its key, else its name */
export interface ProjectTimeline {
  id: string;
  name: string;
  sprints: TimelineSprint[];
  releases: TimelineRelease[];
}

/** All projects' timeline for a window, as its route answers it */
export interface AllTimeline {
  from: string;
  to: string;
  projects: ProjectTimeline[];
}

/** What a timeline's lanes are drawn with (lib/timeline/TimelineFrame.svelte): the answer, the window, and where an
 * event goes */
export interface TimelineView<T> {
  /** atm's answer, none until it comes */
  data: T | null;
  now: number;
  /** The window's length, in ms */
  span: number;
  /** A lane's width, in px */
  trackPx: number;
  /** A time's place on a strip: hours from the answer's start (`--t`, `--e`) */
  hours: (t: number) => string;
  /** Whether a span (or a moment) is in the window once it rests */
  shown: (start: number, end?: number) => boolean;
  /** Show another window */
  moveTo: (w: TimeWindow) => void;
}

/**
 * The open tasks' line on a strip (ATM-818): an SVG path, across in hours from the answer's start, down as the share
 * of `top` left (0 at the top), a step per point (each count held until the next); empty without points. `points`
 * are in time order, each a count at its time (a day's end).
 */
export function burndownPath(points: readonly { t: number; remaining: number }[], base: number, top: number): string {
  const x = (t: number) => ((t - base) / HOUR).toFixed(3);
  const y = (n: number) => (1 - n / Math.max(1, top)).toFixed(4);
  return points.map((p, i) => (i ? `H${x(p.t)} V${y(p.remaining)}` : `M${x(p.t)} ${y(p.remaining)}`)).join(' ');
}

/** The presets, by the span each shows */
export const RANGES = { week: 7 * DAY, month: 30 * DAY, quarter: 91 * DAY, year: 365 * DAY } as const;
export type RangeName = keyof typeof RANGES | 'all';
export const RANGE_NAMES: readonly RangeName[] = ['week', 'month', 'quarter', 'year', 'all'];
export const RANGE_LABELS: Record<RangeName, string> = {
  week: 'Week',
  month: 'Month',
  quarter: 'Quarter',
  year: 'Year',
  all: 'All',
};
/** A window opens on the last month */
export const DEFAULT_RANGE: RangeName = 'month';
/** How much of a preset's window is ahead of now: the planned sprints, dimmed */
const AHEAD = 0.15;
/** The narrowest and widest windows a zoom reaches */
export const MIN_SPAN = HOUR;
export const MAX_SPAN = 20 * 365 * DAY;

const isRange = (value: string | null): value is RangeName => RANGE_NAMES.includes(value as RangeName);

/** The window shown: its start and end, and the preset it is, if it is one */
export interface TimelineWindow extends TimeWindow {
  range: RangeName | null;
}

/** Preset `range`'s window as of `now`: its span with now near its right end. All runs from `earliest` (the project's
 * first task), a year back without one */
export function presetWindow(range: RangeName, now: number, earliest: number | null = null): TimeWindow {
  const span =
    range === 'all'
      ? Math.max(now - Math.min(earliest ?? now - RANGES.year, now - DAY), DAY) / (1 - AHEAD)
      : RANGES[range];
  const start = now - span * (1 - AHEAD);
  return { start, end: start + span };
}

/** A time the address gives: a date (its day's start, or with `endOfDay` its last second, in UTC, as atm reads it) or a
 * time; null when it is neither */
function timeOf(text: string | null, endOfDay = false): number | null {
  if (!text) return null;
  if (/^\d{4}-\d{2}-\d{2}$/.test(text)) {
    const day = Date.parse(`${text}T00:00:00Z`);
    return Number.isNaN(day) ? null : day + (endOfDay ? DAY - 1000 : 0);
  }
  if (!/^\d{4}-\d{2}-\d{2}T/.test(text)) return null;
  const at = Date.parse(text);
  return Number.isNaN(at) ? null : at;
}

/** The window `address` names: `?from=&to=` (dates or times) when both are and it starts before it ends, else
 * `?range=` (a preset), else the last month */
export function timelineWindowOf(address: string, now: number, earliest: number | null = null): TimelineWindow {
  const params = addressParams(address);
  const from = timeOf(params.get('from'));
  const to = timeOf(params.get('to'), true);
  if (from !== null && to !== null && from < to) return { start: from, end: to, range: null };
  const named = params.get('range');
  const range = isRange(named) ? named : DEFAULT_RANGE;
  return { ...presetWindow(range, now, earliest), range };
}

/** A time to the minute, as the address writes it: `2026-11-01T09:30Z` */
const minute = (t: number) => new Date(Math.round(t / 60_000) * 60_000).toISOString().replace(/:00\.000Z$/, 'Z');

/** `address` showing `next`: a preset by its name (none for the default), a window by its times to the minute */
export function withTimelineWindow(address: string, next: RangeName | TimeWindow): string {
  const params = addressParams(address);
  for (const key of ['from', 'to', 'range']) params.delete(key);
  if (typeof next === 'string') {
    if (next !== DEFAULT_RANGE) params.set('range', next);
  } else {
    params.set('from', minute(next.start));
    params.set('to', minute(next.end));
  }
  return formatAddress(params);
}

/** How far back the Overview's strip looks (docs/timeline-design.md §5, ATM-819) */
export const RECENT_DAYS = 14;

/** The Overview's strip's window: the last two weeks, to now (to the minute, so it is one request a minute) */
export function recentWindow(now: number): TimeWindow {
  const end = Math.floor(now / 60_000) * 60_000;
  return { start: end - RECENT_DAYS * DAY, end };
}

/** `address` showing the window `shown` shows (its preset or its times, as written): a link from one timeline to
 * another (All's to a project's, ATM-818) keeps the window */
export function keepingWindow(address: string, shown: string): string {
  const source = addressParams(shown);
  const params = addressParams(address);
  for (const key of ['from', 'to', 'range']) {
    params.delete(key);
    const value = source.get(key);
    if (value) params.set(key, value);
  }
  return formatAddress(params);
}

/** The bucket a window of `span` asks for: none to a month and a half (each event a dot), days to half a year, weeks
 * past it */
export function bucketFor(span: number): Bucket | null {
  if (span <= 45 * DAY) return null;
  return span <= 200 * DAY ? 'day' : 'week';
}

/** What a zoom or a pan can reach */
const boundsAround = (now: number): TimeWindow => ({ start: now - MAX_SPAN, end: now + MAX_SPAN / 4 });

/** `w` zoomed by `factor` (> 1 zooms in) around `anchor` (0 its left edge, 1 its right), no narrower than an hour */
export function zoomTimeline(w: TimeWindow, factor: number, anchor: number, now: number): TimeWindow {
  if ((w.end - w.start) / factor < MIN_SPAN) return w;
  return zoomWindow(w, boundsAround(now), factor, anchor);
}

/** `w` moved by `delta` milliseconds */
export function panTimeline(w: TimeWindow, delta: number, now: number): TimeWindow {
  return panWindow(w, boundsAround(now), delta);
}

/** `w`'s span, with now where a preset puts it (Home) */
export function towardNow(w: TimeWindow, now: number): TimeWindow {
  const span = w.end - w.start;
  const start = now - span * (1 - AHEAD);
  return { start, end: start + span };
}

/** Items laid out in rows so none overlaps another in its row (the first row it fits in), at most `max` rows: what
 * doesn't fit goes in the last one */
export function packRows<T>(
  items: readonly T[],
  spanOf: (item: T) => [number, number],
  max = 4,
): { item: T; row: number }[] {
  const ends: number[] = [];
  return [...items]
    .sort((a, b) => spanOf(a)[0] - spanOf(b)[0])
    .map((item) => {
      const [start, end] = spanOf(item);
      let row = ends.findIndex((last) => last <= start);
      if (row < 0) row = ends.length < max ? ends.length : max - 1;
      ends[row] = Math.max(ends[row] ?? end, end);
      return { item, row };
    });
}

/** The room a release's name needs beside the one before it, in pixels */
export const NAME_ROOM = 64;

/** Which of the moments `times` get their name drawn, by index, so no two overlap: in time order, each name at least
 * `NAME_ROOM` pixels after the last one drawn, at `px` pixels for a window of `span`; every one with no width known */
export function shownNames(times: readonly number[], span: number, px: number): Set<number> {
  const order = times.map((t, i) => [t, i] as const).sort((a, b) => a[0] - b[0]);
  if (px <= 0 || span <= 0) return new Set(order.map(([, i]) => i));
  const room = (NAME_ROOM / px) * span;
  const named = new Set<number>();
  let last = -Infinity;
  for (const [t, i] of order) {
    if (t - last < room) continue;
    named.add(i);
    last = t;
  }
  return named;
}

/** The axis's ticks for a window: dates (or times) to about four months, months past that */
export function timelineTicks(start: number, end: number): { t: number; label: string }[] {
  if (end - start <= 120 * DAY) {
    const { step, ticks } = timeTicks(start, end, 8);
    return ticks.map((t) => ({ t, label: timeTickLabel(t, step) }));
  }
  const months = (end - start) / (30 * DAY);
  const step = [1, 2, 3, 6, 12, 24, 60].find((s) => months / s <= 8) ?? 120;
  const at = new Date(start);
  at.setDate(1);
  at.setHours(0, 0, 0, 0);
  at.setMonth(at.getMonth() + 1);
  while (at.getMonth() % Math.min(step, 12) !== 0) at.setMonth(at.getMonth() + 1);
  while (step > 12 && at.getFullYear() % (step / 12) !== 0) at.setFullYear(at.getFullYear() + 1);
  const ticks: { t: number; label: string }[] = [];
  for (; at.getTime() <= end; at.setMonth(at.getMonth() + step)) {
    const label =
      at.getMonth() === 0 || step >= 12
        ? String(at.getFullYear())
        : at.toLocaleDateString(undefined, { month: 'short' });
    ticks.push({ t: at.getTime(), label });
  }
  return ticks;
}

const when = (iso: string, now: number) => formatWhen(Date.parse(iso), now);

/** A sprint's hover text: its name, dates and state */
export function sprintText(s: TimelineSprint, now: number): string {
  const planned = s.state === 'planned';
  const until = planned ? s.due || when(s.start, now) : s.end && s.state !== 'active' ? when(s.end, now) : 'now';
  return `Sprint ${s.name}: ${planned ? 'planned, ' : ''}${when(s.start, now)} – ${until}${
    s.release ? `, release ${s.release}` : ''
  }`;
}

export function releaseText(r: TimelineRelease, now: number): string {
  return `Release ${r.name}: ${r.planned ? 'planned for' : 'made'} ${when(r.at, now)}`;
}

export function taskEventText(e: TimelineTaskEvent, now: number): string {
  return `${e.key} ${e.name}: ${e.kind === 'done' ? 'done' : 'started'} ${when(e.at, now)}`;
}

/** A bucket's counts: its day (or week) as atm counts them, in UTC */
export function taskCountText(c: TimelineTaskCount, bucket: Bucket): string {
  const day = new Date(Date.parse(c.start)).toLocaleDateString(undefined, {
    month: 'short',
    day: 'numeric',
    timeZone: 'UTC',
  });
  return `${bucket === 'week' ? `Week of ${day}` : day}: ${c.started} started, ${c.done} done`;
}

export function reviewText(r: TimelineReview, now: number): string {
  const state = r.decided ? `, ${r.status} ${when(r.decided, now)}` : `, ${r.status.replace(/_/g, ' ')}`;
  const rounds = r.rounds.length ? `, ${r.rounds.length} round${r.rounds.length === 1 ? '' : 's'}` : '';
  return `${r.reference} ${r.title}: opened ${when(r.opened, now)}${state}${rounds}`;
}

export function inboxText(i: TimelineInboxEvent, now: number): string {
  return `${i.key ?? i.id} ${i.kind} ${when(i.at, now)}`;
}

/** The window's dates, as its header names them: in UTC, as the address and atm count days */
export function windowText(w: TimeWindow): string {
  const day = (t: number) =>
    new Date(t).toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric', timeZone: 'UTC' });
  return `${day(w.start)} – ${day(w.end)}`;
}
