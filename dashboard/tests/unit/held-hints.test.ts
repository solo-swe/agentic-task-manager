import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { BLINK_MS, blinkEntry, heldHints } from '../../src/lib/held-hints.svelte';

describe('a number blinking once (ATM-1323)', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    vi.runAllTimers();
    vi.useRealTimers();
  });

  it('the entry’s number shows for its time, then goes', () => {
    blinkEntry('t1');
    expect(heldHints.blinking).toBe('t1');
    vi.advanceTimersByTime(BLINK_MS - 1);
    expect(heldHints.blinking).toBe('t1');
    vi.advanceTimersByTime(1);
    expect(heldHints.blinking).toBeNull();
  });

  it('another blink before it ends: that entry’s, for its whole time', () => {
    blinkEntry('t1');
    vi.advanceTimersByTime(BLINK_MS - 100);
    blinkEntry('t2');
    expect(heldHints.blinking).toBe('t2');
    vi.advanceTimersByTime(BLINK_MS - 1);
    expect(heldHints.blinking).toBe('t2');
    vi.advanceTimersByTime(1);
    expect(heldHints.blinking).toBeNull();
  });
});
