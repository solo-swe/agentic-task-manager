// @vitest-environment node
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const lib = path.resolve(import.meta.dirname, '../../src');
const files = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? files(path.join(dir, e.name)) : [path.join(dir, e.name)],
  );

const ALLOWED = [
  'details/DetailPanel.svelte: div.detail-overlay',
  'documents/CompMd.svelte: div.compmd',
  'documents/DocumentViewer.svelte: div.doc-body',
];

interface Tag {
  name: string;
  attrs: string;
  content: string;
}

function tags(source: string): Tag[] {
  const markup = source.replace(/<(script|style)\b[\s\S]*?<\/\1>/g, '').replace(/<!--[\s\S]*?-->/g, '');
  const found: Tag[] = [];
  for (let i = markup.indexOf('<'); i >= 0; i = markup.indexOf('<', i + 1)) {
    const name = /^<([a-z][\w-]*)/.exec(markup.slice(i))?.[1];
    if (!name) continue;
    let depth = 0;
    let quote = '';
    let end = i + name.length + 1;
    for (; end < markup.length; end++) {
      const c = markup[end];
      if (quote) quote = c === quote ? '' : quote;
      else if (c === '"' || c === "'") quote = depth ? '' : c;
      else if (c === '{') depth++;
      else if (c === '}') depth--;
      else if (c === '>' && depth === 0) break;
    }
    const attrs = markup.slice(i + name.length + 1, end);
    const close = name === 'button' ? markup.indexOf('</button>', end) : -1;
    found.push({ name, attrs, content: close > 0 ? markup.slice(end + 1, close) : '' });
  }
  return found;
}

const classOf = (attrs: string) => /\bclass="([\w-]+)/.exec(attrs)?.[1] ?? '';

describe('controls are controls (T-434)', () => {
  it('reads the tags, attributes with arrows included (the check itself)', () => {
    const read = tags(
      '<div class="a" onclick={() => x > 1}><button aria-label="Close"><Icon name="x" /></button></div>',
    );
    expect(read.map((t) => t.name)).toEqual(['div', 'button']);
    expect(read[0].attrs).toContain('onclick');
    expect(read[1].content).toBe('<Icon name="x" />');
  });

  for (const file of files(lib).filter((f) => f.endsWith('.svelte'))) {
    const rel = path
      .relative(lib, file)
      .replace(/^lib[\\/]/, '')
      .replaceAll('\\', '/');
    it(rel, () => {
      const all = tags(readFileSync(file, 'utf8'));
      const keyboardControl = (attrs: string) =>
        /\brole="button"/.test(attrs) && /\btabindex="0"/.test(attrs) && /\bonkeydown=/.test(attrs);
      const clicked = all
        .filter((t) => (t.name === 'div' || t.name === 'span') && /\bonclick=/.test(t.attrs))
        .filter((t) => !keyboardControl(t.attrs))
        .map((t) => `${rel}: ${t.name}.${classOf(t.attrs)}`)
        .filter((at) => !ALLOWED.includes(at));
      expect(clicked).toEqual([]);
      const unnamed = all
        .filter((t) => t.name === 'button' && /^\s*(<Icon\b[^>]*\/>|&times;|×)\s*$/.test(t.content))
        .filter((t) => !/\baria-label=/.test(t.attrs))
        .map((t) => `${rel}: button.${classOf(t.attrs)}`);
      expect(unnamed).toEqual([]);
    });
  }
});
