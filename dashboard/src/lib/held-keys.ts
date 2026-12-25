/** Which numbers holding the modifiers shows (docs/keyboard-shortcuts-design.md §3.5, §3.7): the sidebar entries' or
 * the project tab bar's */
export type HintTarget = 'entries' | 'tabs';

export type HeldKey = Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>;

export type NumberKey = Pick<KeyboardEvent, 'code' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>;

/** Holding a key shows its numbers only after this long, so a ⌘C or a Ctrl-click doesn't flash them */
export const HINT_DELAY_MS = 400;

const MODIFIER_KEYS = new Set(['Meta', 'Control', 'Alt', 'Shift']);

/** Whether `userAgent` is a Mac's (⌘ and ⌥), not Windows' or Linux's (Ctrl and Shift) */
export function onMac(userAgent: string): boolean {
  return /Mac|iPhone|iPad/.test(userAgent);
}

interface Modifiers {
  primary: boolean;
  second: boolean;
  others: boolean;
}

function modifiersOf(key: HeldKey | NumberKey, mac: boolean): Modifiers {
  return mac
    ? { primary: key.metaKey, second: key.altKey, others: key.ctrlKey || key.shiftKey }
    : { primary: key.ctrlKey, second: key.shiftKey, others: key.metaKey || key.altKey };
}

/** The numbers a modifier pressed asks for: ⌘ alone (Ctrl elsewhere) the sidebar's, ⌥⌘ (Ctrl+Shift) the tab bar's;
 * none for any other key or mix, Alt alone among them */
export function hintOf(key: HeldKey, mac: boolean): HintTarget | null {
  if (!MODIFIER_KEYS.has(key.key)) return null;
  const { primary, second, others } = modifiersOf(key, mac);
  if (!primary || others) return null;
  return second ? 'tabs' : 'entries';
}

/** The tab bar's number a key asks for, 1 to 9: ⌥⌘ and a digit (Ctrl+Shift elsewhere), by its place on the keyboard
 * as Shift changes the character; none for any other key */
export function tabNumberOf(key: NumberKey, mac: boolean): number | null {
  const digit = /^Digit([1-9])$/.exec(key.code);
  const { primary, second, others } = modifiersOf(key, mac);
  return digit && primary && second && !others ? Number(digit[1]) : null;
}

/** How the sidebar entry `n`'s key reads to a screen reader */
export function entryKeyLabel(n: number, mac: boolean): string {
  return mac ? `⌘${n}` : `Ctrl+${n}`;
}

/** How the tab bar's tab `n`'s key reads to a screen reader */
export function tabKeyLabel(n: number, mac: boolean): string {
  return mac ? `⌥⌘${n}` : `Ctrl+Shift+${n}`;
}

/** The tab bar's keys, by tab: its first nine numbered in its order */
export function tabKeys<T extends string>(
  bar: readonly T[],
  mac: boolean,
): Partial<Record<T, { number: number; label: string }>> {
  return Object.fromEntries(
    bar.slice(0, 9).map((tab, at) => [tab, { number: at + 1, label: tabKeyLabel(at + 1, mac) }]),
  ) as Partial<Record<T, { number: number; label: string }>>;
}

/** Watch `target`'s keys for `targets`' modifiers held: `show` gets what to number once they are held for
 * HINT_DELAY_MS, at once when another is already shown, and null when a key is released, another is pressed, or the
 * window loses the focus or is hidden. Returns the function that stops watching */
export function watchHeldKeys(
  target: EventTarget,
  mac: boolean,
  targets: readonly HintTarget[],
  show: (shown: HintTarget | null) => void,
  page: EventTarget = target,
): () => void {
  let shown: HintTarget | null = null;
  let waiting: HintTarget | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const set = (next: HintTarget | null) => {
    if (next === shown) return;
    shown = next;
    show(next);
  };
  const cancel = () => {
    clearTimeout(timer);
    waiting = null;
    set(null);
  };
  const onkeydown = (e: Event) => {
    const hint = hintOf(e as KeyboardEvent, mac);
    if (hint === null || !targets.includes(hint)) return cancel();
    if (shown !== null) {
      waiting = null;
      return set(hint);
    }
    if (hint === waiting) return;
    clearTimeout(timer);
    waiting = hint;
    timer = setTimeout(() => {
      waiting = null;
      set(hint);
    }, HINT_DELAY_MS);
  };
  const onvisibility = () => {
    if ((page as Document).visibilityState === 'hidden') cancel();
  };

  target.addEventListener('keydown', onkeydown);
  target.addEventListener('keyup', cancel);
  target.addEventListener('blur', cancel);
  page.addEventListener('visibilitychange', onvisibility);
  return () => {
    clearTimeout(timer);
    target.removeEventListener('keydown', onkeydown);
    target.removeEventListener('keyup', cancel);
    target.removeEventListener('blur', cancel);
    page.removeEventListener('visibilitychange', onvisibility);
  };
}
