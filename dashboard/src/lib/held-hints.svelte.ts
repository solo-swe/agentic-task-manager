import type { HintTarget } from './held-keys';

/** The numbers shown while their modifiers are held, and the platform's keys they name */
export const heldHints = $state<{ shown: HintTarget | null; mac: boolean }>({ shown: null, mac: false });
