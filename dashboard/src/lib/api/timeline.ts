// A project's timeline (docs/timeline-design.md §4, ATM-817): its events in a window, as atm gathers them (ATM-816),
// and All projects' (ATM-818), read as the other routes are (conditionally, by `ETag`), typed by atm's own types
// (ATM-1200). A workspace's timeline may come from another machine's atm (ATM-1041), so what isn't one is left out
// of it.
import type { Bucket, ProjectsTimeline, ReleaseMark, SprintSpan, Timeline } from '$generated/api';
import { allTimelineUrl, browserFetch, fetchFile, timelineUrl, type Fetch, type Validators } from './http';

export type TimelineResult = { unchanged: true } | { unchanged: false; timeline: Timeline; validators: Validators };

const isText = (v: unknown): v is string => typeof v === 'string';
const isObject = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object';
const listOf = <T>(value: unknown, keep: (v: Record<string, unknown>) => boolean): T[] =>
  (Array.isArray(value) ? value : []).filter((v) => isObject(v) && keep(v)) as T[];
const sprintsOf = (value: unknown) => listOf<SprintSpan>(value, (s) => isText(s.name) && isText(s.start));
const releasesOf = (value: unknown) => listOf<ReleaseMark>(value, (r) => isText(r.name) && isText(r.at));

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
  return { unchanged: false, timeline: file.data as Timeline, validators: file.validators };
}

export type AllTimelineResult =
  { unchanged: true } | { unchanged: false; timeline: ProjectsTimeline; validators: Validators };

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
export function allTimelineOf(answer: unknown, from: string, to: string): ProjectsTimeline {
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
