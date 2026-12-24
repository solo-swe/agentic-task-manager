// The project's plan (ATM-1256): its sprints and releases with their figures, from routes of their own rather than with
// every page of tasks. The page asks for them once per data version: with the project's load, when its task data
// changed.
import type { ReleaseViews, SprintViews } from '$generated/api';
import { browserFetch, releasesUrl, sprintsUrl, type Fetch } from './api/http';
import type { Release } from './releases';
import { fromServedSprints, type SprintModel } from './sprints';

export interface ProjectPlan {
  sprints: SprintModel;
  releases: Release[];
}

async function answerOf<T>(url: string, fetchFn: Fetch): Promise<T> {
  const resp = await fetchFn(url, { cache: 'no-store' });
  if (!resp.ok) throw new Error('HTTP ' + resp.status);
  return (await resp.json()) as T;
}

/** atm's sprints and releases of `project`, both asked at once; either failing fails both */
export async function loadPlan(project: string, fetchFn: Fetch = browserFetch): Promise<ProjectPlan> {
  const [sprints, releases] = await Promise.all([
    answerOf<SprintViews>(sprintsUrl(project), fetchFn),
    answerOf<ReleaseViews>(releasesUrl(project), fetchFn),
  ]);
  return {
    sprints: fromServedSprints(sprints),
    releases: Array.isArray(releases?.releases) ? releases.releases : [],
  };
}
