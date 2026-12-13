// @vitest-environment jsdom
// The packs the build ships, pinned by the files in node_modules (`virtual:compmd` sets its registry up from the
// page's address, so this runs in jsdom)
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { sandbox } from 'virtual:compmd';
import compmdConfig from '../../compmd.config.json';

describe('the pack modules', () => {
  it('the Mermaid pack’s module is pinned by the hash of the file it ships (@compmd/vite, T-285)', () => {
    const mermaid = compmdConfig.packs['@comp-markdown/mermaid'].version;
    const found = (sandbox.modules as (place: object) => { path?: string; url?: string; integrity: string })({
      pack: '@comp-markdown/mermaid',
      version: mermaid,
      path: 'dist/mermaid.js',
    });
    expect(found.path ?? found.url).toMatch(new RegExp(`packs/@comp-markdown/mermaid@${mermaid}/dist/mermaid\\.js$`));
    const shipped = readFileSync(
      join(import.meta.dirname, '../../node_modules/@comp-markdown/mermaid/dist/mermaid.js'),
    );
    expect(found.integrity.split(/\s+/)).toContain(`sha384-${createHash('sha384').update(shipped).digest('base64')}`);
  });
});
