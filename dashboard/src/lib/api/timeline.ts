// A project's timeline (docs/timeline-design.md §4, ATM-817): its events in a window, as atm gathers them (ATM-816),
// and All projects' (ATM-818), read as the other routes are (conditionally, by `ETag`). Anything unexpected in an
// answer is left out.
import type { AllTimeline, Bucket, Timeline, TimelineRelease, TimelineSprint } from '../project-timeline';
import { allTimelineUrl, browserFetch, fetchFile, timelineUrl, type Fetch, type Validators } from './http';

export type TimelineResult = { unchanged: true } | { unchanged: false; timeline: Timeline; validators: Validators };

const isText = (v: unknown): v is string => typeof v === 'string';
const isObject = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object';
const listOf = <T>(value: unknown, keep: (v: Record<string, unknown>) => boolean): T[] =>
  (Array.isArray(value) ? value : []).filter((v) => isObject(v) && keep(v)) as T[];
const sprintsOf = (value: unknown) => listOf<TimelineSprint>(value, (s) => isText(s.name) && isText(s.start));
const releasesOf = (value: unknown) => listOf<TimelineRelease>(value, (r) => isText(r.name) && isText(r.at));

/** The timeline of `project` from `from` to `to` (ISO times), task events per `bucket` when given */
export async function loadTimeline(
  project: string,
  from: string,
  to: string,
  bucket: Bucket | null,
  fetchFn: Fetch = browserFetch,
  since?: Validators,
): Promise<TimelineResult> {
  const file = await fetchFile(timelineUrl(project, from, to, bucket), fetchFn, since);
  if (file.unchanged) return file;
  const data = (isObject(file.data) ? file.data : {}) as Record<string, unknown>;
  const timeline: Timeline = {
    from: isText(data.from) ? data.from : from,
    to: isText(data.to) ? data.to : to,
    bucket: data.bucket === 'day' || data.bucket === 'week' ? data.bucket : null,
    sprints: sprintsOf(data.sprints),
    releases: releasesOf(data.releases),
    tasks: listOf(
      data.tasks,
      (t) =>
        (isText(t.at) && isText(t.key) && (t.kind === 'started' || t.kind === 'done')) ||
        (isText(t.start) && typeof t.started === 'number' && typeof t.done === 'number'),
    ),
    reviews: listOf(data.reviews, (r) => isText(r.reference) && isText(r.opened) && Array.isArray(r.rounds)),
    inbox: listOf(data.inbox, (i) => isText(i.at) && isText(i.id) && isText(i.kind)),
  };
  return { unchanged: false, timeline, validators: file.validators };
}

export type AllTimelineResult =
  { unchanged: true } | { unchanged: false; timeline: AllTimeline; validators: Validators };

/** All projects' timeline from `from` to `to` (ISO times): each project's sprints and releases (ATM-818) */
export async function loadAllTimeline(
  from: string,
  to: string,
  fetchFn: Fetch = browserFetch,
  since?: Validators,
): Promise<AllTimelineResult> {
  const file = await fetchFile(allTimelineUrl(from, to), fetchFn, since);
  if (file.unchanged) return file;
  return { unchanged: false, timeline: allTimelineOf(file.data, from, to), validators: file.validators };
}

/** A workspace's timeline as its route answers it (this server's, or a machine's, ATM-1041), asked from `from` to `to`:
 * a project without an ID and a name, a sprint or a release that isn't one, left out */
export function allTimelineOf(answer: unknown, from: string, to: string): AllTimeline {
  const data = (isObject(answer) ? answer : {}) as Record<string, unknown>;
  return {
    from: isText(data.from) ? data.from : from,
    to: isText(data.to) ? data.to : to,
    projects: listOf<Record<string, unknown>>(data.projects, (p) => isText(p.id) && isText(p.name)).map((p) => ({
      id: p.id as string,
      name: p.name as string,
      sprints: sprintsOf(p.sprints),
      releases: releasesOf(p.releases),
    })),
  };
}
