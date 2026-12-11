// Human-readable durations and times for estimates.

/** A duration, to the minute: "8 m", "1 h 10 m", "2 h"; "< 1 m" for very short durations. For work and forecasts
 * (agent time, time per task, a sprint's estimate), where the minutes are the information; how long something has
 * waited, or how long ago it was, is `formatElapsed`'s. */
export function formatMinutes(minutes: number): string {
  const total = Math.round(minutes);
  if (total < 1) return '< 1 m';
  const h = Math.floor(total / 60);
  const m = total % 60;
  if (h === 0) return `${m} m`;
  return m === 0 ? `${h} h` : `${h} h ${m} m`;
}

/** "50 m – 1 h 40 m", or a single value when both ends round to the same text. */
export function formatMinutesRange(low: number, high: number): string {
  const a = formatMinutes(low);
  const b = formatMinutes(high);
  return a === b ? a : `${a} – ${b}`;
}

/** The units an elapsed time is said in, each its size in seconds */
const UNIT_SECONDS = { minute: 60, hour: 3_600, day: 86_400 } as const;
export type ElapsedUnit = keyof typeof UNIT_SECONDS;

/**
 * An elapsed time in its largest whole unit, rounded down (ATM-911): minutes under an hour, hours under a day, days
 * from then on; null under a minute, or for what isn't a time. The one rule behind every "how long" a card, a list or a
 * review says, each in its own words.
 */
export function elapsedIn(seconds: number): { count: number; unit: ElapsedUnit } | null {
  if (!(seconds >= UNIT_SECONDS.minute) || !Number.isFinite(seconds)) return null;
  const unit: ElapsedUnit = seconds < UNIT_SECONDS.hour ? 'minute' : seconds < UNIT_SECONDS.day ? 'hour' : 'day';
  return { count: Math.floor(seconds / UNIT_SECONDS[unit]), unit };
}

const SHORT: Record<ElapsedUnit, string> = { minute: 'm', hour: 'h', day: 'd' };

/** How long something has waited, in its largest unit: "just now", "12 m", "5 h", "3 d" (a task's waiting line). */
export function formatElapsed(minutes: number): string {
  const elapsed = elapsedIn(minutes * 60);
  return elapsed ? `${elapsed.count} ${SHORT[elapsed.unit]}` : 'just now';
}

/** How long ago `iso` was, in its largest unit: "just now", "12 m ago", "5 h ago", "3 d ago" (a card's claim and
 * times, a project's last activity). */
export function formatAgo(iso: string, now: number): string {
  const text = formatElapsed((now - Date.parse(iso)) / 60_000);
  return text === 'just now' ? text : `${text} ago`;
}

/** How long ago `iso` was, in its largest unit: "just now", "5 min ago", "3 h ago", "12 d ago"; its date after 30
 * days, and the text as it is when it isn't a time (a list's "updated"). */
export function formatAgoOrDate(iso: string, now: number): string {
  const seconds = (now - Date.parse(iso)) / 1000;
  if (!Number.isFinite(seconds)) return iso;
  const elapsed = elapsedIn(seconds);
  if (!elapsed) return 'just now';
  if (elapsed.unit === 'day' && elapsed.count >= 30) return iso.slice(0, 10);
  return `${elapsed.count} ${elapsed.unit === 'minute' ? 'min' : SHORT[elapsed.unit]} ago`;
}

/** A moment in full, date and time, in the viewer's locale (a note's, a claim's, a merge's); "" without one. */
export function formatDateTime(iso: string | undefined | null): string {
  return iso ? new Date(iso).toLocaleString() : '';
}

const sameDay = (a: Date, b: Date) =>
  a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();

/** Clock time in the viewer's locale, with the date only when it isn't the same day as `now`. */
export function formatWhen(ts: number, now: number): string {
  const d = new Date(ts);
  const time = d.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' });
  return sameDay(d, new Date(now))
    ? time
    : `${d.toLocaleDateString(undefined, { month: 'short', day: 'numeric' })}, ${time}`;
}
