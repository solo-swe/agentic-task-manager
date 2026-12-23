import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Fetch } from '../../src/lib/api/http';
import {
  ANNOTATIONS_CAP,
  LOADS_AT_ONCE,
  SOURCES_CAP,
  WORKING_ANNOTATION_MS,
  loadLineAnnotations,
  sideLoads,
  VIEWED_CAP,
  VIEWED_KEY,
  isViewed,
  loadReview,
  loadReviews,
  revisionDocuments,
  toggleViewed,
  viewedKeys,
} from '../../src/lib/review-data';
import type { ViewFile } from '$generated/api';
import { NO_QUERY } from '../../src/lib/reviews/types';

// The task manager's side of the review tool (lib/review-data.ts, ATM-574): its reads through a Fetch it is given (here
// a stub), a round's sides, and the viewed ticks. Loading a document (documents.ts), storage (prefs.ts) and a file's
// tick key (reviews/page.ts) are other modules': faked, recording what they were asked
const fakes = vi.hoisted(() => ({
  stored: {} as Record<string, unknown>,
  loads: [] as unknown[][],
  load: (async () => ({ unchanged: false, document: {}, validators: {} })) as (...args: unknown[]) => Promise<unknown>,
}));
vi.mock('../../src/lib/prefs', () => ({
  readStored: (key: string) => structuredClone((fakes.stored[key] ?? {}) as Record<string, unknown>),
  writeStored: (key: string, value: unknown) => void (fakes.stored[key] = structuredClone(value)),
}));
vi.mock('../../src/lib/documents', () => ({
  loadDocument: (...args: unknown[]) => (fakes.loads.push(args), fakes.load(...args)),
}));
vi.mock('../../src/lib/reviews/page', () => ({
  viewedKey: (review: string, round: number, against: number | null, file: ViewFile) =>
    `${review}/${round}/${against}/${file.path}/${file.patch}`,
}));
const viewedKey = (review: string, round: number, against: number | null, file: ViewFile) =>
  `${review}/${round}/${against}/${file.path}/${file.patch}`;

function fetching(status: number, body: string) {
  return vi.fn<(url: string) => Promise<Response>>(async () => new Response(body, { status })) as unknown as Fetch &
    ReturnType<typeof vi.fn>;
}

const urlOf = (fetch: ReturnType<typeof fetching>) => (fetch.mock.calls[0] as [string])[0];

const file = (path: string, patch = '@@ -1 +1 @@\n-a\n+b\n'): ViewFile => ({
  path,
  old_path: path,
  status: 'modified',
  binary: false,
  submodule: null,
  patch,
  before: 'b',
  after: 'a',
});

beforeEach(() => {
  fakes.stored = {};
  fakes.loads = [];
  fakes.load = async () => ({ unchanged: false, document: {}, validators: {} });
});
afterEach(() => vi.restoreAllMocks());

describe('the reads', () => {
  it('the list and a page are the server’s JSON, from their routes', async () => {
    const list = fetching(200, JSON.stringify({ reviews: [], you: 'Ana' }));
    expect(await loadReviews('p1', { ...NO_QUERY, status: ['open'] }, list)).toEqual({ reviews: [], you: 'Ana' });
    expect(urlOf(list)).toBe('/api/v1/projects/p1/reviews?status=open');
    const page = fetching(200, JSON.stringify({ review: { reference: 'CR-7' } }));
    expect(await loadReview('p1', 'CR-7', 2, 1, page)).toEqual({ review: { reference: 'CR-7' } });
    expect(urlOf(page)).toBe('/api/v1/projects/p1/reviews/CR-7?round=2&against=1');
  });

  it('a refusal is the server’s message; without one, its status; a failed request, its error', async () => {
    await expect(loadReview('p1', 'CR-9', null, null, fetching(404, '{"error":"no review CR-9"}'))).rejects.toThrow(
      'no review CR-9',
    );
    await expect(loadReviews('p1', NO_QUERY, fetching(500, 'oops'))).rejects.toThrow('HTTP 500');
    await expect(loadReviews('p1', NO_QUERY, fetching(400, '{"error":7}'))).rejects.toThrow('HTTP 400');
    const failing = vi.fn(async () => {
      throw new Error('network down');
    }) as unknown as Fetch;
    await expect(loadReviews('p1', NO_QUERY, failing)).rejects.toThrow('network down');
  });
});

// ATM-1133: what is behind a line, read once per commit; the working copy's again once a few seconds old
describe('what is behind a line', () => {
  const said = { lines: [{ line: 3, owner: null, reviews: [], chains: [] }], tasks: [], reviews: [], comments: [] };

  it('is the route’s answer for the line, at the commit given, kept for good', async () => {
    const fetch = fetching(200, JSON.stringify(said));
    expect(await loadLineAnnotations('p1', 'docs/a b.md', 'c1', 3, fetch)).toEqual(said);
    expect(urlOf(fetch)).toBe('/api/v2/workspaces/default/projects/p1/annotations?path=docs%2Fa+b.md&at=c1&lines=3');
    expect(await loadLineAnnotations('p1', 'docs/a b.md', 'c1', 3, fetch)).toEqual(said);
    expect(fetch).toHaveBeenCalledTimes(1);
  });

  it('asks the working copy again once its answer is WORKING_ANNOTATION_MS old', async () => {
    const fetch = fetching(200, JSON.stringify(said));
    let now = 1000;
    const clock = () => now;
    await loadLineAnnotations('p1', 'w.md', null, 3, fetch, clock);
    expect(urlOf(fetch)).toBe('/api/v2/workspaces/default/projects/p1/annotations?path=w.md&lines=3');
    now += WORKING_ANNOTATION_MS - 1;
    await loadLineAnnotations('p1', 'w.md', null, 3, fetch, clock);
    expect(fetch).toHaveBeenCalledTimes(1);
    now += 1;
    await loadLineAnnotations('p1', 'w.md', null, 3, fetch, clock);
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it('is null when atm refuses or the read fails, and is asked again next time', async () => {
    const refusing = fetching(400, '{"error":"no such line"}');
    expect(await loadLineAnnotations('p1', 'gone.md', 'c1', 3, refusing)).toBeNull();
    await Promise.resolve();
    expect(await loadLineAnnotations('p1', 'gone.md', 'c1', 3, refusing)).toBeNull();
    expect(refusing).toHaveBeenCalledTimes(2);
  });

  it('keeps at most ANNOTATIONS_CAP lines, the oldest going first', async () => {
    const fetch = fetching(200, JSON.stringify(said));
    for (let line = 1; line <= ANNOTATIONS_CAP + 1; line++) await loadLineAnnotations('cap', 'a.md', 'c1', line, fetch);
    await loadLineAnnotations('cap', 'a.md', 'c1', ANNOTATIONS_CAP + 1, fetch);
    expect(fetch).toHaveBeenCalledTimes(ANNOTATIONS_CAP + 1);
    await loadLineAnnotations('cap', 'a.md', 'c1', 1, fetch);
    expect(fetch).toHaveBeenCalledTimes(ANNOTATIONS_CAP + 2);
  });
});

// ATM-607: a live review's page, followed by polling in the browser, is asked for with its tag: a 304 is the page kept
describe('a tagged page asked for again', () => {
  /** A server answering in turn: each answer a status, a body and an ETag (or none); what each request sent */
  function server(...answers: [number, string, string | null][]) {
    const sent: (string | null)[] = [];
    const fetch = vi.fn(async (_url: string, init?: RequestInit) => {
      sent.push(new Headers(init?.headers).get('If-None-Match'));
      const [status, body, tag] = answers.shift()!;
      return new Response(status === 304 ? null : body, { status, headers: tag ? { ETag: tag } : {} });
    }) as unknown as Fetch;
    return { fetch, sent };
  }
  const page = (round: number) => JSON.stringify({ review: { reference: 'CR-7' }, view: { round } });

  it('sends its tag; a 304 is the page it had; a new page and tag replace them', async () => {
    const { fetch, sent } = server(
      [200, page(1), '"t1"'],
      [304, '', '"t1"'],
      [200, page(2), '"t2"'],
      [304, '', '"t2"'],
    );
    const first = await loadReview('p1', 'CR-7', null, null, fetch);
    expect(await loadReview('p1', 'CR-7', null, null, fetch)).toBe(first);
    expect((await loadReview('p1', 'CR-7', null, null, fetch)).view).toEqual({ round: 2 });
    expect((await loadReview('p1', 'CR-7', null, null, fetch)).view).toEqual({ round: 2 });
    expect(sent).toEqual([null, '"t1"', '"t1"', '"t2"']);
  });

  it('another address (a round named) is sent no tag; a page answered untagged forgets its address’s', async () => {
    const { fetch, sent } = server(
      [200, page(1), '"t1"'],
      [200, page(1), null],
      [200, page(1), null],
      [200, page(1), null],
    );
    await loadReview('p1', 'CR-8', null, null, fetch);
    await loadReview('p1', 'CR-8', 1, null, fetch);
    expect(sent).toEqual([null, null]);
    // The live page again: its tag; answered untagged (the review no longer live), its tag is forgotten
    await loadReview('p1', 'CR-8', null, null, fetch);
    await loadReview('p1', 'CR-8', null, null, fetch);
    expect(sent).toEqual([null, null, '"t1"', null]);
  });
});

describe('a round’s side', () => {
  const fetch = (() => Promise.resolve(new Response())) as unknown as Fetch;

  it('loads each file at its revision by the client given, its images at that revision, no repository link', async () => {
    const side = revisionDocuments('p1', '3fa1', fetch);
    expect(side.id).toBe('p1@3fa1');
    expect(side.id).not.toBe(revisionDocuments('p1', '3fa2', fetch).id);
    expect(await side.load('a.md')).toEqual({ unchanged: false, document: {}, validators: {} });
    expect(fakes.loads).toEqual([['p1', 'a.md', fetch, undefined, '3fa1']]);
    expect(side.imageUrl('img.png')).toBe('/api/v1/projects/p1/files?path=img.png&at=3fa1');
    expect(side.repositoryLink({} as never, { path: 'a.md', lines: null } as never)).toBeNull();
  });

  it('of a files round’s tree, loads its own files there and every other file and image from the working copy (ATM-1105)', async () => {
    const side = revisionDocuments('p1', 'tree1', fetch, ['docs/report.md', 'docs/parts.comp.md']);
    // Another side than the revision's with no files named
    expect(side.id).not.toBe(revisionDocuments('p1', 'tree1', fetch).id);
    await side.load('docs/report.md');
    await side.load('docs/parts.comp.md');
    await side.load('docs/data.json');
    expect(fakes.loads).toEqual([
      ['p1', 'docs/report.md', fetch, undefined, 'tree1'],
      ['p1', 'docs/parts.comp.md', fetch, undefined, 'tree1'],
      ['p1', 'docs/data.json', fetch, undefined, undefined],
    ]);
    expect(side.imageUrl('docs/shot.png')).toBe('/api/v1/projects/p1/files?path=docs%2Fshot.png');
    expect(side.imageUrl('docs/report.md')).toBe('/api/v1/projects/p1/files?path=docs%2Freport.md&at=tree1');
  });

  it('is the same side each time it is asked for, each file loaded once: a refresh loads nothing again', async () => {
    const side = revisionDocuments('p1', 'c1', fetch);
    expect(revisionDocuments('p1', 'c1', fetch)).toBe(side);
    // Another revision, another project or another client is another side
    expect(revisionDocuments('p1', 'c2', fetch)).not.toBe(side);
    expect(revisionDocuments('p2', 'c1', fetch)).not.toBe(side);
    expect(revisionDocuments('p1', 'c1', (() => Promise.resolve(new Response())) as unknown as Fetch)).not.toBe(side);
    const [first, again] = await Promise.all([side.load('a.md'), side.load('a.md')]);
    expect(again).toBe(first);
    await side.load('a.md');
    await side.load('b.md');
    expect(fakes.loads.map(([, path]) => path)).toEqual(['a.md', 'b.md']);
  });

  it('a file that couldn’t be loaded, refused or failed, is asked for again the next time; once loaded, kept', async () => {
    const answers: unknown[] = [{ unchanged: false, error: 'refused' }, new Error('network down'), { document: 'a' }];
    fakes.load = async () => {
      const next = answers.shift();
      if (next instanceof Error) throw next;
      return next;
    };
    const side = revisionDocuments('p1', 'flaky', fetch);
    expect(await side.load('a.md')).toEqual({ unchanged: false, error: 'refused' });
    await expect(side.load('a.md')).rejects.toThrow('network down');
    expect(await side.load('a.md')).toEqual({ document: 'a' });
    expect(await side.load('a.md')).toEqual({ document: 'a' });
    expect(fakes.loads).toHaveLength(3);
  });

  it('keeps the latest sides only, per client: the oldest made again when asked for', () => {
    const client = (() => Promise.resolve(new Response())) as unknown as Fetch;
    const first = revisionDocuments('p1', 'r0', client);
    for (let i = 1; i <= SOURCES_CAP; i++) revisionDocuments('p1', `r${i}`, client);
    expect(revisionDocuments('p1', `r${SOURCES_CAP}`, client)).toBe(revisionDocuments('p1', `r${SOURCES_CAP}`, client));
    expect(revisionDocuments('p1', 'r0', client)).not.toBe(first);
  });

  it(`loads ${LOADS_AT_ONCE} files at a time; the rest wait, the one asked for last first (ATM-587)`, async () => {
    // Each load held until let go, to see what is asked for when
    const held: { path: string; answer: () => void }[] = [];
    fakes.load = (_project, path) =>
      new Promise((resolve) => held.push({ path: path as string, answer: () => resolve({ document: path }) }));
    const side = revisionDocuments('p1', 'queue', fetch);
    const names = Array.from({ length: LOADS_AT_ONCE + 3 }, (_, i) => `f${i}.md`);
    const loads = names.map((name) => side.load(name));
    const asked = () => held.map((h) => h.path);
    expect(asked()).toEqual(names.slice(0, LOADS_AT_ONCE));
    expect(sideLoads()).toEqual({ loading: LOADS_AT_ONCE, waiting: 3 });
    // One answered: the last asked for goes next, then the one before it
    held[0].answer();
    await vi.waitFor(() => expect(asked()).toHaveLength(LOADS_AT_ONCE + 1));
    expect(asked().at(-1)).toBe(names.at(-1));
    held[1].answer();
    await vi.waitFor(() => expect(asked()).toHaveLength(LOADS_AT_ONCE + 2));
    expect(asked().at(-1)).toBe(names.at(-2));
    for (let i = 2; i < names.length; i++) {
      await vi.waitFor(() => expect(held.length).toBeGreaterThan(i));
      held[i].answer();
    }
    expect(await Promise.all(loads)).toEqual(names.map((document) => ({ document })));
    expect(sideLoads()).toEqual({ loading: 0, waiting: 0 });
  });
});

describe('the viewed ticks', () => {
  it('a file is ticked and unticked by its key, kept in storage in the order ticked', () => {
    const a = file('a.md');
    const b = file('b.md');
    expect(isViewed(viewedKeys(), 'r1', 2, null, a)).toBe(false);
    toggleViewed('r1', 2, null, a);
    const ticked = toggleViewed('r1', 2, null, b);
    expect(ticked).toEqual([viewedKey('r1', 2, null, a), viewedKey('r1', 2, null, b)]);
    expect(fakes.stored[VIEWED_KEY]).toEqual({ keys: ticked });
    expect(isViewed(ticked, 'r1', 2, null, a)).toBe(true);
    // Another view of the file has another key
    expect(isViewed(ticked, 'r1', 2, 1, a)).toBe(false);
    expect(toggleViewed('r1', 2, null, a)).toEqual([viewedKey('r1', 2, null, b)]);
    expect(viewedKeys()).toEqual([viewedKey('r1', 2, null, b)]);
  });

  it('keeps the latest ticks only, the oldest dropped first', () => {
    fakes.stored[VIEWED_KEY] = { keys: Array.from({ length: VIEWED_CAP }, (_, i) => `k${i}`) };
    const keys = toggleViewed('r1', 1, null, file('new.md'));
    expect(keys).toHaveLength(VIEWED_CAP);
    expect(keys[0]).toBe('k1');
    expect(keys.at(-1)).toBe(viewedKey('r1', 1, null, file('new.md')));
  });

  it.each([
    [{ keys: 'x' }, []],
    [{ keys: [1, null, 'k'] }, ['k']],
    [{}, []],
  ])('stored %j: the ticks %j', (stored, keys) => {
    fakes.stored[VIEWED_KEY] = stored;
    expect(viewedKeys()).toEqual(keys);
  });
});
