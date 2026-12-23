import { describe, expect, it } from 'vitest';
import { API_VERSION } from '$generated/api';
import { apiFit, holdsChanges, machineChangesHeld, PAGE_CHANGES_HELD } from '../../src/lib/api-version';

// The change API's version (ATM-1196): whether a server's fits the page's, and what the page says when it doesn't
describe('apiFit', () => {
  it.each([
    ['1.2', '1.2', 'compatible'],
    ['1.3', '1.2', 'compatible'],
    ['1.1', '1.2', 'server-older'],
    ['1.9', '2.0', 'server-older'],
    ['2.0', '1.9', 'server-newer'],
    ['3.5', '1.0', 'server-newer'],
  ])('a server at %s, a page at %s: %s', (server, page, fit) => {
    expect(apiFit(server, page)).toBe(fit);
  });

  it('a server that says nothing, or not a version, is unknown', () => {
    for (const server of [null, undefined, 1, '', '1', '1.2.3', 'a.b', ' 1.0'])
      expect(apiFit(server, '1.0')).toBe('unknown');
    expect(apiFit('1.0', 'x')).toBe('unknown');
  });

  it('the page’s own is the build’s', () => {
    expect(apiFit(API_VERSION)).toBe('compatible');
  });
});

describe('holdsChanges', () => {
  it('only a server whose version doesn’t fit holds them', () => {
    expect(['compatible', 'server-older', 'server-newer', 'unknown'].map((f) => holdsChanges(f as never))).toEqual([
      false,
      true,
      true,
      false,
    ]);
  });
});

describe('what the page says', () => {
  it('a tab whose atm was updated, a machine older or newer', () => {
    expect(PAGE_CHANGES_HELD).toBe('atm was updated: reload to keep editing');
    expect(machineChangesHeld('box', 'server-older')).toBe('box runs an older atm: update it to make changes there.');
    expect(machineChangesHeld('box', 'server-newer')).toBe(
      'box runs a newer atm: update this app to make changes there.',
    );
  });
});
