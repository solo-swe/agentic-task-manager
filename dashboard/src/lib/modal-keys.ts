/** What is open over the page and keeps the keys to itself (ATM-1465): a dialog, a popover or a menu, and a task's
 * details over the page */
export const POPUP = [
  '#detail-overlay.open',
  '[role="dialog"][data-state="open"]',
  '[role="alertdialog"][data-state="open"]',
  '[role="menu"][data-state="open"]',
].join(', ');

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]), select, textarea, [tabindex]:not([tabindex="-1"])';

/** The popup open over the page, the last drawn (the topmost), or null */
export function openPopup(doc: Document): HTMLElement | null {
  const open = doc.querySelectorAll<HTMLElement>(POPUP);
  return open.length ? open[open.length - 1] : null;
}

const typing = (target: EventTarget | null) => {
  const el = target as Partial<HTMLElement> | null;
  return !!el && (!!el.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(el.tagName ?? ''));
};

/** Whether key `e` still reaches the page under a popup: Escape, a key that goes to another screen (Back, Forward,
 * Settings, the switcher, the menus': each with ⌘, Ctrl or Alt), and Backspace, up a level, outside a field */
export function goesThrough(e: Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'target'>): boolean {
  if (e.key === 'Escape' || e.metaKey || e.ctrlKey || e.altKey) return true;
  return e.key === 'Backspace' && !typing(e.target);
}

/**
 * Keep the keys with the popup open over the page (Hakan, ATM-1465), one listener for every screen: a key pressed in
 * the popup reaches its own handlers, Svelte's delegated to the document among them, and stops there, short of the
 * screens' window listeners; one pressed outside it (a menu opened from the page, focus still on what opened it) never
 * reaches the page and goes to the popup, Tab into it. The keys that go elsewhere (`goesThrough`) pass as they always did
 */
export function keepKeysWithPopups(win: Window & typeof globalThis): () => void {
  const doc = win.document;
  const guard = (e: KeyboardEvent) => {
    const popup = openPopup(doc);
    if (!popup || goesThrough(e)) return;
    if (e.target && popup.contains(e.target as Node)) {
      const stop = (seen: Event) => {
        if (seen !== e) return;
        seen.stopPropagation();
        doc.removeEventListener('keydown', stop);
      };
      doc.addEventListener('keydown', stop);
      setTimeout(() => doc.removeEventListener('keydown', stop));
      return;
    }
    e.stopImmediatePropagation();
    e.preventDefault();
    if (e.key === 'Tab') popup.querySelector<HTMLElement>(FOCUSABLE)?.focus();
    else popup.dispatchEvent(new win.KeyboardEvent(e.type, e));
  };
  win.addEventListener('keydown', guard, { capture: true });
  return () => win.removeEventListener('keydown', guard, { capture: true });
}
