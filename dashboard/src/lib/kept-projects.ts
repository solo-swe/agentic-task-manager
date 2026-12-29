import type { Validators } from './api/http';
import { projectsFrom, remoteFrom, type ProjectEntry, type RemoteProject } from './load';
import { readStored, writeStored } from './prefs';

/** Where they are kept, by workspace */
export const KEPT_PROJECTS_KEY = 'atm-kept-projects';

export interface KeptProjects {
  projects: ProjectEntry[];
  /** Its remote projects (ATM-1039): an unchanged answer to the tag kept brings them no more */
  remote: RemoteProject[];
  validators: Validators;
}

const text = (v: unknown): string | undefined => (typeof v === 'string' && v ? v : undefined);

/** Workspace `workspace`'s list as last kept, or none (nothing kept, or nothing usable) */
export function keptProjects(workspace: string): KeptProjects | null {
  const kept = readStored(KEPT_PROJECTS_KEY)[workspace];
  if (!kept || typeof kept !== 'object') return null;
  const { listed, remote, etag, lastModified } = kept as Record<string, unknown>;
  if (!Array.isArray(listed)) return null;
  const validators: Validators = {};
  if (text(etag)) validators.etag = text(etag);
  if (text(lastModified)) validators.lastModified = text(lastModified);
  return { projects: projectsFrom(listed), remote: remoteFrom(remote), validators };
}

/** Keep workspace `workspace`'s list, as the answer gave it (`listed`, and its remote list `remote`), with its tag */
export function keepProjects(workspace: string, listed: unknown, remote: unknown, validators: Validators) {
  const all = readStored(KEPT_PROJECTS_KEY);
  writeStored(KEPT_PROJECTS_KEY, { ...all, [workspace]: { listed, remote, ...validators } });
}
