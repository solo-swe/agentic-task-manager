// A project's clashes for a person to settle (ATM-1219, ATM-1233): the fields of its tasks two replicas wrote apart
// that no rule settled, as atm lists them (none on a store that doesn't sync), and how the page says a value.
import type { ClashValue, FieldClash, ProjectClashes } from '$generated/api';
import { browserFetch, clashesUrl, type Fetch } from './api/http';

/** atm's clashes of `project`'s tasks */
export async function loadClashes(project: string, fetchFn: Fetch = browserFetch): Promise<ProjectClashes> {
  const resp = await fetchFn(clashesUrl(project), { cache: 'no-store' });
  if (!resp.ok) throw new Error('HTTP ' + resp.status);
  return (await resp.json()) as ProjectClashes;
}

/** The clashes on task `id` */
export function clashesOf(clashes: readonly FieldClash[], id: string): FieldClash[] {
  return clashes.filter((c) => c.task === id);
}

/** A value as the details show it: text as it is, none as "(none)", a list or map as JSON */
export function valueText(value: ClashValue | null | undefined): string {
  if (value === null || value === undefined) return '(none)';
  if (typeof value === 'string') return value;
  if (typeof value === 'number' || typeof value === 'boolean') return String(value);
  return JSON.stringify(value);
}
