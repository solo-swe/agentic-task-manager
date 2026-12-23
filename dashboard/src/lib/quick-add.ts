// The quick add (ATM-1173, docs/inbox-as-tasks-design.md §5.1): a key opens a small dialog on any page to jot an item
// down in a project's inbox. Which key, and which project it opens on, are here; the dialog is
// inbox/QuickAdd.svelte.

/** A key pressed, as a keydown says it */
export type QuickAddPress = Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'repeat' | 'target'>;

/** `q` opens it (Todoist's quick add key; no shortcut of atm's used it): alone, never held down, nor typed in a field */
export function isQuickAddKey(e: QuickAddPress): boolean {
  if (e.key !== 'q' || e.metaKey || e.ctrlKey || e.altKey || e.repeat) return false;
  const target = e.target as { closest?: (selector: string) => unknown } | null;
  return !(
    typeof target?.closest === 'function' && target.closest('input, textarea, select, [contenteditable="true"]')
  );
}

/** A project the picker lists: its id, and whether its folder is gone */
export interface QuickAddProject {
  id: string;
  missing: boolean;
}

/** The project it opens on: the one it last added to, while it is listed and there; else the project shown; else the
 * first one listed that is there. None when no project can take an item. */
export function startingProject(
  projects: readonly QuickAddProject[],
  remembered: string,
  shown: string | null,
): string | null {
  const there = projects.filter((p) => !p.missing);
  const listed = (id: string | null) => (id && there.some((p) => p.id === id) ? id : null);
  return listed(remembered) ?? listed(shown) ?? there[0]?.id ?? null;
}
