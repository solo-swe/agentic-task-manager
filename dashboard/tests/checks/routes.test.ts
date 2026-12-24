import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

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
