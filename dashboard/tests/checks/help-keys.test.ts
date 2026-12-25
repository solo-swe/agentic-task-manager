import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { everywhereKeys, ownKeys } from '../../src/lib/app-keys';
import { pageKeys, type KeyRow } from '../../src/lib/reviews/keys';

const help = readFileSync(new URL('../../../docs/help.md', import.meta.url), 'utf8');
const row = (r: KeyRow) => `| ${r.keys.join(', ')} | ${r.does} |`;
const keysSection = help.slice(help.indexOf('### Keys'), help.indexOf('## The top bar'));

describe('Help’s Keys tables say what ? lists (docs/keyboard-shortcuts-design.md §3.6)', () => {
  it('the app’s own keys and those of every page, as on a Mac, in its first table', () => {
    for (const r of [...ownKeys(true, true), ...everywhereKeys()]) expect(keysSection).toContain(row(r));
  });

  it('a code review’s keys, as on a Mac, after “On a code review”', () => {
    const review = keysSection.slice(keysSection.indexOf('On a code review'));
    for (const r of pageKeys(true)) expect(review).toContain(row(r));
  });
});
