import { customization } from './customization.svelte';
import { heldHints } from './held-hints.svelte';
import { keymapOf, type Keymap } from './shortcuts';

class KeymapState {
  readonly value: Keymap = $derived(keymapOf(customization.value.keys, heldHints.mac));
}

/** The keys in force on this machine, as the user's customization and the platform say them */
export const keymap = new KeymapState();
