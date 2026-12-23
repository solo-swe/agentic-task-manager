// @vitest-environment node
// The request lib/compmd.ts builds, run through the real CompMD processor (the WebAssembly the dashboard ships):
// what task text may and may not do (docs/compmd-rendering-design.md §3, §3b).
import { readFileSync } from 'node:fs';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
// The page's address, which the runtime always has in a browser: virtual:compmd's registry proxy (ATM-897) is a path
// under the bundle, read against it, and Node has no page
vi.hoisted(() => {
  (globalThis as { location?: { href: string } }).location ??= { href: 'http://localhost:8765/' };
});
import { frontmatterOf, initSync, OpenDocument, process, sources } from '@compmd/processor';
import { request as base, sandbox } from 'virtual:compmd';
import {
  blocksIn,
  compmdRequest,
  documentRequest,
  FRONTMATTER_LINES,
  projectTree,
  taskOfHref,
  topBlocks,
  withDocumentFiles,
  withRemoteData,
  forgetRemoteCopies,
} from '../../src/lib/compmd';
import type { Task } from '../../src/lib/types';
import compmdConfig from '../../compmd.config.json';
import { derived } from './views';

const WASM = new URL('../../node_modules/@compmd/processor/pkg/compmd_wasm_bg.wasm', import.meta.url);

beforeAll(() => {
  initSync({ module: readFileSync(WASM) });
});

const task: Task = {
  id: 'T-7',
  name: 'Sign-in page',
  type: 'feature',
  status: 'todo',
  description: '',
  phase: 0,
  dependencies: ['T-5', 'T-6'],
  labels: ['ux'],
  derived: derived({ kind: 'todo', ready: false, waiting_for: ['T-6'], priority: 'P2' }),
};

const NOW = new Date('2026-11-03T10:00:00Z');
// The request as the served runtime gives it: @compmd/vite's, from compmd.config.json
const requestFor = (text: string, t: Task = task) => compmdRequest(base, text, t, NOW, 'UTC');
const run = (text: string, t: Task = task) => process(requestFor(text, t));
/** The text of every node in the expanded tree, in order */
function textOf(node: unknown): string {
  if (!node || typeof node !== 'object') return '';
  const n = node as { value?: unknown; children?: unknown[] };
  return (typeof n.value === 'string' ? n.value : '') + (n.children ?? []).map(textOf).join('');
}
const codes = (r: ReturnType<typeof run>) => r.diagnostics.map((d) => d.code);

/** The first source line of each top-level block of a tree, where it has an origin */
const firstLines = (tree: unknown) =>
  ((tree as { children?: { origin?: { start?: { line?: number } } }[] }).children ?? []).map(
    (n) => n.origin?.start?.line,
  );

describe('a document’s source lines (T-406: CompMD places each line from its origins)', () => {
  it('a document is processed with origins, a frontmatter counted, and projectTree keeps them', () => {
    const text =
      '---\ntitle: X\n---\n# Title\n\nA paragraph\nover two lines.\n\n- one\n- two\n\n```ts\nconst a = 1;\n```\n';
    const tree = new OpenDocument(documentRequest(base, 'docs/x.md', text, NOW, 'UTC')).expanded;
    expect(firstLines(tree)).toEqual([4, 6, 9, 12]);
    expect(firstLines(projectTree(tree))).toEqual(firstLines(tree));
  });

  it('task text is processed without them', () => {
    expect(firstLines(run('# Title\n\nText.').expanded)).toEqual([undefined, undefined]);
  });

  // ATM-593: task keys in a project's text link to their tasks, only those that are tasks
  it('a task key links to its task when it names one; another, inside a link or in code stays as written', () => {
    const tree = run('See ATM-12 and ZZZ-9, `ATM-12` in code, [ATM-12 here](https://x.example) and ~ATM-13.').expanded;
    const known = (key: string) => key === 'ATM-12' || key === '~ATM-13';
    const links: { url: string; text: string }[] = [];
    const walk = (node: unknown) => {
      const n = node as { type?: string; url?: string; children?: unknown[] };
      if (n.type === 'link') links.push({ url: n.url ?? '', text: textOf(n) });
      n.children?.forEach(walk);
    };
    walk(projectTree(tree, { taskKnown: known }));
    expect(links).toEqual([
      { url: '#task=ATM-12', text: 'ATM-12' },
      { url: 'https://x.example', text: 'ATM-12 here' },
      { url: '#task=~ATM-13', text: '~ATM-13' },
    ]);
    // The text reads the same
    expect(textOf(projectTree(tree, { taskKnown: known }))).toBe(textOf(tree));
    // Without taskKnown, no key is a link
    links.length = 0;
    walk(projectTree(tree));
    expect(links.map((l) => l.url)).toEqual(['https://x.example']);
    expect(taskOfHref('#task=ATM-12')).toBe('ATM-12');
    expect(taskOfHref('#doc=docs/x.md')).toBeNull();
  });

  // ATM-591: the rendered diff folds whole blocks: each one's lines, and a tree of only those reaching into a range
  it('its top-level blocks are their lines; a range keeps the blocks reaching into it, and every definition', () => {
    const text =
      '---\ntitle: X\n---\n# Title\n\nA paragraph\nover two lines, [a link][d].\n\n- one\n- two\n\n```ts\nconst a = 1;\n```\n\n[d]: https://example.com\n';
    const tree = new OpenDocument(documentRequest(base, 'docs/x.md', text, NOW, 'UTC')).expanded;
    expect(topBlocks(tree)).toEqual([
      { from: 4, to: 4 },
      { from: 6, to: 7 },
      { from: 9, to: 10 },
      { from: 12, to: 14 },
    ]);
    // Line 7 is in the paragraph: it whole, never part of it; and the definition it needs
    const kept = blocksIn(tree, [7, 7]) as { children: { type: string }[] };
    expect(kept.children.map((n) => n.type).filter((t) => t !== 'definition')).toEqual(['paragraph']);
    expect(kept.children.some((n) => n.type === 'definition')).toBe(true);
    expect(topBlocks(blocksIn(tree, [10, 12]))).toEqual([
      { from: 9, to: 10 },
      { from: 12, to: 14 },
    ]);
    expect(topBlocks(blocksIn(tree, [20, 30]))).toEqual([]);
    // Task text has no lines: no blocks
    expect(topBlocks(run('# Title\n\nText.').expanded)).toEqual([]);
  });
});

// ATM-1070: a document's data files, which the viewer reads from the project and gives the processor
describe('a document’s data files through the real processor', () => {
  const text =
    '---\nmd:\n  data:\n    - from: ./sales.csv\n      as: sales\n---\n' +
    '::: each {in=(md.data.sales) as=row}\n{{row.month}}: {{row.total}}\n::: /each\n';
  const project: Record<string, string> = { 'docs/sales.csv': 'month,total\nJan,12\nFeb,30\n' };
  const read = async (path: string) => project[path] ?? null;

  it('its frontmatter names them, and with them given it renders their rows, with no diagnostic', async () => {
    const asked = documentRequest(base, 'docs/report.md', text, NOW, 'UTC');
    const request = await withDocumentFiles({ frontmatterOf }, asked, read);
    expect(Object.keys(request.files)).toEqual(['docs/report.md', 'docs/sales.csv']);
    const document = new OpenDocument(request);
    try {
      expect(textOf(document.expanded)).toContain('Jan: 12');
      expect(textOf(document.expanded)).toContain('Feb: 30');
      expect(document.diagnostics.map((d: { code: string }) => d.code)).not.toContain('F026');
    } finally {
      document.free();
    }
  });

  it('without them, the source is missing (F026), as before', () => {
    const document = new OpenDocument(documentRequest(base, 'docs/report.md', text, NOW, 'UTC'));
    try {
      expect(document.diagnostics.map((d: { code: string }) => d.code)).toContain('F026');
      expect(textOf(document.expanded)).not.toContain('Jan');
    } finally {
      document.free();
    }
  });
});

// ATM-1102: task text with a frontmatter of its own, merged with the dashboard's, reads the project's files as a
// document does, and still has its task
describe('task text with its own frontmatter through the real processor', () => {
  const own =
    '---\ntitle: Sales\nmd:\n  data:\n    - from: data/sales.csv\n      as: sales\n---\n' +
    '# {{md.doc.title}} for {{md.data.task.id}}\n\n' +
    '::: each {in=(md.data.sales) as=row}\n{{row.month}}: {{row.total}}\n::: /each\n';
  const read = async (path: string) => (path === 'data/sales.csv' ? 'month,total\nJan,12\nFeb,30\n' : null);

  it('its data file is read from the project’s root and its rows render, beside its task and its own fields', async () => {
    const request = await withDocumentFiles({ frontmatterOf }, requestFor(own), read);
    expect(Object.keys(request.files)).toEqual(['task.comp.md', 'data/sales.csv']);
    const document = new OpenDocument(request);
    try {
      const shown = textOf(document.expanded);
      expect(shown).toContain('Sales for T-7');
      expect(shown).toContain('Jan: 12');
      expect(shown).toContain('Feb: 30');
      expect(document.diagnostics.map((d: { code: string }) => d.code)).not.toContain('F026');
    } finally {
      document.free();
    }
  });

  it('its own `task` entry is left out: `md.data.task` is still the task', () => {
    const r = run('---\nmd:\n  data:\n    - from: host:other\n      as: task\n---\nIt is {{md.data.task.id}}.\n');
    expect(textOf(r.expanded)).toContain('It is T-7.');
  });

  it('without its files given, the source is missing (F026) and the rest still renders', () => {
    const r = run(own);
    expect(r.diagnostics.map((d: { code: string }) => d.code)).toContain('F026');
    expect(textOf(r.expanded)).toContain('Sales for T-7');
  });
});

// ATM-1101: a document's remote data, which the viewer fetches for the processor (it fetches nothing)
describe('a document’s remote data through the real processor', () => {
  const URL_A = 'https://data.example/sales.csv';
  const text =
    `---\nmd:\n  data:\n    - from: ${URL_A}\n      as: sales\n---\n` +
    '::: each {in=(md.data.sales) as=row}\n{{row.month}}: {{row.total}}\n::: /each\n';
  const asked = () => documentRequest(base, 'docs/report.md', text, NOW, 'UTC');
  afterEach(() => forgetRemoteCopies());

  it('the processor lists its URL, every origin being allowed, and with its copy given it renders the rows', async () => {
    expect(compmdConfig.origins).toBe('any');
    const fetched: string[] = [];
    const fetcher = async (url: string) => {
      fetched.push(url);
      return { text: 'month,total\nJan,12\nFeb,30\n', contentType: 'text/csv' };
    };
    const request = await withRemoteData({ sources }, asked(), fetcher);
    expect(fetched).toEqual([URL_A]);
    const document = new OpenDocument(request);
    try {
      expect(textOf(document.expanded)).toContain('Jan: 12');
      expect(textOf(document.expanded)).toContain('Feb: 30');
      expect(document.diagnostics.map((d: { code: string }) => d.code)).not.toContain('F026');
    } finally {
      document.free();
    }
  });

  it('a fetch that fails leaves the source out: its data is null, the document still renders', async () => {
    const request = await withRemoteData({ sources }, asked(), async () => null);
    expect('remote' in request && Object.keys(request.remote as object)).toEqual([]);
    const document = new OpenDocument(request);
    try {
      expect(textOf(document.expanded)).not.toContain('Jan');
    } finally {
      document.free();
    }
  });

  it('task text lists none: it gets the dashboard’s frontmatter, never a remote source', async () => {
    const request = requestFor(`[x](${URL_A})`);
    expect(sources(request).remote).toEqual([]);
  });
});

describe('task text through the real processor', () => {
  it('plain Markdown and GFM render with no diagnostics', () => {
    const r = run('# Title\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n- [x] done\n- [ ] not yet\n\n~~old~~\n');
    expect(r.diagnostics).toEqual([]);
    expect(textOf(r.expanded)).toContain('Title');
  });

  it('md.data.task is the task, with atm’s derived values', () => {
    const r = run(
      'Task {{md.data.task.id}} is {{md.data.task.kind}} at {{md.data.task.priority}}, waiting for ' +
        ':value[its dependencies]{of=(md.list(md.data.task.waiting_for))}.',
    );
    expect(r.diagnostics).toEqual([]);
    expect(textOf(r.expanded)).toBe('Task T-7 is todo at P2, waiting for T-6.');
  });

  it('each runs over the task’s lists', () => {
    const r = run('::: each {in=(md.data.task.dependencies) as=d join=list}\n- {{d}}\n::: /each\n');
    expect(r.diagnostics).toEqual([]);
    expect(textOf(r.expanded)).toBe('T-5T-6');
  });

  it('a field the task doesn’t have is a diagnostic, not a crash', () => {
    const bare: Task = { id: 'T-1', name: 'x', type: 'feature', status: 'todo', description: '', phase: 0 };
    const r = run('{{md.data.task.name}} :value[none]{of=(md.list(md.data.task.waiting_for))}', bare);
    expect(textOf(r.expanded)).toContain('x');
    expect(r.diagnostics.every((d) => d.stage === 'evaluate')).toBe(true);
  });

  it('a frontmatter written in the task text is the text’s own (ATM-1102): read, not shown; what it names is asked for', () => {
    const text =
      '---\nmd:\n  data:\n    - from: https://example.com/x.json\n      as: x\n  import:\n    - from: "@kit/ui@1"\n      names: [card]\n---\n';
    const r = run(text);
    // Every origin is allowed (ATM-1062): the remote source is listed for the page to fetch, never refused
    expect(codes(r)).not.toContain('F028');
    expect(sources(requestFor(text)).remote).toEqual(['https://example.com/x.json']);
    // The pack it imports is one to resolve from the registry
    const { packs } = sources(requestFor(text));
    expect(packs).toHaveLength(1);
    expect(JSON.stringify(packs)).toContain('@kit/ui');
    expect(textOf(r.expanded)).not.toContain('https://example.com/x.json');
  });

  // The packs atm bundles (ATM-791): Mermaid, and the wireframe, card and columns packs
  const BUNDLED = [
    '@comp-markdown/mermaid',
    '@comp-markdown/wireframe',
    '@comp-markdown/card',
    '@comp-markdown/columns',
  ];

  // CompMD's basics (foldable, steps, tabs, tab), which every document gets without importing them (CompMD 0.15.0,
  // ATM-896): the sandbox's own components, trusted
  const BASICS = '@compmd/basics';

  it('only the task is host data; the bundled packs strict and ambient, with the basics; any pack importable', () => {
    const request = requestFor('');
    expect(Object.keys(request.host)).toEqual(['task']);
    expect(request.policy).toMatchObject({
      // CompMD's default (ATM-897): a document imports any pack, the ones atm doesn't bundle from the registry
      imports: 'any',
      packs: Object.fromEntries(BUNDLED.map((pack) => [pack, { level: 'strict' }])),
    });
    // Beside them only the player and post embeds' own trust (the next test)
    const packs = Object.keys((request.policy as { packs: object }).packs);
    expect(packs.filter((pack) => !pack.startsWith('@comp-markdown/embed-')).sort()).toEqual([...BUNDLED].sort());
    expect([...(request.ambient ?? [])].sort()).toEqual([...BUNDLED, BASICS].sort());
  });

  // CompMD 1.2.0's embeds open as the page draws unless a host says `confirm`; atm keeps that default (the user's
  // decision, CR-430), which gives the player and post packs trust of their own in the policy (ATM-1095)
  it('the player and post embeds open as the page draws', () => {
    expect(compmdConfig).not.toHaveProperty('embeds');
    const packs = Object.keys((requestFor('').policy as { packs: object }).packs);
    expect(packs.filter((pack) => pack.startsWith('@comp-markdown/embed-')).sort()).toEqual(
      ['bluesky', 'instagram', 'soundcloud', 'spotify', 'vimeo', 'x', 'youtube'].map(
        (name) => `@comp-markdown/embed-${name}`,
      ),
    );
  });

  // ATM-1062: images and remote data from every origin, nothing asked (the user's decision; docs/security-architecture.md)
  it('every origin is allowed, for task text and documents alike, and given to the sandbox', () => {
    expect(compmdConfig.origins).toBe('any');
    expect(requestFor('').allowedOrigins).toBe('any');
    expect(documentRequest(base, 'docs/x.md', '', NOW, 'UTC').allowedOrigins).toBe('any');
    expect((sandbox as { origins?: { configured?: unknown } }).origins?.configured).toBe('any');
    // The rest of the policy is as it was: no data source but the task, the bundled packs strict
    expect(requestFor('').policy).toMatchObject({ imports: 'any' });
    expect(run('![a](https://images.example/a.png)').diagnostics).toEqual([]);
  });

  it('tabs render from the basics without importing them (ATM-896)', () => {
    const document = new OpenDocument(
      requestFor('::: tabs\n::: tab {label=One}\nfirst\n::: /tab\n::: tab {label=Two}\nsecond\n::: /tab\n::: /tabs\n'),
    );
    try {
      expect(document.diagnostics.filter((d) => d.severity === 'error')).toEqual([]);
      // For the sandbox, which draws them with its own code
      expect(document.components).toMatchObject([
        { name: 'tab', pack: BASICS, trust: { level: 'trusted' } },
        { name: 'tabs', pack: BASICS, trust: { level: 'trusted' } },
      ]);
    } finally {
      document.free();
    }
  });

  it('a wireframe block is the ambient wireframe pack’s component: a strict built module (ATM-791)', () => {
    const document = new OpenDocument(
      requestFor('```wireframe {alt="A Save button"}\nwindow "Settings":\n  button "Save" primary\n```\n'),
    );
    try {
      expect(document.diagnostics.filter((d) => d.severity === 'error')).toEqual([]);
      expect(document.components).toMatchObject([
        {
          name: 'wireframe',
          trust: { level: 'strict' },
          module: {
            pack: '@comp-markdown/wireframe',
            version: compmdConfig.packs['@comp-markdown/wireframe'].version,
            path: 'dist/wireframe.js',
          },
        },
      ]);
    } finally {
      document.free();
    }
  });

  it('a card and columns are the ambient packs’ no-code components: expanded in the text, no code to run (ATM-791)', () => {
    const text =
      '::: card\n### The harbor\n\nA walk along the quay.\n\n:: #footer\nRead the walk\n::: /card\n\n' +
      '::: columns {split=wide-end}\n**Ingredients**\n\n:: #end\n**Method**\n::: /columns\n';
    const document = new OpenDocument(requestFor(text));
    try {
      expect(document.diagnostics.filter((d) => d.severity === 'error')).toEqual([]);
      // Nothing for the sandbox: they are CompMD definitions, drawn as boxes in the page
      expect(document.components).toEqual([]);
      expect(textOf(document.expanded)).toBe('The harborA walk along the quay.Read the walkIngredientsMethod');
    } finally {
      document.free();
    }
  });

  it('a mermaid block is the ambient Mermaid pack’s component: a strict built module (T-285)', () => {
    const document = new OpenDocument(requestFor('```mermaid {alt="A then B"}\ngraph LR; A --> B\n```\n'));
    try {
      expect(document.diagnostics.filter((d) => d.severity === 'error')).toEqual([]);
      expect(document.components).toMatchObject([
        {
          name: 'mermaid',
          trust: { level: 'strict' },
          module: {
            pack: '@comp-markdown/mermaid',
            // As the build configuration pins it
            version: compmdConfig.packs['@comp-markdown/mermaid'].version,
            path: 'dist/mermaid.js',
          },
        },
      ]);
    } finally {
      document.free();
    }
  });

  it('task text imports nothing: a frontmatter it writes is text after the dashboard’s own', () => {
    // A name no bundled pack has (`card` is the card pack's since ATM-791); a project's documents import (ATM-897)
    const r = run(
      '---\nmd:\n  import:\n    - from: "@kit/ui@1"\n      names: [kit-badge]\n---\n:: kit-badge[a badge]\n',
    );
    expect(textOf(r.expanded)).toContain('a badge');
  });

  it('a component the text defines itself goes to the sandbox as CompMD gives it, which runs it strict', () => {
    const text =
      '```jsx component=mine\nexport default function Mine() { return <b>x</b>; }\n```\n\n:: mine[the fallback]\n';
    const document = new OpenDocument(requestFor(text));
    try {
      expect(document.components).toMatchObject([{ name: 'mine', trust: { level: 'strict' } }]);
    } finally {
      document.free();
    }
  });

  it('a pack’s component is given to the sandbox only when the text uses it (CompMD 0.9.0)', () => {
    const uses = new OpenDocument(requestFor('```mermaid\ngraph TD; A-->B\n```\n'));
    const plain = new OpenDocument(requestFor('Just text.\n'));
    try {
      expect(uses.components.map((c) => c.name)).toEqual(['mermaid']);
      expect(plain.components).toEqual([]);
    } finally {
      uses.free();
      plain.free();
    }
  });

  it('a component that doesn’t exist shows its fallback, with a diagnostic', () => {
    const r = run(':: chart[Sales went up] {rows=(md.data.task.labels)}\n');
    expect(textOf(r.expanded)).toContain('Sales went up');
    expect(r.diagnostics.length).toBeGreaterThan(0);
  });

  it('projectTree changes nothing else: images, links and raw HTML stay as CompMD gave them, for it to render', () => {
    const tree = run(
      '![a chart](https://example.com/c.png) ![ref][r] <img src="https://example.com/x.png"> <kbd>K</kbd> ' +
        '[site](https://example.com) [mail](mailto:a@b.c) [rel](../api/projects)\n\n[r]: https://example.com/r.png\n',
    ).expanded;
    expect(projectTree(tree)).toEqual(tree);
  });

  it('projectTree for a project’s text: a relative link opens the viewer, an image stays for the view to resolve', () => {
    const tree = projectTree(
      run(
        '[design](docs/x.md#L3) [out](../../etc) [site](https://example.com) ![flow](img/f.png) ![far](https://e.com/a.png)\n',
      ).expanded,
      {
        docLink: (url) => (url.startsWith('docs/') ? `#doc=${url.split('#')[0]}` : null),
      },
    );
    const urls: string[] = [];
    const walk = (node: { type: string; url?: string; children?: unknown[] }) => {
      if (node.url) urls.push(`${node.type} ${node.url}`);
      (node.children as (typeof node)[] | undefined)?.forEach(walk);
    };
    walk(tree as never);
    // What docLink doesn't resolve stays as written, for CompMD; a relative image is the view's (documentFolder)
    expect(urls).toEqual([
      'link #doc=docs/x.md',
      'link ../../etc',
      'link https://example.com',
      'image img/f.png',
      'image https://e.com/a.png',
    ]);
  });

  it('diagnostics give lines in the document: the text’s line plus the frontmatter’s', () => {
    const r = run('fine\n\n{{md.nothing.here}}\n');
    const unknown = r.diagnostics.find((d) => d.code === 'F014');
    expect(unknown?.range.start.line).toBe(FRONTMATTER_LINES + 3);
  });
});
