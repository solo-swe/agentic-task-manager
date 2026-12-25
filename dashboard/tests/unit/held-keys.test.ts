import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  entryKeyLabel,
  HINT_DELAY_MS,
  hintOf,
  onMac,
  tabKeyLabel,
  tabKeys,
  tabNumberOf,
  watchHeldKeys,
  type HintTarget,
} from '../../src/lib/held-keys';

const NONE = { metaKey: false, ctrlKey: false, altKey: false, shiftKey: false };
type Mods = Partial<typeof NONE>;

describe('the platform', () => {
  it.each([
    ['Mozilla/5.0 (Macintosh; Intel Mac OS X 14_5) AppleWebKit/605.1.15', true],
    ['Mozilla/5.0 (iPad; CPU OS 17_0 like Mac OS X)', true],
    ['Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36', false],
    ['Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36', false],
  ])('%s: a Mac %s', (agent, mac) => {
    expect(onMac(agent)).toBe(mac);
  });
});

describe('what holding the modifiers numbers (§3.5, §3.7)', () => {
  it.each<[string, Mods, boolean, HintTarget | null]>([
    ['Meta', { metaKey: true }, true, 'entries'],
    ['Alt', { metaKey: true, altKey: true }, true, 'tabs'],
    ['Meta', { metaKey: true, altKey: true }, true, 'tabs'],
    ['Control', { ctrlKey: true }, true, null],
    ['Alt', { altKey: true }, true, null],
    ['Shift', { metaKey: true, shiftKey: true }, true, null],
    ['Control', { ctrlKey: true }, false, 'entries'],
    ['Shift', { ctrlKey: true, shiftKey: true }, false, 'tabs'],
    ['Alt', { altKey: true }, false, null],
    ['Alt', { ctrlKey: true, altKey: true }, false, null],
    ['Meta', { metaKey: true }, false, null],
    ['Shift', { shiftKey: true }, false, null],
  ])('%s with %j, a Mac %s: %s', (key, mods, mac, target) => {
    expect(hintOf({ key, ...NONE, ...mods }, mac)).toBe(target);
  });

  it('a key that isn’t a modifier numbers nothing, whatever is held with it', () => {
    expect(hintOf({ key: 'c', ...NONE, metaKey: true }, true)).toBeNull();
    expect(hintOf({ key: '1', ...NONE, ctrlKey: true }, false)).toBeNull();
  });
});

describe('the tab bar’s number a key asks for', () => {
  it.each<[string, Mods, boolean, number | null]>([
    ['Digit1', { metaKey: true, altKey: true }, true, 1],
    ['Digit9', { metaKey: true, altKey: true }, true, 9],
    ['Digit2', { ctrlKey: true, shiftKey: true }, false, 2],
    ['Digit0', { ctrlKey: true, shiftKey: true }, false, null],
    ['KeyA', { ctrlKey: true, shiftKey: true }, false, null],
    ['Digit2', { ctrlKey: true }, false, null],
    ['Digit2', { ctrlKey: true, altKey: true }, false, null],
    ['Digit2', { ctrlKey: true, shiftKey: true }, true, null],
    ['Digit2', { metaKey: true, altKey: true, shiftKey: true }, true, null],
    ['Digit2', { metaKey: true }, true, null],
  ])('%s with %j, a Mac %s: %s', (code, mods, mac, n) => {
    expect(tabNumberOf({ code, ...NONE, ...mods }, mac)).toBe(n);
  });
});

describe('the keys’ names', () => {
  it('a Mac’s symbols, or Windows’ and Linux’s words', () => {
    expect(entryKeyLabel(3, true)).toBe('⌘3');
    expect(entryKeyLabel(3, false)).toBe('Ctrl+3');
    expect(tabKeyLabel(2, true)).toBe('⌥⌘2');
    expect(tabKeyLabel(2, false)).toBe('Ctrl+Shift+2');
  });

  it('the tab bar’s first nine numbered in its order; none in an empty bar', () => {
    const bar = ['kanban', 'list', 'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];
    const keys = tabKeys(bar, false);
    expect(keys.kanban).toEqual({ number: 1, label: 'Ctrl+Shift+1' });
    expect(keys.g).toEqual({ number: 9, label: 'Ctrl+Shift+9' });
    expect(keys.h).toBeUndefined();
    expect(tabKeys([], true)).toEqual({});
  });
});

describe('watching the keys held', () => {
  let window: EventTarget;
  let page: EventTarget & { visibilityState: string };
  let shown: (HintTarget | null)[];
  let stop: () => void;

  const press = (type: 'keydown' | 'keyup', key: string, mods: Mods = {}) =>
    window.dispatchEvent(Object.assign(new Event(type), { key, ...NONE, ...mods }));
  const watch = (targets: readonly HintTarget[] = ['entries', 'tabs'], mac = true) => {
    stop = watchHeldKeys(window, mac, targets, (s) => shown.push(s), page);
  };

  beforeEach(() => {
    vi.useFakeTimers();
    window = new EventTarget();
    page = Object.assign(new EventTarget(), { visibilityState: 'visible' });
    shown = [];
  });
  afterEach(() => {
    stop();
    vi.useRealTimers();
  });

  it('⌘ held: nothing before the delay, the entries’ numbers at it', () => {
    watch();
    press('keydown', 'Meta', { metaKey: true });
    vi.advanceTimersByTime(HINT_DELAY_MS - 1);
    expect(shown).toEqual([]);
    vi.advanceTimersByTime(1);
    expect(shown).toEqual(['entries']);
  });

  it('a key held down repeats its keydown: the delay isn’t started again', () => {
    watch();
    press('keydown', 'Meta', { metaKey: true });
    vi.advanceTimersByTime(300);
    press('keydown', 'Meta', { metaKey: true });
    vi.advanceTimersByTime(100);
    expect(shown).toEqual(['entries']);
  });

  it.each([
    ['another key (⌘C)', () => press('keydown', 'c', { metaKey: true })],
    ['the key released', () => press('keyup', 'Meta')],
    ['the window losing the focus', () => window.dispatchEvent(new Event('blur'))],
  ])('%s before the delay: nothing shown', (_, cancel) => {
    watch();
    press('keydown', 'Meta', { metaKey: true });
    vi.advanceTimersByTime(200);
    cancel();
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(shown).toEqual([]);
  });

  it.each([
    ['another key', () => press('keydown', '1', { metaKey: true })],
    ['the key released', () => press('keyup', 'Meta')],
    ['the window losing the focus', () => window.dispatchEvent(new Event('blur'))],
    [
      'the page hidden',
      () => {
        page.visibilityState = 'hidden';
        page.dispatchEvent(new Event('visibilitychange'));
      },
    ],
  ])('%s once shown: the numbers go', (_, cancel) => {
    watch();
    press('keydown', 'Meta', { metaKey: true });
    vi.advanceTimersByTime(HINT_DELAY_MS);
    cancel();
    expect(shown).toEqual(['entries', null]);
  });

  it('the page shown again leaves the numbers as they are', () => {
    watch();
    press('keydown', 'Meta', { metaKey: true });
    vi.advanceTimersByTime(HINT_DELAY_MS);
    page.dispatchEvent(new Event('visibilitychange'));
    expect(shown).toEqual(['entries']);
  });

  it('⌥ added once ⌘’s numbers show: the tab bar’s at once', () => {
    watch();
    press('keydown', 'Meta', { metaKey: true });
    vi.advanceTimersByTime(HINT_DELAY_MS);
    press('keydown', 'Alt', { metaKey: true, altKey: true });
    expect(shown).toEqual(['entries', 'tabs']);
  });

  it('⌥ added before the delay: the tab bar’s, the delay after it', () => {
    watch();
    press('keydown', 'Meta', { metaKey: true });
    vi.advanceTimersByTime(200);
    press('keydown', 'Alt', { metaKey: true, altKey: true });
    vi.advanceTimersByTime(HINT_DELAY_MS - 1);
    expect(shown).toEqual([]);
    vi.advanceTimersByTime(1);
    expect(shown).toEqual(['tabs']);
  });

  it('in a browser, the tab bar’s only: ⌘ alone shows nothing', () => {
    watch(['tabs']);
    press('keydown', 'Meta', { metaKey: true });
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(shown).toEqual([]);
    press('keydown', 'Alt', { metaKey: true, altKey: true });
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(shown).toEqual(['tabs']);
  });

  it('Windows and Linux: Ctrl, then Ctrl+Shift; never Alt alone', () => {
    watch(['entries', 'tabs'], false);
    press('keydown', 'Alt', { altKey: true });
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(shown).toEqual([]);
    press('keyup', 'Alt');
    press('keydown', 'Control', { ctrlKey: true });
    vi.advanceTimersByTime(HINT_DELAY_MS);
    press('keydown', 'Shift', { ctrlKey: true, shiftKey: true });
    expect(shown).toEqual(['entries', 'tabs']);
  });

  it('stopped: no key shows anything, and a delay under way ends', () => {
    watch();
    press('keydown', 'Meta', { metaKey: true });
    stop();
    vi.advanceTimersByTime(HINT_DELAY_MS);
    press('keydown', 'Meta', { metaKey: true });
    vi.advanceTimersByTime(HINT_DELAY_MS);
    expect(shown).toEqual([]);
  });
});
