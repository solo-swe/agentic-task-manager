import type { NoteTask, ReleaseView, UnfinishedTask } from '$generated/api';

export type Release = ReleaseView;

const label = (t: NoteTask | UnfinishedTask) => t.key ?? t.id;

/** atm's notes for a release (§3.3) in Markdown, as `atm release notes` prints them: the done tasks by type, each with
 * its outcome; then what isn't done yet. Tasks by their keys, with task keys. Null while they aren't loaded (the Kanban
 * tab's answer leaves them out, ATM-1352) */
export function notesText(release: Release): string | null {
  const notes = release.notes;
  if (!notes) return null;
  const lines = [`# ${release.id}${release.name ? ` “${release.name}”` : ''}`];
  for (const group of notes.groups) {
    lines.push('', `## ${group.label}`, '');
    for (const t of group.tasks) lines.push(`- **${label(t)}** ${t.name}${t.outcome ? `: ${t.outcome}` : ''}`);
  }
  if (!notes.groups.length) lines.push('', 'Nothing done in it yet.');
  if (notes.open.length)
    lines.push('', '## Not done yet', '', ...notes.open.map((t) => `- ${label(t)} ${t.name} (${t.status})`));
  return lines.join('\n');
}

/** Whether any of the releases lacks its notes, so the tab showing them asks for them */
export function lacksNotes(releases: readonly Release[]): boolean {
  return releases.some((r) => !r.notes);
}

/**
 * The release view's two parts (T-323): the releases still open (planned), in the project's order, and the released
 * ones, newest first (by released_at; those without one after, the last listed first). Archived ones are in neither.
 */
export function splitReleases(releases: readonly Release[]): { open: Release[]; released: Release[] } {
  const at = (r: Release) => Date.parse(r.released_at ?? '') || -Infinity;
  const released = releases
    .map((r, i) => ({ r, i }))
    .filter(({ r }) => r.state === 'released')
    .sort((a, b) => at(b.r) - at(a.r) || b.i - a.i)
    .map(({ r }) => r);
  return { open: releases.filter((r) => r.state === 'planned'), released };
}
