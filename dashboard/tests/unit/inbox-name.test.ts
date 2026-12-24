import { describe, expect, it } from 'vitest';
import { itemName } from '../../src/lib/inbox-name';

describe('itemName', () => {
  it('an item by its name with its project’s key, else (an older atm) its ID', () => {
    expect(itemName({ id: 'IN-3', key: 'ATM-IN-3' })).toBe('ATM-IN-3');
    expect(itemName({ id: 'IN-3' })).toBe('IN-3');
  });
});
