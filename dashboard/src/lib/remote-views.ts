// The views across projects with the workspace's remote ones (docs/remote-projects-design.md §5.4, ATM-1041): what this
// server answers for all its projects at once (the search, All projects' timeline) covers only its own, so each
// machine's workspace the page's remote projects are in is asked the same, through its connection, and its answer
// kept for the projects listed here, under their page IDs. A machine that doesn't answer adds nothing.
import { askMachine } from './api/remote';
import { idSegment } from './api/id-segment';
import { allTimelineOf, loadAllTimeline, type AllTimelineResult } from './api/timeline';
import type { Fetch, Validators } from './api/http';
import { searchProjects, type ProjectEntry } from './load';
import type { AllTimeline } from './project-timeline';
import { homeOf, onMachine } from './remote-projects';

/** A machine's workspace that page projects are in: each of them by its ID there, to its page ID */
export interface RemoteWorkspace {
  machine: string;
  machineName: string;
  workspace: string;
  pages: Map<string, string>;
}

/** The machines' workspaces of the remote projects among `projects`, in the order their projects come */
export function remoteWorkspaces(projects: readonly ProjectEntry[]): RemoteWorkspace[] {
  const places = new Map<string, RemoteWorkspace>();
  for (const project of projects) {
    const home = homeOf(project);
    if (!home) continue;
    const key = `${home.machine} ${home.workspace}`;
    const place = places.get(key) ?? {
      machine: home.machine,
      machineName: home.machineName,
      workspace: home.workspace,
      pages: new Map<string, string>(),
    };
    place.pages.set(home.project, project.id);
    places.set(key, place);
  }
  return [...places.values()];
}

/** A workspace's search answer there (`{<project>: [<task ID>…]}`), for the projects listed here, by page ID */
export function remoteMatches(place: RemoteWorkspace, answer: unknown): Map<string, Set<string>> {
  const found = new Map<string, Set<string>>();
  if (!answer || typeof answer !== 'object' || Array.isArray(answer)) return found;
  for (const [project, ids] of Object.entries(answer)) {
    const page = place.pages.get(project);
    if (page && Array.isArray(ids)) found.set(page, new Set(ids.filter((id): id is string => typeof id === 'string')));
  }
  return found;
}

/** A workspace's timeline there, from `from` to `to`: the lanes of the projects listed here, by page ID, each named
 * with its machine */
export function remoteLanes(
  place: RemoteWorkspace,
  answer: unknown,
  from: string,
  to: string,
): AllTimeline['projects'] {
  return allTimelineOf(answer, from, to).projects.flatMap((p) => {
    const page = place.pages.get(p.id);
    return page ? [{ ...p, id: page, name: onMachine(p.name, place.machineName) }] : [];
  });
}

const route = (place: RemoteWorkspace, what: string, query: URLSearchParams) =>
  `api/v2/workspaces/${idSegment(place.workspace)}/${what}?${query}`;

/** The tasks matching `query` in every project of the workspace (this server's search) and in its remote ones on
 * `places` (each machine's): their IDs per page project. This server's failing throws, as before; a machine's adds
 * nothing */
export async function searchWorkspace(
  query: string,
  places: readonly RemoteWorkspace[],
  fetchFn?: Fetch,
): Promise<Map<string, Set<string>>> {
  const [local, ...remote] = await Promise.all([
    searchProjects(query, fetchFn),
    ...places.map(async (place) =>
      remoteMatches(place, await askMachine(place.machine, route(place, 'search', new URLSearchParams({ q: query })))),
    ),
  ]);
  for (const found of remote) for (const [page, ids] of found) local.set(page, ids);
  return local;
}

/** All projects' timeline from `from` to `to`: this server's, asked with `since` (its tag), and with remote projects
 * on `places` each machine's lanes for them, asked every time (their answers have no one tag) */
export async function loadWorkspaceTimeline(
  from: string,
  to: string,
  places: readonly RemoteWorkspace[],
  since?: Validators,
  fetchFn?: Fetch,
): Promise<AllTimelineResult> {
  if (!places.length) return loadAllTimeline(from, to, fetchFn, since);
  const query = new URLSearchParams({ from, to });
  const [local, ...lanes] = await Promise.all([
    loadAllTimeline(from, to, fetchFn),
    ...places.map(async (place) =>
      remoteLanes(place, await askMachine(place.machine, route(place, 'timeline', query)), from, to),
    ),
  ]);
  if (local.unchanged) return local;
  return {
    unchanged: false,
    timeline: { ...local.timeline, projects: [...local.timeline.projects, ...lanes.flat()] },
    validators: local.validators,
  };
}
