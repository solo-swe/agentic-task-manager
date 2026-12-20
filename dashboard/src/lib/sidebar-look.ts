// What the app's sidebar shows (ATM-1091, Settings ▸ Sidebar): whether its tabs have their project's color at their
// left edge, how its rows and tabs name a project (its key, its name, or both), and whether its tabs are titled with
// their project or grouped under a header per project. Remote projects are always under a header per machine
// (ATM-1092): no setting.
import type { ProjectNaming } from './places';

/** How a row or tab names its project */
export const PROJECT_NAMES = ['key', 'name', 'both'] as const;
export type ProjectNameShown = (typeof PROJECT_NAMES)[number];

/** How a section's tabs show their project: in each tab's title, or a header over its tabs */
export const TAB_LAYOUTS = ['titled', 'grouped'] as const;
export type TabLayout = (typeof TAB_LAYOUTS)[number];

/** The sidebar's sections of tabs, each laid out by its own setting (ATM-1151) */
export const TAB_SECTIONS = ['pinned', 'open'] as const;
export type TabSection = (typeof TAB_SECTIONS)[number];
export type TabLayouts = Record<TabSection, TabLayout>;

/** Each section's layout from what is stored: its own (`stored`, by section), else the one layout both had before
 * ATM-1151 (`shared`), else titled */
export function knownTabLayouts(stored: unknown, shared: unknown): TabLayouts {
  const own = stored !== null && typeof stored === 'object' ? (stored as Record<string, unknown>) : {};
  const fallback = knownTabLayout(shared);
  return {
    pinned: TAB_LAYOUTS.find((l) => l === own.pinned) ?? fallback,
    open: TAB_LAYOUTS.find((l) => l === own.open) ?? fallback,
  };
}

/** How big the tabs (Pinned and Open alike) are: one line, or a card with the title of what they show (ATM-1110) */
export const TAB_SIZES = ['minimal', 'card'] as const;
export type TabSize = (typeof TAB_SIZES)[number];

/** `value` as the tabs' size; minimal, as before ATM-1110, for anything else */
export function knownTabSize(value: unknown): TabSize {
  return TAB_SIZES.find((s) => s === value) ?? 'minimal';
}

/** `value` as a way to name projects; both, as before ATM-1091, for anything else */
export function knownProjectName(value: unknown): ProjectNameShown {
  return PROJECT_NAMES.find((n) => n === value) ?? 'both';
}

/** `value` as the tabs' layout; titled, as before ATM-1091, for anything else */
export function knownTabLayout(value: unknown): TabLayout {
  return TAB_LAYOUTS.find((l) => l === value) ?? 'titled';
}

/** A project's name in a row or a header, where there is room: `ATM · Agentic Task Manager` for both, its key or its
 * name alone; its name when it has no key, or a key that is its name */
export function rowLabel(key: string | null | undefined, name: string, shown: ProjectNameShown): string {
  const k = key?.trim();
  if (!k || k === name) return name;
  if (shown === 'key') return k;
  if (shown === 'name') return name;
  return `${k} · ${name}`;
}

/** How a tab names its project, as `tabTitle` reads it (its key, else its name cut short): without its key when the
 * name is asked for. A tab has little room, so both is its key, as before */
export function tabNaming(naming: ProjectNaming | undefined, shown: ProjectNameShown): ProjectNaming | undefined {
  return naming && shown === 'name' ? { ...naming, key: null } : naming;
}

/** A project's tabs together: its ID (none for the tabs of no project: All Projects', Settings, a new tab) */
export interface TabGroup<T> {
  project: string | null;
  tabs: T[];
}

/** `tabs` grouped by project, the groups in the order their first tab comes, each group's tabs in their order */
export function tabGroups<T>(tabs: readonly T[], projectOf: (tab: T) => string | null): TabGroup<T>[] {
  const groups: TabGroup<T>[] = [];
  for (const tab of tabs) {
    const project = projectOf(tab);
    const group = groups.find((g) => g.project === project);
    if (group) group.tabs.push(tab);
    else groups.push({ project, tabs: [tab] });
  }
  return groups;
}

/** The tabs in the order a grouped section shows them */
export function groupedOrder<T>(tabs: readonly T[], projectOf: (tab: T) => string | null): T[] {
  return tabGroups(tabs, projectOf).flatMap((g) => g.tabs);
}

/** A tab's title under its project's header: without the project it starts with (`ATM - Tasks` → `Tasks`); as it is
 * otherwise (a task's own page, `ATM-12`, names its project by its key). Not for a tab of no project, whose `All`
 * says what it shows */
export function groupedTitle(title: string, scope: string): string {
  const prefix = `${scope} - `;
  return title.startsWith(prefix) ? title.slice(prefix.length) : title;
}

/**
 * Where tab `id` dropped at `at` in a grouped section goes (`shown`: the section's tabs as shown, grouped; `at`: the
 * place it lands before there, `shown.length` for the end; `tabs`: the section's tabs in their own order): its index
 * among the section's tabs without it, for `place`. Within its project's group when the section has one, at the edge
 * between two groups otherwise; none inside another project's group.
 */
export function groupedDrop<T>(
  tabs: readonly T[],
  shown: readonly T[],
  id: T,
  at: number,
  projectOf: (tab: T) => string | null,
): number | null {
  const project = projectOf(id);
  const from = shown.indexOf(id);
  const others = shown.filter((t) => t !== id);
  const landing = from >= 0 && from < at ? at - 1 : at;
  const before = others[landing - 1];
  const next = others[landing];
  const own = (t: T | undefined) => t !== undefined && projectOf(t) === project;
  const hasGroup = others.some(own);
  if (hasGroup ? !own(before) && !own(next) : before && next && projectOf(before) === projectOf(next)) return null;
  const rest = tabs.filter((t) => t !== id);
  // Before the tab it lands above, unless that is another group's and it ends its own: then after its group's last
  if (next !== undefined && (own(next) || !own(before))) return rest.indexOf(next);
  return before === undefined ? 0 : rest.indexOf(before) + 1;
}
