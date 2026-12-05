// @vitest-environment node
// The request lib/compmd.ts builds, run through the real CompMD processor (the WebAssembly the dashboard ships):
// what task text may and may not do (docs/compmd-rendering-design.md §3, §3b).
import { readFileSync } from 'node:fs';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync, OpenDocument, process } from '@compmd/processor';
import { request as base } from 'virtual:compmd';
import {
  blocksIn,
  compmdRequest,
  documentRequest,
  FRONTMATTER_LINES,
  packComponents,
  safeTree,
  taskOfHref,
  topBlocks,
} from '../../src/lib/compmd';
import type { Task } from '../../src/lib/types';
import compmdConfig from '../../compmd.config.json';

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
  derived: { kind: 'todo', ready: false, waiting_for: ['T-6'], priority: 'P2', archived: false },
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
  it('a document is processed with origins, a frontmatter counted, and safeTree keeps them', () => {
    const text =
      '---\ntitle: X\n---\n# Title\n\nA paragraph\nover two lines.\n\n- one\n- two\n\n```ts\nconst a = 1;\n```\n';
    const tree = new OpenDocument(documentRequest(base, 'docs/x.md', text, NOW, 'UTC')).expanded;
    expect(firstLines(tree)).toEqual([4, 6, 9, 12]);
    expect(firstLines(safeTree(tree))).toEqual(firstLines(tree));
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
    walk(safeTree(tree, { taskKnown: known }));
    expect(links).toEqual([
      { url: '#task=ATM-12', text: 'ATM-12' },
      { url: 'https://x.example', text: 'ATM-12 here' },
      { url: '#task=~ATM-13', text: '~ATM-13' },
    ]);
    // The text reads the same
    expect(textOf(safeTree(tree, { taskKnown: known }))).toBe(textOf(tree));
    // Without taskKnown, no key is a link
    links.length = 0;
    walk(safeTree(tree));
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

  it('a frontmatter written in the task text is only text: it can’t import data, packs or files', () => {
    const r = run(
      '---\nmd:\n  data:\n    - from: https://example.com/x.json\n      as: x\n  import:\n    - from: "@kit/ui@1"\n      names: [card]\n---\n',
    );
    expect(codes(r)).not.toContain('F028');
    expect(textOf(r.expanded)).toContain('https://example.com/x.json');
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

  it('only the task is host data, no origin is allowed, and only the listed packs, strict, ambient, with the basics', () => {
    const request = requestFor('');
    expect(Object.keys(request.host)).toEqual(['task']);
    expect(request.allowedOrigins).toEqual([]);
    expect(request.policy).toMatchObject({
      imports: 'listed',
      packs: Object.fromEntries(BUNDLED.map((pack) => [pack, { level: 'strict' }])),
    });
    expect(Object.keys((request.policy as { packs: object }).packs).sort()).toEqual([...BUNDLED].sort());
    expect([...(request.ambient ?? [])].sort()).toEqual([...BUNDLED, BASICS].sort());
  });

  it('tabs render from the basics without importing them (ATM-896)', () => {
    const document = new OpenDocument(
      requestFor('::: tabs\n::: tab {label=One}\nfirst\n::: /tab\n::: tab {label=Two}\nsecond\n::: /tab\n::: /tabs\n'),
    );
    try {
      expect(document.diagnostics.filter((d) => d.severity === 'error')).toEqual([]);
      expect(document.components.map((c) => (c as { name: string }).name)).toEqual(
        expect.arrayContaining(['tabs', 'tab']),
      );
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
      expect(packComponents(document.components)).toMatchObject([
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
      expect(packComponents(document.components)).toEqual([]);
      expect(textOf(document.expanded)).toBe('The harborA walk along the quay.Read the walkIngredientsMethod');
    } finally {
      document.free();
    }
  });

  it('a mermaid block is the ambient Mermaid pack’s component: a strict built module (T-285)', () => {
    const document = new OpenDocument(requestFor('```mermaid {alt="A then B"}\ngraph LR; A --> B\n```\n'));
    try {
      expect(document.diagnostics.filter((d) => d.severity === 'error')).toEqual([]);
      expect(packComponents(document.components)).toMatchObject([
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

  it('a pack the configuration doesn’t list can’t be imported, even from the text', () => {
    // A name no bundled pack has (`card` is the card pack's since ATM-791)
    const r = run(
      '---\nmd:\n  import:\n    - from: "@kit/ui@1"\n      names: [kit-badge]\n---\n:: kit-badge[a badge]\n',
    );
    expect(textOf(r.expanded)).toContain('a badge');
  });

  it('a component the text defines itself is never given to the sandbox: its code never runs (R5)', () => {
    const text =
      '```jsx component=evil\nexport default function Evil() { return <b>x</b>; }\n```\n\n:: evil[the fallback]\n';
    const document = new OpenDocument(requestFor(text));
    try {
      expect(document.components.map((c) => c.name)).toContain('evil');
      // Not given to the sandbox; and since CompMD 0.9.0 the pack's own components are listed only when the text uses
      // them, so this text gives the sandbox nothing at all
      expect(packComponents(document.components).map((c) => c.name)).toEqual([]);
    } finally {
      document.free();
    }
  });

  it('a pack’s component is given to the sandbox only when the text uses it (CompMD 0.9.0)', () => {
    const uses = new OpenDocument(requestFor('```mermaid\ngraph TD; A-->B\n```\n'));
    const plain = new OpenDocument(requestFor('Just text.\n'));
    try {
      expect(packComponents(uses.components).map((c) => c.name)).toEqual(['mermaid']);
      expect(packComponents(plain.components)).toEqual([]);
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

  it('safeTree: images from anywhere but data: show their text; links atm wouldn’t follow become text', () => {
    const tree = safeTree(
      run(
        '![a chart](https://example.com/c.png) ![ref][r] <img src="https://example.com/x.png"> ' +
          '![dot](data:image/png;base64,iVBORw0KGgo=) [ok](https://example.com) [bad](javascript:alert(1)) ' +
          '[rel](../api/projects)\n\n[r]: https://example.com/r.png\n',
      ).expanded,
    );
    const types: string[] = [];
    const urls: string[] = [];
    const walk = (node: { type: string; url?: string; children?: unknown[] }) => {
      types.push(node.type);
      if (node.url && node.type !== 'definition') urls.push(node.url);
      (node.children as (typeof node)[] | undefined)?.forEach(walk);
    };
    walk(tree as never);
    expect(types).not.toContain('imageReference');
    expect(urls).toEqual(['data:image/png;base64,iVBORw0KGgo=', 'https://example.com']);
    const text = textOf(tree);
    expect(text).toContain('a chart');
    expect(text).toContain('ref');
    expect(text).toContain('<img src="https://example.com/x.png">');
    expect(text).toContain('bad');
    expect(text).toContain('rel');
  });

  // ATM-676 (audit D4): defense in depth, as CompMD shows other tags as text itself
  it('safeTree: raw HTML is kept only for CompMD’s own tags, without attributes that run, style or load; any other is text', () => {
    const htmlOf = (text: string) => {
      const kept: string[] = [];
      const walk = (node: { type: string; value?: string; children?: unknown[] }) => {
        if (node.type === 'html') kept.push(String(node.value));
        (node.children as (typeof node)[] | undefined)?.forEach(walk);
      };
      walk(safeTree(run(text).expanded) as never);
      return kept;
    };
    for (const kept of ['<kbd>K</kbd>', 'a<br>b', 'x<sub>2</sub>', '<a href="https://example.com">s</a>'])
      expect(htmlOf(`Press ${kept} now.`).length, kept).toBeGreaterThan(0);
    expect(htmlOf('<details open>\n<summary>More</summary>\n\nHidden.\n\n</details>\n').length).toBeGreaterThan(0);
    for (const text of [
      '<area href="javascript:alert(1)">',
      '<map name="m"><area href="https://evil.example" shape="rect"></map>',
      '<div style="position:fixed;inset:0">cover</div>',
      '<img src="https://example.com/x.png">',
      // (inline, each tag is a node of its own: an `<a href>` inside would be a raw link, which secureLinks checks)
      '<svg onload="alert(1)"><text>x</text></svg>',
      '<kbd onclick="alert(1)">K</kbd>',
      '<sup style="font-size:9em">big</sup>',
      '<iframe src="https://example.com"></iframe>',
    ]) {
      // No opening tag is left (a lone closing one, `</kbd>`, opens nothing)
      expect(
        htmlOf(`See ${text} here.`).filter((h) => !/^<\//.test(h)),
        text,
      ).toEqual([]);
      expect(textOf(safeTree(run(`See ${text} here.`).expanded)), text).toContain(text.slice(0, 5));
    }
  });

  it('safeTree for a project’s text: a relative link opens the viewer, a relative image loads from this server', () => {
    const tree = safeTree(
      run(
        '[design](docs/x.md#L3) [out](../../etc) [site](https://example.com) ![flow](img/f.png) ![far](https://e.com/a.png)\n',
      ).expanded,
      {
        docLink: (url) => (url.startsWith('docs/') ? `#doc=${url.split('#')[0]}` : null),
        localImage: (url) => (url.startsWith('img/') ? `api/files?path=${url}` : null),
      },
    );
    const urls: string[] = [];
    const walk = (node: { type: string; url?: string; children?: unknown[] }) => {
      if (node.url) urls.push(`${node.type} ${node.url}`);
      (node.children as (typeof node)[] | undefined)?.forEach(walk);
    };
    walk(tree as never);
    expect(urls).toEqual(['link #doc=docs/x.md', 'link https://example.com', 'image api/files?path=img/f.png']);
    expect(textOf(tree)).toContain('out');
    expect(textOf(tree)).toContain('far');
  });

  it('diagnostics give lines in the document: the text’s line plus the frontmatter’s', () => {
    const r = run('fine\n\n{{md.nothing.here}}\n');
    const unknown = r.diagnostics.find((d) => d.code === 'F014');
    expect(unknown?.range.start.line).toBe(FRONTMATTER_LINES + 3);
  });
});
