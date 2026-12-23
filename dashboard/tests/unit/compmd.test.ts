// lib/compmd.ts in the page: where CompMD is loaded from, loading it once, the frontmatter and the task's data, and
// the links it renders (docs/compmd-rendering-design.md §2, §3, §3b). The processor itself: compmd-processor.integration.test.ts.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { version } from 'virtual:atm-compmd';
import { request as base, sandbox } from 'virtual:compmd';
import {
  compmdAssetUrl,
  compmdOrigin,
  compmdRequest,
  dashboardAddress,
  documentFolder,
  externalLinks,
  frontmatter,
  FRONTMATTER_LINES,
  ownFrontmatter,
  textDocument,
  gutterRows,
  hrefOf,
  legibleRows,
  LINK_SELECTOR,
  linkAt,
  loadCompmd,
  NOWHERE,
  type CompmdModule,
  completeRequest,
  registryOptions,
  resetCompmd,
  safeDecode,
  sandboxOptions,
  slug,
  taskData,
  taskOfHref,
  withDocumentFiles,
  withRegistryPacks,
  withRemoteData,
  fetchRemote,
  forgetRemoteCopies,
  DOCUMENT_FILES_MAX,
  REMOTE_COPY_KEPT_MS,
  REMOTE_COPY_MAX_BYTES,
  REMOTE_SOURCES_MAX,
  type GutterRow,
} from '../../src/lib/compmd';
import type { Task } from '../../src/lib/types';
import compmdConfig from '../../compmd.config.json';
import { FakeLink } from './dom.fakes';
import { derived } from './views';

// The Mermaid pack's version, as the build configuration pins it
const MERMAID = compmdConfig.packs['@comp-markdown/mermaid'].version;

const task: Task = {
  id: 'T-7',
  name: 'Sign-in page',
  type: 'feature',
  status: 'todo',
  description: 'the text',
  phase: 0,
  priority: 'P1',
  derived: derived({ kind: 'todo', ready: true, priority: 'P1' }),
};

afterEach(() => resetCompmd());

describe('the asset folder', () => {
  it('is the installed CompMD version’s, at /assets/compmd/<version>/ on the page’s server', () => {
    expect(version).toMatch(/^\d+\.\d+\.\d+/);
    expect(compmdAssetUrl('compmd.js', 'http://localhost:8765')).toBe(
      `http://localhost:8765/assets/compmd/${version}/compmd.js`,
    );
  });

  it('comes from the page’s server in a browser, and from the app’s own asset scheme in the app (ADR-006)', () => {
    expect(compmdOrigin(false)).toBe(location.origin);
    const internals = { convertFileSrc: vi.fn((path: string, scheme: string) => `${scheme}://localhost/${path}`) };
    vi.stubGlobal('__TAURI_INTERNALS__', internals);
    try {
      expect(compmdOrigin(true)).toBe('atm://localhost');
      expect(internals.convertFileSrc).toHaveBeenCalledWith('', 'atm');
      internals.convertFileSrc.mockImplementation((path, scheme) => `http://${scheme}.localhost/${path}`);
      expect(compmdOrigin(true)).toBe('http://atm.localhost');
      expect(compmdAssetUrl('compmd.js', compmdOrigin(true))).toBe(
        `http://atm.localhost/assets/compmd/${version}/compmd.js`,
      );
    } finally {
      vi.unstubAllGlobals();
    }
  });
});

describe('the sandbox’s options (ADR-006, CompMD 0.7.0)', () => {
  const stub = {
    sandbox: {
      frames: 'frames/0123456789abcdef/',
      modules: () => ({ path: 'packs/@comp-markdown/mermaid@0.1.1/dist/mermaid.js', integrity: 'sha384-abc' }),
    },
  };

  it('under atm serve: the bundle’s, under the origin where atm serve serves it', () => {
    const options = sandboxOptions(stub, false);
    expect(options).toEqual({
      ...stub.sandbox,
      modules: expect.any(Function),
      origin: `${location.origin}/assets/compmd/${version}/compmd/`,
      page: 'host',
    });
  });

  it('in the app: the bundle’s, with no origin of the page’s, so the sandbox takes the one CompMD’s plugin gives', () => {
    const options = sandboxOptions(stub, true);
    expect(options).toEqual({ ...stub.sandbox, modules: expect.any(Function), page: 'host' });
    expect('origin' in options).toBe(false);
  });

  // ATM-1062: the sandbox's image gate is told every origin is allowed, so it asks about none, in the page and the app
  it('every origin allowed, as compmd.config.json says, in the page and the app', () => {
    for (const app of [false, true]) {
      const options = sandboxOptions({ sandbox } as never, app) as { origins?: { configured?: unknown } };
      expect(options.origins?.configured).toBe('any');
    }
  });
});

describe('packs from the registry (ATM-897)', () => {
  const module = { code: new Blob(['export default 1']) };
  const place = { pack: '@e2e/note', version: '1.0.0', path: 'dist/note.js' };
  /** A served module with `registry`, whose resolvePacks answers with `resolve` and records what it was asked */
  function served(resolve: (request: unknown) => Promise<unknown>, registry: Record<string, unknown> | null = {}) {
    const asked: unknown[] = [];
    const compmd = {
      sandbox,
      registry: registry ?? undefined,
      defaultCache: () => 'the cache',
      resolvePacks: async (request: unknown, options: Record<string, unknown>) => {
        asked.push({ request, options });
        return resolve(request);
      },
    } as never;
    return { compmd, asked };
  }

  it('a text’s request goes through resolvePacks with the registry and the page’s one cache; its result is used', async () => {
    const resolved = { request: { fetched: true }, modules: () => undefined };
    const { compmd, asked } = served(async () => resolved, { registries: 'the proxy' });
    expect(await withRegistryPacks(compmd, { path: 'a.md' })).toEqual({ fetched: true });
    expect(asked).toEqual([{ request: { path: 'a.md' }, options: { registries: 'the proxy', cache: 'the cache' } }]);
  });

  // ATM-1070: @compmd/registry's `host` fetch takes only the page's own origin, and the app's proxy is on `compmd:`
  it('the page fetches through the host’s proxy under atm serve, and from the registries directly in the app', () => {
    const registry = { registries: { '*': 'https://registry.npmjs.org/' }, fetch: 'host' };
    expect(registryOptions(registry, 'the cache', false)).toEqual({ ...registry, cache: 'the cache' });
    expect(registryOptions(registry, 'the cache', true)).toEqual({ ...registry, fetch: 'direct', cache: 'the cache' });
    expect(registryOptions({ registries: {} }, null, true)).toEqual({ registries: {}, fetch: 'direct', cache: null });
  });

  it('without registries the request is as it was, and nothing is asked', async () => {
    const { compmd, asked } = served(async () => ({}), null);
    expect(await withRegistryPacks(compmd, { path: 'a.md' })).toEqual({ path: 'a.md' });
    expect(asked).toEqual([]);
  });

  it('a resolve that fails leaves the request as it was: the processor then shows the fallbacks', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const { compmd } = served(() => Promise.reject(new Error('offline')));
    expect(await withRegistryPacks(compmd, { path: 'a.md' })).toEqual({ path: 'a.md' });
    expect(warn).toHaveBeenCalled();
    warn.mockRestore();
  });

  it('the sandbox finds a fetched pack’s checked module, and the bundle’s own otherwise', async () => {
    const { compmd } = served(async () => ({
      request: {},
      modules: (asked: typeof place) => (asked.pack === place.pack ? module : undefined),
    }));
    await withRegistryPacks(compmd, {});
    const { modules } = sandboxOptions({ sandbox } as never, false);
    expect(modules(place)).toBe(module);
    const bundled = { pack: '@comp-markdown/mermaid', version: MERMAID, path: 'dist/mermaid.js' };
    expect(modules(bundled)).toEqual(sandbox.modules(bundled));
  });
});

describe('a document’s own files (ATM-1070)', () => {
  /** A fake processor's frontmatterOf: what each document names, by its path; asked records each call */
  function processor(named: Record<string, { data?: string[]; import?: string[] }>) {
    const asked: { path: string; files: string[] }[] = [];
    return {
      asked,
      compmd: {
        frontmatterOf: (request: unknown) => {
          const { path, files } = request as { path: string; files: Record<string, string> };
          asked.push({ path, files: Object.keys(files) });
          if (!(path in named)) throw new Error('F001: no frontmatter');
          const n = named[path];
          return {
            data: (n.data ?? []).map((from) => ({ from })),
            settings: n.import ? { import: n.import.map((from) => ({ from })) } : {},
          };
        },
      },
    };
  }
  /** A project's files, read as the viewer reads them; reads records each */
  function project(files: Record<string, string>) {
    const reads: string[] = [];
    return { reads, read: async (path: string) => (reads.push(path), files[path] ?? null) };
  }
  const request = (path = 'docs/report.md') => ({ path, files: { [path]: 'the report' }, host: {} });

  it('gives a document the data files it names, resolved from its folder', async () => {
    const { compmd } = processor({ 'docs/report.md': { data: ['./sales.csv', '../shared/regions.json'] } });
    const { read, reads } = project({ 'docs/sales.csv': 'month,total', 'shared/regions.json': '[]' });
    const out = await withDocumentFiles(compmd, request(), read);
    expect(out.files).toEqual({
      'docs/report.md': 'the report',
      'docs/sales.csv': 'month,total',
      'shared/regions.json': '[]',
    });
    expect(reads).toEqual(['docs/sales.csv', 'shared/regions.json']);
    expect(out.host).toEqual({});
  });

  it('a `/` path is from the project’s root', async () => {
    const { compmd } = processor({ 'docs/report.md': { data: ['/data/sales.csv'] } });
    const { read } = project({ 'data/sales.csv': 'a' });
    expect((await withDocumentFiles(compmd, request(), read)).files['data/sales.csv']).toBe('a');
  });

  it('follows an imported document of the project, and gives it its own data, read once each', async () => {
    const { compmd, asked } = processor({
      'docs/report.md': { import: ['./parts/kit.comp.md'], data: ['./sales.csv'] },
      'docs/parts/kit.comp.md': { data: ['./icons.json', '../sales.csv'] },
    });
    const { read, reads } = project({
      'docs/parts/kit.comp.md': 'kit',
      'docs/parts/icons.json': '{}',
      'docs/sales.csv': 's',
    });
    const out = await withDocumentFiles(compmd, request(), read);
    expect(Object.keys(out.files)).toEqual([
      'docs/report.md',
      'docs/sales.csv',
      'docs/parts/kit.comp.md',
      'docs/parts/icons.json',
    ]);
    expect(reads).toEqual(['docs/sales.csv', 'docs/parts/kit.comp.md', 'docs/parts/icons.json']);
    expect(asked.map((a) => a.path)).toEqual(['docs/report.md', 'docs/parts/kit.comp.md']);
  });

  it('reads nothing that isn’t a file of the project', async () => {
    const { compmd } = processor({
      'docs/report.md': {
        data: ['https://example.com/x.csv', 'host:task', '@acme/kit/icons.json', '{{md.input.file}}', '../../out.csv'],
        import: ['@comp-markdown/timeline@1'],
      },
    });
    const { read, reads } = project({});
    expect((await withDocumentFiles(compmd, request(), read)).files).toEqual(request().files);
    expect(reads).toEqual([]);
  });

  it('leaves out a file that can’t be read: the processor reports it and shows the fallback', async () => {
    const { compmd } = processor({ 'docs/report.md': { data: ['./gone.csv', './here.csv'] } });
    const { read } = project({ 'docs/here.csv': 'h' });
    expect(Object.keys((await withDocumentFiles(compmd, request(), read)).files)).toEqual([
      'docs/report.md',
      'docs/here.csv',
    ]);
  });

  it('a frontmatter the processor can’t read gives nothing more', async () => {
    const { compmd } = processor({});
    const { read, reads } = project({});
    expect(await withDocumentFiles(compmd, request(), read)).toEqual(request());
    expect(reads).toEqual([]);
  });

  it(`reads at most ${DOCUMENT_FILES_MAX} files beside the document`, async () => {
    const many = Array.from({ length: DOCUMENT_FILES_MAX + 5 }, (_, i) => `./d${i}.csv`);
    const { compmd } = processor({ 'docs/report.md': { data: many } });
    const files = Object.fromEntries(many.map((f) => [`docs/${f.slice(2)}`, 'x']));
    const { read, reads } = project(files);
    const out = await withDocumentFiles(compmd, request(), read);
    expect(reads).toHaveLength(DOCUMENT_FILES_MAX);
    expect(Object.keys(out.files)).toHaveLength(DOCUMENT_FILES_MAX + 1);
  });

  it('a file the request has already is not read again', async () => {
    const { compmd } = processor({ 'docs/report.md': { data: ['./report.md'] } });
    const { read, reads } = project({});
    await withDocumentFiles(compmd, request(), read);
    expect(reads).toEqual([]);
  });
});

describe('a text’s complete request', () => {
  /** A module whose every text names `sales.csv`, and whose resolvePacks marks the request it was given */
  const module = () => {
    const resolvePacks = vi.fn(async (request: object) => ({
      request: { ...request, packed: true },
      modules: () => undefined,
    }));
    const compmd = {
      request: {},
      registry: {},
      defaultCache: () => 'the cache',
      frontmatterOf: () => ({ data: [{ from: './sales.csv' }], settings: {} }),
      resolvePacks,
      sources: () => ({ remote: [] }),
    } as unknown as CompmdModule;
    return { compmd, resolvePacks };
  };
  const readText = async (path: string) => `text of ${path}`;

  it('a document’s has its data files, read from its folder, then its packs', async () => {
    const { compmd } = module();
    const request = await completeRequest(compmd, 'the report', { path: 'docs/report.md', readText });
    expect(request).toMatchObject({
      path: 'docs/report.md',
      files: { 'docs/report.md': 'the report', 'docs/sales.csv': 'text of docs/sales.csv' },
      packed: true,
    });
  });

  it('without a reader, a document’s has its packs and no other file', async () => {
    const { compmd } = module();
    const request = await completeRequest(compmd, 'the report', { path: 'docs/report.md' });
    expect(request).toMatchObject({ files: { 'docs/report.md': 'the report' }, packed: true });
    expect(Object.keys(request.files)).toHaveLength(1);
  });

  it('a text that isn’t a file’s is completed only with a frontmatter of its own', async () => {
    const { compmd, resolvePacks } = module();
    expect(Object.keys((await completeRequest(compmd, 'Just text.', { readText })).files)).toHaveLength(1);
    expect(resolvePacks).not.toHaveBeenCalled();
    const own = await completeRequest(compmd, '---\ntitle: Sales\n---\nText.', { readText });
    expect(own.files).toHaveProperty(['sales.csv'], 'text of sales.csv');
    expect(resolvePacks).toHaveBeenCalledOnce();
  });
});

describe('a document’s remote data (ATM-1101)', () => {
  afterEach(() => forgetRemoteCopies());

  const doc: { path: string; files: Record<string, string>; remote?: Record<string, unknown> } = {
    path: 'docs/report.md',
    files: { 'docs/report.md': '---\n---\n' },
  };
  /** The processor's `sources`, listing `remote` (or throwing) */
  const listing = (remote: string[] | Error) => ({
    sources: () => {
      if (remote instanceof Error) throw remote;
      return { remote };
    },
  });
  /** A web of `copies` by URL; any other URL fails. Every fetch is recorded */
  const web = (copies: Record<string, string>) => {
    const fetched: string[] = [];
    const fetcher = async (url: string) => {
      fetched.push(url);
      return url in copies ? { text: copies[url], contentType: 'text/csv' } : null;
    };
    return { fetcher, fetched };
  };
  const A = 'https://data.example/a.csv';
  const B = 'https://other.example/b.json';

  it('each source CompMD lists is fetched and given back by its URL', async () => {
    const { fetcher, fetched } = web({ [A]: 'x,y\n1,2', [B]: '[]' });
    const out = await withRemoteData(listing([A, B]), doc, fetcher);
    expect(fetched).toEqual([A, B]);
    expect(out).toEqual({
      ...doc,
      remote: { [A]: { text: 'x,y\n1,2', contentType: 'text/csv' }, [B]: { text: '[]', contentType: 'text/csv' } },
    });
  });

  it('nothing listed, or a request CompMD can’t read, is the request as it was, with nothing fetched', async () => {
    const { fetcher, fetched } = web({});
    expect(await withRemoteData(listing([]), doc, fetcher)).toBe(doc);
    expect(await withRemoteData(listing(new Error('bad')), doc, fetcher)).toBe(doc);
    expect(fetched).toEqual([]);
  });

  it('a source that fails is left out, so CompMD shows its fallback', async () => {
    const { fetcher } = web({ [B]: '[]' });
    const out = await withRemoteData(listing([A, B]), doc, fetcher);
    expect(Object.keys(out.remote ?? {})).toEqual([B]);
  });

  it('at most REMOTE_SOURCES_MAX sources are fetched', async () => {
    const urls = Array.from({ length: REMOTE_SOURCES_MAX + 3 }, (_, i) => `https://data.example/${i}.csv`);
    const { fetcher, fetched } = web(Object.fromEntries(urls.map((u) => [u, 'x'])));
    await withRemoteData(listing(urls), doc, fetcher);
    expect(fetched).toEqual(urls.slice(0, REMOTE_SOURCES_MAX));
  });

  it('a copy is used again until it is REMOTE_COPY_KEPT_MS old, then fetched anew; a failure is not kept', async () => {
    const { fetcher, fetched } = web({ [A]: 'x' });
    let now = 1000;
    await withRemoteData(listing([A, B]), doc, fetcher, () => now);
    now += REMOTE_COPY_KEPT_MS - 1;
    await withRemoteData(listing([A, B]), doc, fetcher, () => now);
    now += 1;
    await withRemoteData(listing([A]), doc, fetcher, () => now);
    expect(fetched).toEqual([A, B, B, A]);
  });
});

describe('fetching a remote source (ATM-1101)', () => {
  const response = (body: string, init: ResponseInit = {}) => new Response(body, init);

  it('without credentials or a referrer, following redirects, with its Content-Type', async () => {
    const fetcher = vi.fn(async () => response('a,b', { headers: { 'content-type': 'text/csv' } }));
    expect(await fetchRemote('https://data.example/a.csv', fetcher)).toEqual({ text: 'a,b', contentType: 'text/csv' });
    expect(fetcher).toHaveBeenCalledWith('https://data.example/a.csv', {
      credentials: 'omit',
      referrerPolicy: 'no-referrer',
      redirect: 'follow',
    });
  });

  it('no Content-Type is none: the URL’s extension decides', async () => {
    const out = await fetchRemote('https://data.example/a.csv', async () => response('a'));
    expect(out?.text).toBe('a');
  });

  it('a failure, an error status, or a copy too large, by its header or its body, is none', async () => {
    const big = 'x'.repeat(REMOTE_COPY_MAX_BYTES + 1);
    const cases: (typeof fetch)[] = [
      async () => {
        throw new TypeError('refused');
      },
      async () => response('gone', { status: 404 }),
      async () => response('a', { headers: { 'content-length': String(REMOTE_COPY_MAX_BYTES + 1) } }),
      async () => response(big),
    ];
    for (const fetcher of cases) expect(await fetchRemote('https://data.example/a.csv', fetcher)).toBeNull();
  });

  it('a copy at the limit is kept', async () => {
    const out = await fetchRemote('https://data.example/a.csv', async () =>
      response('x'.repeat(REMOTE_COPY_MAX_BYTES)),
    );
    expect(out?.text).toHaveLength(REMOTE_COPY_MAX_BYTES);
  });
});

describe('loading CompMD', () => {
  it('imports the served module once and initializes it, for every text', async () => {
    const init = vi.fn(async () => undefined);
    const importer = vi.fn<(url: string) => Promise<unknown>>(async () => ({
      init,
      OpenDocument: vi.fn(),
      createSandbox: vi.fn(),
    }));
    const [a, b] = await Promise.all([loadCompmd(importer), loadCompmd(importer)]);
    expect(a).toBe(b);
    expect(importer).toHaveBeenCalledTimes(1);
    expect(importer.mock.calls[0][0]).toMatch(new RegExp(`/assets/compmd/${version}/compmd\\.js$`));
    expect(init).toHaveBeenCalledTimes(1);
  });

  it('a failure is kept: the page shows texts as written until it is reloaded', async () => {
    const importer = vi.fn<(url: string) => Promise<unknown>>(async () => {
      throw new Error('404');
    });
    await expect(loadCompmd(importer)).rejects.toThrow('404');
    await expect(loadCompmd(importer)).rejects.toThrow('404');
    expect(importer).toHaveBeenCalledTimes(1);
  });
});

describe('what CompMD is given', () => {
  it('the task’s data is its fields and atm’s derived values, the effective priority winning', () => {
    const data = taskData({ ...task, priority: undefined });
    expect(data).toMatchObject({ id: 'T-7', name: 'Sign-in page', kind: 'todo', ready: true, priority: 'P1' });
    expect(data).not.toHaveProperty('derived');
  });

  it('the frontmatter declares the task as the one host source, and nothing else', () => {
    const text = frontmatter();
    expect(text.startsWith('---\n') && text.endsWith('\n---\n')).toBe(true);
    expect(JSON.parse(text.slice(4, -5))).toEqual({ md: { version: 1, data: [{ from: 'host:task', as: 'task' }] } });
    expect(FRONTMATTER_LINES).toBe(3);
  });

  it('the request: @compmd/vite’s (packs, ambient, policy), the text behind the frontmatter, the task', () => {
    const request = compmdRequest(base, '# Hello', task, new Date('2026-11-03T10:00:00Z'), 'Europe/Berlin');
    expect(request).toEqual({
      ...base,
      path: 'task.comp.md',
      files: { 'task.comp.md': frontmatter() + '# Hello' },
      now: '2026-11-03T10:00:00.000Z',
      tz: 'Europe/Berlin',
      host: { task: taskData(task) },
    });
    // Images and remote data from every origin, nothing asked (ATM-1062)
    expect(request.allowedOrigins).toBe('any');
    // The task's data is the dashboard's to give
    const overridden = compmdRequest({ ...base, host: { y: 1 } } as never, '', task);
    expect(Object.keys(overridden.host)).toEqual(['task']);
  });

  it('a text that is no task’s (Help, What’s new) gets no task: no host source, no host data', () => {
    const text = frontmatter(false);
    expect(JSON.parse(text.slice(4, -5))).toEqual({ md: { version: 1 } });
    expect(text.split('\n').length - 1).toBe(FRONTMATTER_LINES);
    const request = compmdRequest(base, '# Help', undefined);
    expect(request.files['task.comp.md']).toBe(text + '# Help');
    expect(request.host).toEqual({});
  });
});

describe('a text’s own frontmatter (ATM-1102)', () => {
  /** The fields of a frontmatter the dashboard wrote */
  const fieldsOf = (document: string) => JSON.parse(document.split('\n')[1]);
  const TASK = { from: 'host:task', as: 'task' };

  it('a text that starts with one: its fields read as YAML, and the text after it', () => {
    const own = ownFrontmatter(
      '---\ntitle: Sales\nmd:\n  import:\n    - from: "@comp-markdown/chart@1"\n---\n# Body\n',
    );
    expect(own).toEqual({
      fields: { title: 'Sales', md: { import: [{ from: '@comp-markdown/chart@1' }] } },
      body: '# Body\n',
    });
  });

  it('its forms: an empty one, a byte order mark, CRLF, trailing spaces, the text ending at it', () => {
    expect(ownFrontmatter('---\n---\nx')).toEqual({ fields: {}, body: 'x' });
    expect(ownFrontmatter(String.fromCharCode(0xfeff) + '---\na: 1\n---\nx')).toEqual({ fields: { a: 1 }, body: 'x' });
    expect(ownFrontmatter('---\r\na: 1\r\n---\r\nx')).toEqual({ fields: { a: 1 }, body: 'x' });
    expect(ownFrontmatter('--- \na: 1\n---  \nx')).toEqual({ fields: { a: 1 }, body: 'x' });
    expect(ownFrontmatter('---\na: 1\n---')).toEqual({ fields: { a: 1 }, body: '' });
  });

  it('none: no `---` first, a block never closed, a list or a scalar, YAML that doesn’t parse', () => {
    for (const text of [
      '# Title\n---\na: 1\n---\n',
      ' ---\na: 1\n---\n',
      '---\na: 1\n',
      '---\n- a\n- b\n---\n',
      '---\njust words\n---\n',
      '---\na: [1, 2\n---\n',
      '',
    ])
      expect(ownFrontmatter(text), JSON.stringify(text)).toBeNull();
  });

  it('YAML’s core schema: a date stays a string, so every value is JSON’s', () => {
    expect(ownFrontmatter('---\ndue: 2026-12-17\n---\n')?.fields).toEqual({ due: '2026-12-17' });
  });

  it('merged: the text’s fields, imports and data join the dashboard’s, the task first; the version is the dashboard’s', () => {
    const merged = frontmatter(true, {
      title: 'Sales',
      md: {
        version: 7,
        import: [{ from: '@comp-markdown/chart@1', names: ['chart'] }],
        data: [{ from: './s.csv', as: 's' }],
      },
    });
    expect(fieldsOf(merged)).toEqual({
      title: 'Sales',
      md: {
        version: 1,
        import: [{ from: '@comp-markdown/chart@1', names: ['chart'] }],
        data: [TASK, { from: './s.csv', as: 's' }],
      },
    });
    expect(merged.split('\n').length - 1).toBe(FRONTMATTER_LINES);
  });

  it('a text can’t replace `md.data.task`: its own entry named `task` is left out', () => {
    const merged = frontmatter(true, {
      md: {
        data: [
          { from: './fake.json', as: 'task' },
          { from: './s.csv', as: 's' },
        ],
      },
    });
    expect(fieldsOf(merged).md.data).toEqual([TASK, { from: './s.csv', as: 's' }]);
  });

  it('a text that is no task’s keeps its own data only; with none, no data at all', () => {
    expect(fieldsOf(frontmatter(false, { md: { data: [{ from: './s.csv', as: 's' }] } })).md).toEqual({
      version: 1,
      data: [{ from: './s.csv', as: 's' }],
    });
    expect(fieldsOf(frontmatter(false, { title: 'Help' }))).toEqual({ title: 'Help', md: { version: 1 } });
  });

  it('an `md` or `md.data` that isn’t what CompMD reads is the dashboard’s alone', () => {
    expect(fieldsOf(frontmatter(true, { md: 'nonsense' })).md).toEqual({ version: 1, data: [TASK] });
    expect(fieldsOf(frontmatter(true, { md: { data: 'x' } })).md).toEqual({ version: 1, data: [TASK] });
    expect(fieldsOf(frontmatter(false, { md: { data: 'x' } })).md).toEqual({ version: 1 });
  });

  it('the document CompMD is given: the merged frontmatter, then the text after its own; without one, as before', () => {
    expect(textDocument('---\ntitle: T\n---\n# Body')).toBe(frontmatter(true, { title: 'T' }) + '# Body');
    expect(textDocument('# Body')).toBe(frontmatter() + '# Body');
    expect(textDocument('---\n- a\n---\n# Body', false)).toBe(frontmatter(false) + '---\n- a\n---\n# Body');
    expect(compmdRequest(base, '---\ntitle: T\n---\nx', task).files['task.comp.md']).toBe(
      frontmatter(true, { title: 'T' }) + 'x',
    );
  });
});

describe('a Markdown document’s gutter: every line (T-406)', () => {
  const box = (y: number, height = 20, x = 0, width = 300) => ({ x, y, width, height });
  const brief = (rows: GutterRow[]) =>
    rows.map((r) => [r.from === r.to ? r.from : `${r.from}-${r.to}`, r.top, r.height, r.drawn]);

  it('a drawn line at its first box, as tall; the lines that draw nothing spread over the gaps, before and after', () => {
    // 1–3 frontmatter, 4 a heading, 5 blank, 6–7 a paragraph over two lines (7 wraps), 8 blank, 9 text, 10 blank
    const rows = gutterRows(
      [
        { line: 4, rects: [box(30, 30)] },
        { line: 6, rects: [box(80)] },
        { line: 7, rects: [box(100), box(120)] },
        { line: 9, rects: [box(160)] },
      ],
      10,
      { top: 0, bottom: 200 },
    );
    expect(brief(rows)).toEqual([
      [1, 0, 10, false],
      [2, 10, 10, false],
      [3, 20, 10, false],
      [4, 30, 30, true],
      [5, 60, 20, false],
      [6, 80, 20, true],
      [7, 100, 20, true],
      // after 7's last box (its wrapped second line), up to 9
      [8, 140, 20, false],
      [9, 160, 20, true],
      [10, 180, 20, false],
    ]);
  });

  it('lines that share a visual line share a row; a later line on its own box', () => {
    // 2 starts on 1's visual line (a soft break is a space); 3 starts where 2's second box is
    const rows = gutterRows(
      [
        { line: 1, rects: [box(0, 20, 0, 100)] },
        { line: 2, rects: [box(0, 20, 110, 190), box(20, 20, 0, 50)] },
        { line: 3, rects: [box(20, 20, 60, 100)] },
        { line: 4, rects: [box(40)] },
      ],
      4,
      { bottom: 60 },
    );
    expect(brief(rows)).toEqual([
      ['1-2', 0, 20, true],
      [3, 20, 20, true],
      [4, 40, 20, true],
    ]);
  });

  it('a box much taller than a line (a diagram) is numbered at its top, its own lines spread over the rest', () => {
    // 1 text, 2 blank, 3–7 a Mermaid block: its fence line draws the diagram, 4–7 nothing of their own, 8 text
    const rows = gutterRows(
      [
        { line: 1, rects: [box(0)] },
        { line: 3, rects: [box(40, 200)] },
        { line: 8, rects: [box(260)] },
      ],
      8,
      { bottom: 300 },
    );
    expect(brief(rows).slice(1, 4)).toEqual([
      [2, 20, 20, false],
      [3, 40, 20, true],
      // 4–7 over the diagram below its first line's height, to 8: 200 px for four lines
      [4, 60, 50, false],
    ]);
    expect(rows.at(-1)).toMatchObject({ from: 8, top: 260, drawn: true });
  });

  it('a line past the end, a repeat or an empty box is ignored; nothing drawn: every line spread over the page', () => {
    const rows = gutterRows(
      [
        { line: 2, rects: [box(10, 0)] },
        { line: 9, rects: [box(10)] },
      ],
      2,
      { bottom: 40 },
    );
    expect(brief(rows)).toEqual([
      [1, 0, 20, false],
      [2, 20, 20, false],
    ]);
    expect(gutterRows([], 0, { bottom: 10 })).toEqual([]);
  });
});

// Hakan, CR-228: lines crowded in a small gap (a frontmatter) had their numbers drawn on top of each other
describe('legibleRows', () => {
  const row = (from: number, top: number, height: number, drawn: boolean): GutterRow => ({
    from,
    to: from,
    top,
    height,
    drawn,
  });
  const shown = (rows: GutterRow[]) => legibleRows(rows, 18).map((r) => r.from);

  it('rows with room for their numbers are all shown', () => {
    expect(shown([row(1, 0, 20, true), row(2, 20, 20, false), row(3, 40, 20, true)])).toEqual([1, 2, 3]);
    expect(shown([])).toEqual([]);
  });

  it('crowded blank lines show their first, then the next with room', () => {
    // Lines 1–5 in 20px (a frontmatter): 4px each
    const crowded = [1, 2, 3, 4, 5].map((n) => row(n, (n - 1) * 4, 4, false));
    expect(shown([...crowded, row(6, 20, 20, false), row(7, 40, 20, false)])).toEqual([1, 6, 7]);
    // Nine of them over 36px: every fifth has room
    expect(shown([1, 2, 3, 4, 5, 6, 7, 8, 9, 10].map((n) => row(n, (n - 1) * 4, 4, false)))).toEqual([1, 6]);
  });

  it('a line that draws text takes the place of the blank ones it would cover', () => {
    const rows = [row(1, 0, 4, false), row(2, 4, 4, false), row(3, 8, 20, true), row(4, 28, 20, true)];
    expect(shown(rows)).toEqual([3, 4]);
    // A blank one with room before it stays
    expect(shown([row(1, 0, 20, false), row(2, 20, 4, false), row(3, 24, 20, true)])).toEqual([1, 3]);
  });
});

describe('a view’s document folder (ATM-898)', () => {
  const fileUrl = (path: string) => `/files?path=${path}`;

  it.each([
    ['img/a.png', 'docs/guide.md', '/files?path=docs/img/a.png'],
    ['./img/a.png', 'docs/guide.md', '/files?path=docs/img/a.png'],
    ['../logo.svg', 'docs/guide.md', '/files?path=logo.svg'],
    ['/branding/logo.png', 'docs/deep/guide.md', '/files?path=branding/logo.png'],
    ['img/a%20b.png', 'docs/guide.md', '/files?path=docs/img/a b.png'],
    ['img/a.png?raw#top', 'docs/guide.md', '/files?path=docs/img/a.png'],
    ['img/a.png', undefined, '/files?path=img/a.png'],
  ])('an image %s in %s resolves from its folder to the project file’s address', (to, from, url) => {
    expect(documentFolder(fileUrl, from).resolve(to, 'image')).toBe(url);
  });

  it('a font and a file param resolve the same way', () => {
    const folder = documentFolder(fileUrl, 'docs/guide.md');
    expect(folder.resolve('fonts/a.woff2', 'font')).toBe('/files?path=docs/fonts/a.woff2');
    expect(folder.resolve('data.csv', 'file')).toBe('/files?path=docs/data.csv');
  });

  it.each([['../../etc/passwd'], ['..'], ['a\\b.png'], ['%E0.png'], ['']])(
    'an image leaving the project or malformed (%s) loads nothing',
    (to) => {
      expect(documentFolder(fileUrl, 'docs/guide.md').resolve(to, 'image')).toBe(NOWHERE);
    },
  );

  it('an image the source has no address for loads nothing', () => {
    expect(documentFolder(() => null, 'docs/guide.md').resolve('img/a.png', 'image')).toBe(NOWHERE);
  });

  it('a relative link stays as written: the tree made a project’s documents viewer links', () => {
    expect(documentFolder(fileUrl, 'docs/guide.md').resolve('other.md', 'link')).toBe('other.md');
  });
});

describe('links', () => {
  it('a `#` link names a heading by its slug', () => {
    expect(slug('Statuses and kinds!')).toBe('statuses-and-kinds');
    expect(slug('  Running agents in parallel ')).toBe('running-agents-in-parallel');
  });
});

describe('the links CompMD renders', () => {
  /** What CompMD drew, faked: its links, found by the selector the unit asks for (dom.fakes.ts) */
  function rendered(...links: FakeLink[]) {
    const asked: string[] = [];
    const root = {
      querySelectorAll: (selector: string) => {
        asked.push(selector);
        return links;
      },
    };
    externalLinks(root as unknown as ParentNode);
    expect(asked).toEqual([LINK_SELECTOR]);
    return links;
  }
  const opensInNewTab = (link: FakeLink) =>
    link.getAttribute('target') === '_blank' && link.getAttribute('rel') === 'noopener noreferrer';

  // ATM-676 (audit D4): an image map's area and a diagram's SVG link are links too
  it('the links are HTML’s a and area and an SVG a, by href or xlink:href', () => {
    for (const part of ['a[href]', 'area[href]', 'a[*|href]']) expect(LINK_SELECTOR.split(', ')).toContain(part);
  });

  it('a link’s address: its href, else its xlink:href, trimmed; none is empty', () => {
    const href = (attributes: Record<string, string>) => hrefOf(new FakeLink(attributes) as unknown as Element);
    expect(href({ href: ' https://example.com ' })).toBe('https://example.com');
    expect(href({ 'xlink:href': 'https://old.example.com' })).toBe('https://old.example.com');
    expect(href({ href: '#a', 'xlink:href': '#b' })).toBe('#a');
    expect(href({})).toBe('');
  });

  it('the link a click is on: the closest one to what it landed on; none off a link or off an element', () => {
    vi.stubGlobal('Element', FakeLink);
    try {
      const link = new FakeLink({ href: 'https://example.com' });
      const span = new FakeLink({}, link);
      expect(linkAt(span as unknown as Element)).toBe(link);
      expect(span.closestAsked).toBe(LINK_SELECTOR);
      expect(linkAt(new FakeLink({}, null) as unknown as Element)).toBeNull();
      expect(linkAt(null)).toBeNull();
      expect(linkAt({} as EventTarget)).toBeNull();
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('an area and an SVG link open in a new tab as a link does', () => {
    const [area, svg] = rendered(
      new FakeLink({ href: 'https://example.com' }),
      new FakeLink({ 'xlink:href': 'https://example.com' }),
    );
    expect(opensInNewTab(area)).toBe(true);
    expect(opensInNewTab(svg)).toBe(true);
  });

  it('`#` links and links to the dashboard itself stay, to open here', () => {
    const links = rendered(new FakeLink({ href: '#routes' }), new FakeLink({ href: `${location.origin}/board` }));
    for (const link of links) expect(link.hasAttribute('target')).toBe(false);
  });

  it('a task link or anchor with a malformed % is no task and doesn’t throw (ATM-676, audit D9)', () => {
    expect(taskOfHref('#task=%E0')).toBeNull();
    expect(taskOfHref('#task=ATM-1')).toBe('ATM-1');
    expect(safeDecode('%E0%A4%A')).toBeNull();
    expect(safeDecode('a%20b')).toBe('a b');
  });

  it('web and mail links open in a new tab, without access to the page', () => {
    const links = rendered(new FakeLink({ href: 'https://example.com' }), new FakeLink({ href: 'mailto:a@b.c' }));
    for (const link of links) expect(opensInNewTab(link)).toBe(true);
  });

  it('a link to the dashboard itself opens in place: its address; any other one opens in a new tab', () => {
    const page = 'http://localhost:8765/projects/p2/list';
    expect(dashboardAddress('http://localhost:8765/projects/p1?doc=docs/x.md:L3', page)).toBe(
      '/projects/p1?doc=docs/x.md:L3',
    );
    expect(dashboardAddress('http://localhost:8765/board', page)).toBe('/board');
    // An old link (T-429): its new address
    expect(dashboardAddress('http://localhost:8765/#project=p1&doc=docs/x.md:L3', page)).toBe(
      '/projects/p1?doc=docs/x.md:L3',
    );
    expect(dashboardAddress('http://localhost:9999/projects/p1', page)).toBeNull(); // another server
    expect(dashboardAddress('http://localhost:8765/other#doc=x.md', page)).toBeNull(); // not a page of it
    expect(dashboardAddress('http://localhost:8765/api/projects', page)).toBeNull();
    expect(dashboardAddress('https://example.com/#doc=x.md', page)).toBeNull();
    expect(dashboardAddress('mailto:a@b.c', page)).toBeNull();
    expect(dashboardAddress('not a url', page)).toBeNull();
    // ATM-788: the app's page, on its own scheme (tauri://localhost on macOS, http://tauri.localhost elsewhere): its
    // links are its pages too; a link on another scheme or host isn't, nor one of the app's scheme from a served page
    const app = 'tauri://localhost/projects/p2/kanban';
    expect(dashboardAddress('tauri://localhost/projects/p2/reviews/CR-7', app)).toBe('/projects/p2/reviews/CR-7');
    expect(dashboardAddress('tauri://localhost/projects/p1?task=ATM-1', app)).toBe('/projects/p1?task=ATM-1');
    expect(dashboardAddress('http://tauri.localhost/projects/p1', 'http://tauri.localhost/projects/p2')).toBe(
      '/projects/p1',
    );
    expect(dashboardAddress('tauri://elsewhere/projects/p1', app)).toBeNull();
    expect(dashboardAddress('http://localhost/projects/p1', app)).toBeNull();
    expect(dashboardAddress('tauri://localhost/projects/p1', page)).toBeNull();
    expect(dashboardAddress('atm://localhost/projects/p1', 'atm://localhost/projects/p2')).toBeNull();
    // The page's own address by default
    const [design] = rendered(new FakeLink({ href: `${location.origin}${location.pathname}#doc=docs/x.md` }));
    expect(design.getAttribute('target')).toBeNull();
  });

  it('a # link stays, for the panel to scroll', () => {
    const [setup] = rendered(new FakeLink({ href: '#setup' }));
    expect(setup.getAttribute('href')).toBe('#setup');
    expect(setup.hasAttribute('target')).toBe(false);
  });
});
