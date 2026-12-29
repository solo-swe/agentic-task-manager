import type { HintTarget } from './held-keys';

/** The numbers shown while their modifiers are held, the platform's keys they name, and the entry whose number
 * blinks once (⌘W on a project's row, which stays) */
export const heldHints = $state<{ shown: HintTarget | null; mac: boolean; blinking: string | null }>({
  shown: null,
  mac: false,
  blinking: null,
});

/** How long a blinking number shows */
export const BLINK_MS = 800;

let blinkTimer: ReturnType<typeof setTimeout> | undefined;

/** Tab `id`'s number blinks once, so a key it doesn't take is seen to have been heard (§3.4) */
export function blinkEntry(id: string): void {
  clearTimeout(blinkTimer);
  heldHints.blinking = id;
  blinkTimer = setTimeout(() => (heldHints.blinking = null), BLINK_MS);
}
