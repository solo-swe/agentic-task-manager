import { modifiersHeld, numberLabel, type Keymap, type ShortcutName } from './shortcuts';

/** Which numbers holding the modifiers shows (docs/keyboard-shortcuts-design.md §3.5, §3.7): the sidebar entries' or
 * the project tab bar's */
export type HintTarget = 'entries' | 'tabs';

export type HeldKey = Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>;

/** Holding a key shows its numbers only after this long, so a ⌘C or a Ctrl-click doesn't flash them */
export const HINT_DELAY_MS = 400;

const NUMBERS: Record<HintTarget, ShortcutName> = { entries: 'sidebar_entries', tabs: 'project_tabs' };

/** Whether `userAgent` is a Mac's (⌘ and ⌥), not Windows' or Linux's (Ctrl and Shift) */
export function onMac(userAgent: string): boolean {
  return /Mac|iPhone|iPad/.test(userAgent);
}

/** The numbers among `targets` a modifier pressed asks for: the sidebar's when it leaves their pair of modifiers held
 * (⌘ by default, Ctrl elsewhere), the tab bar's for theirs (⌥⌘, Ctrl+Shift); none for any other key or mix, or a pair
 * taken away */
export function hintOf(key: HeldKey, map: Keymap, targets: readonly HintTarget[]): HintTarget | null {
  return targets.find((target) => modifiersHeld(key, map, NUMBERS[target])) ?? null;
}

/** How the sidebar entry `n`'s key reads to a screen reader; none when its pair is taken away */
export function entryKeyLabel(n: number, map: Keymap): string | null {
  return numberLabel(map, 'sidebar_entries', n);
}

/** The tab bar's keys, by tab: its first nine numbered in its order; none when their pair is taken away */
export function tabKeys<T extends string>(
  bar: readonly T[],
  map: Keymap,
): Partial<Record<T, { number: number; label: string }>> {
  return Object.fromEntries(
    bar.slice(0, 9).flatMap((tab, at) => {
      const label = numberLabel(map, 'project_tabs', at + 1);
      return label === null ? [] : [[tab, { number: at + 1, label }]];
    }),
  ) as Partial<Record<T, { number: number; label: string }>>;
}

/** Watch `target`'s keys for modifiers held: `show` gets what `hintFor` says they number once they are held for
 * HINT_DELAY_MS, at once when another is already shown, and null when a key is released, another is pressed, or the
 * window loses the focus or is hidden. Returns the function that stops watching */
export function watchHeldKeys(
  target: EventTarget,
  hintFor: (key: HeldKey) => HintTarget | null,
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
    const hint = hintFor(e as KeyboardEvent);
    if (hint === null) return cancel();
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
