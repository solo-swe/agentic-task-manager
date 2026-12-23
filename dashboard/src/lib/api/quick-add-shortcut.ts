// The quick add's system-wide shortcut in the atm app (ATM-1173): Settings reads it and sets another; the app registers
// it and keeps it for the next start (app/src-tauri/src/quick_add.rs). The browser has none.
import { invoke } from '@tauri-apps/api/core';

/** A shortcut set, as the app gives it back (`control+alt+Space`), or why the app wouldn't set it */
export type ShortcutChange = { ok: true; shortcut: string } | { ok: false; message: string };

/** The shortcut now; none when the app can't say */
export async function quickAddShortcut(): Promise<string | null> {
  try {
    return await invoke<string>('quick_add_shortcut');
  } catch (e) {
    console.error('Asking the app for the quick add’s shortcut failed:', e);
    return null;
  }
}

/** Set the shortcut to `shortcut` (`Control+Alt+Space`) */
export async function setQuickAddShortcut(shortcut: string): Promise<ShortcutChange> {
  try {
    return { ok: true, shortcut: await invoke<string>('set_quick_add_shortcut', { shortcut }) };
  } catch (e) {
    const message = (e as { message?: unknown } | null)?.message;
    return { ok: false, message: typeof message === 'string' ? message : 'The app couldn’t set the shortcut.' };
  }
}
