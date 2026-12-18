import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ProjectDocument } from '../../src/lib/documents';
import { projectDocuments, projectText } from '../../src/lib/project-documents';

// The task manager's document source (ATM-571): a project's working copy, as the viewer reads it. Loading a document,
// where a file is in its repository, the repository's links and the API's addresses are other modules' (documents,
// repo, http): faked, recording what they were asked
const fakes = vi.hoisted(() => ({
  inApp: false,
  asked: [] as unknown[][],
  where: null as unknown,
  loaded: 'loaded' as unknown,
  fetch: () => Promise.resolve(new Response()),
}));
vi.mock('../../src/lib/api/http', () => ({
  get inApp() {
    return fakes.inApp;
  },
  get browserFetch() {
    return fakes.fetch;
  },
  v1FileUrl: (id: string, path: string) => `files ${id} ${path}`,
}));
vi.mock('../../src/lib/documents', () => ({
  loadDocument: (...args: unknown[]) => {
    fakes.asked.push(['load', ...args]);
    return fakes.loaded instanceof Error ? Promise.reject(fakes.loaded) : Promise.resolve(fakes.loaded);
  },
  repositoryFile: (...args: unknown[]) => {
    fakes.asked.push(['where', ...args]);
    return fakes.where;
  },
  documentTitle: (d: { title: string }) => `title of ${d.title}`,
}));
vi.mock('../../src/lib/known-documents.svelte', () => ({
  learnDocuments: (...args: unknown[]) => fakes.asked.push(['learn', ...args]),
}));
vi.mock('../../src/lib/repo', () => ({
  fileRef: (...args: unknown[]) => ({ ref: args }),
}));

const doc = { path: 'docs/a.md' } as ProjectDocument;

beforeEach(() => {
  fakes.inApp = false;
  fakes.asked = [];
  fakes.where = null;
  fakes.loaded = 'loaded';
});

describe('projectText (ATM-1102)', () => {
  it('a file of the working copy as text, loaded as the viewer loads it', async () => {
    fakes.loaded = { unchanged: false, document: { text: 'month,total\nJan,12\n' } };
    expect(await projectText('p1', 'data/sales.csv')).toBe('month,total\nJan,12\n');
    expect(fakes.asked).toEqual([['load', 'p1', 'data/sales.csv', fakes.fetch, undefined]]);
  });

  it('a file with no text, or one that can’t be read, is none', async () => {
    fakes.loaded = { unchanged: false, image: {} };
    expect(await projectText('p1', 'logo.png')).toBeNull();
    fakes.loaded = new Error('404');
    expect(await projectText('p1', 'gone.csv')).toBeNull();
  });
});

describe('projectDocuments', () => {
  it('loads the project’s documents with the browser’s fetch, from where it was told', async () => {
    const source = projectDocuments('p1', () => ({}));
    expect(source.id).toBe('p1');
    fakes.loaded = { unchanged: true };
    expect(await source.load('docs/a.md', { etag: '"e"' })).toBe(fakes.loaded);
    expect(fakes.asked).toEqual([['load', 'p1', 'docs/a.md', fakes.fetch, { etag: '"e"' }]]);
  });

  it('a document it loads tells its title, for the sidebar’s card tabs (ATM-1110); one unchanged or missing nothing', async () => {
    const source = projectDocuments('p1', () => ({}));
    fakes.loaded = { unchanged: false, document: { title: 'A' } };
    await source.load('docs/a.md');
    fakes.loaded = { unchanged: true };
    await source.load('docs/a.md', { etag: '"e"' });
    fakes.loaded = { unchanged: false, error: 'missing', message: 'gone' };
    await source.load('docs/gone.md');
    expect(fakes.asked.filter((a) => a[0] === 'learn')).toEqual([
      ['learn', 'p1', [{ path: 'docs/a.md', title: 'title of A' }]],
    ]);
  });

  it('its images from the files route, in the app too, which reads it through its commands (ATM-898)', () => {
    const source = projectDocuments('p1', () => ({}));
    expect(source.imageUrl('docs/x.png')).toBe('files p1 docs/x.png');
    fakes.inApp = true;
    expect(source.imageUrl('docs/x.png')).toBe('files p1 docs/x.png');
  });

  it('links to the file in its repository at the commit, with the repository read when asked', () => {
    let meta: { repository?: string } = { repository: 'https://github.com/o/r' };
    const source = projectDocuments('p1', () => meta);
    fakes.where = { meta: { repository: 'r' }, commit: 'abc', path: 'docs/a.md' };
    expect(source.repositoryLink(doc, { path: 'docs/a.md', lines: [2, 3] })).toEqual({
      ref: [{ repository: 'r' }, 'abc', 'docs/a.md', [2, 3]],
    });
    meta = {};
    // Nowhere in a repository (untracked, no repository): no link
    fakes.where = null;
    expect(source.repositoryLink(doc, { path: 'docs/a.md' })).toBeNull();
    expect(fakes.asked).toEqual([
      ['where', doc, 'docs/a.md', { repository: 'https://github.com/o/r' }],
      ['where', doc, 'docs/a.md', {}],
    ]);
  });
});
