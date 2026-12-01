import { describe, expect, it } from 'vitest';
import { itemName } from '../../src/lib/inbox-name';

// How an inbox item is named to people (lib/inbox-name.ts, ATM-831)
describe('itemName', () => {
  it('an item by its name with its project’s key, else (an older atm) its ID', () => {
    expect(itemName({ id: 'IN-3', key: 'ATM-IN-3' })).toBe('ATM-IN-3');
    expect(itemName({ id: 'IN-3' })).toBe('IN-3');
  });
});
