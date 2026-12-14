import { beforeEach, describe, expect, it, vi } from 'vitest';
import { KEPT_PROJECTS_KEY, keepProjects, keptProjects } from '../../src/lib/kept-projects';

// The workspaces' project lists kept for the next start (lib/kept-projects.ts, ATM-776). What is stored and how a
// list is read back are other modules' (prefs.test.ts, load.test.ts): faked, recording what they were given
const fakes = vi.hoisted(() => ({ stored: {} as Record<string, unknown>, read: [] as unknown[] }));
vi.mock('../../src/lib/prefs', () => ({
  readStored: (key: string) => (fakes.stored[key] ?? {}) as Record<string, unknown>,
  writeStored: (key: string, value: unknown) => void (fakes.stored[key] = value),
}));
vi.mock('../../src/lib/load', () => ({
  projectsFrom: (listed: unknown[]) => {
    fakes.read.push(listed);
    return listed.map((p) => ({ read: p }));
  },
  remoteFrom: (remote: unknown) => (Array.isArray(remote) ? remote.map((r) => ({ remote: r })) : []),
}));

beforeEach(() => {
  fakes.stored = {};
  fakes.read = [];
});

describe('kept projects (ATM-776)', () => {
  it('nothing kept: none', () => {
    expect(keptProjects('default')).toBeNull();
  });

  it('kept as the answer gave it, with its tag; read back through the fresh answer’s rule', () => {
    keepProjects('default', [{ id: 'a' }, { id: 'b' }], undefined, { etag: '"t1"', lastModified: 'Mon' });
    expect(fakes.stored[KEPT_PROJECTS_KEY]).toEqual({
      default: { listed: [{ id: 'a' }, { id: 'b' }], etag: '"t1"', lastModified: 'Mon' },
    });
    expect(keptProjects('default')).toEqual({
      projects: [{ read: { id: 'a' } }, { read: { id: 'b' } }],
      remote: [],
      validators: { etag: '"t1"', lastModified: 'Mon' },
    });
    expect(fakes.read).toEqual([[{ id: 'a' }, { id: 'b' }]]);
  });

  // ATM-1039: an unchanged answer to the tag kept doesn't bring them again
  it('its remote list kept with it, as the answer gave it, read back through its rule', () => {
    keepProjects('default', [], [{ machine: 'box' }], { etag: '"t1"' });
    expect(fakes.stored[KEPT_PROJECTS_KEY]).toEqual({
      default: { listed: [], remote: [{ machine: 'box' }], etag: '"t1"' },
    });
    expect(keptProjects('default')!.remote).toEqual([{ remote: { machine: 'box' } }]);
  });

  it('an empty list is kept as one: a workspace with no projects', () => {
    keepProjects('default', [], [], {});
    expect(keptProjects('default')).toEqual({ projects: [], remote: [], validators: {} });
  });

  it('each workspace its own; keeping one leaves the others', () => {
    keepProjects('default', [{ id: 'a' }], undefined, { etag: '"d"' });
    keepProjects('work', [{ id: 'w' }], undefined, { etag: '"w"' });
    keepProjects('default', [{ id: 'a2' }], undefined, { etag: '"d2"' });
    expect(fakes.stored[KEPT_PROJECTS_KEY]).toEqual({
      default: { listed: [{ id: 'a2' }], etag: '"d2"' },
      work: { listed: [{ id: 'w' }], etag: '"w"' },
    });
    expect(keptProjects('other')).toBeNull();
  });

  it.each([
    ['the workspace not an object', { default: 'x' }],
    ['the workspace null', { default: null }],
    ['its list not a list', { default: { listed: { id: 'a' } } }],
  ])('stored %s: none, and nothing read', (_, stored) => {
    fakes.stored[KEPT_PROJECTS_KEY] = stored;
    expect(keptProjects('default')).toBeNull();
    expect(fakes.read).toEqual([]);
  });

  it.each([
    ['not text', { etag: 7, lastModified: false }],
    ['empty', { etag: '', lastModified: '' }],
  ])('a tag %s is no tag', (_, tags) => {
    fakes.stored[KEPT_PROJECTS_KEY] = { default: { listed: [], ...tags } };
    expect(keptProjects('default')!.validators).toEqual({});
  });
});
