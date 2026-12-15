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
  gutterRows,
  hrefOf,
  legibleRows,
  LINK_SELECTOR,
  linkAt,
  loadCompmd,
  NOWHERE,
  resetCompmd,
  safeDecode,
  sandboxOptions,
  slug,
  taskData,
  taskOfHref,
  withRegistryPacks,
  type GutterRow,
} from '../../src/lib/compmd';
import type { Task } from '../../src/lib/types';
import compmdConfig from '../../compmd.config.json';
import { FakeLink } from './dom.fakes';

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
  derived: { kind: 'todo', ready: true, waiting_for: [], priority: 'P1', archived: false },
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
