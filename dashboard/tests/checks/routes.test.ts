import { readdirSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const ROUTES = new URL('../../src/routes/', import.meta.url);
const WORKSPACE = 'w/[workspace]/';

const pages = readdirSync(ROUTES, { recursive: true, encoding: 'utf8' })
  .map((file) => file.replaceAll('\\', '/'))
  .filter((file) => file.endsWith('+page.svelte'));
const root = pages.filter((page) => !page.startsWith(WORKSPACE)).sort();
const underWorkspace = pages
  .filter((page) => page.startsWith(WORKSPACE))
  .map((page) => page.slice(WORKSPACE.length))
  .sort();

describe('the route files of the dashboard’s pages', () => {
  it('every page also under /w/<w>, and none only there (lib/address.ts reads the workspace as a prefix)', () => {
    expect(underWorkspace).toEqual(root);
  });

  it('the pages atm has', () => {
    for (const page of ['+page.svelte', 'projects/[id]/[tab=view]/+page.svelte', 'all/+page.svelte'])
      expect(root).toContain(page);
  });
});
