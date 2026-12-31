import { describe, expect, it } from 'vitest';
import type { StoreSwitch } from '$generated/api';
import { storeSwitchLine } from '../../src/lib/store-switch';

const to = { store: 'laterdb', reviews: 'vaults' };

describe('a store switch this clone cannot follow yet', () => {
  it.each<[string, StoreSwitch, string]>([
    [
      'a task store this atm lacks',
      { to, part: 'tasks', needs: { kind: 'needs_atm' } },
      'This project moved to laterdb: update atm to follow it.',
    ],
    [
      'a review store this atm lacks',
      { to, part: 'reviews', needs: { kind: 'needs_atm' } },
      'This project moved to vaults: update atm to follow it.',
    ],
    [
      'a step only the user can take',
      { to, part: 'tasks', needs: { kind: 'needs_user', step: 'sign in with `cloud login`' } },
      'This project moved to laterdb: sign in with `cloud login` to follow it.',
    ],
  ])('%s should say where the project moved and what to do', (_, waiting, said) => {
    expect(storeSwitchLine(waiting)).toBe(said);
  });
});
