import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

// The dashboard's pages (T-429, ADR-003 §5): each address lib/address.ts knows as a page (isPagePath,
// tests/unit/address.test.ts) has its route file in src/routes/, at the root and again under a workspace's /w/<w>
const PAGES = [
  '+page.svelte',
  'projects/+page.svelte',
  'projects/[id]/+page.svelte',
  'projects/[id]/[tab=view]/+page.svelte',
  '[tab=overview]/+page.svelte',
  'projects/[id]/reviews/[review]/+page.svelte',
  'new/+page.svelte',
];

describe('the route files of the dashboard’s pages', () => {
  it.each([
    ['at the root', '../../src/routes/'],
    ['under /w/<w>', '../../src/routes/w/[workspace]/'],
  ])('%s, one for each page', (_, folder) => {
    for (const page of PAGES) expect(existsSync(new URL(folder + page, import.meta.url)), page).toBe(true);
  });
});
