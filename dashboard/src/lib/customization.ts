// The user's customization (docs/ui-simplification-design.md §5.1, ATM-903): which tabs each view shows, in which
// order, which chips task cards show, in which order, each as text or color (§5.2, ATM-905), and how the headers'
// Progress and Activity pills show (§5.3, ATM-906). A view is every tab it can have, each shown or not, in the user's order: the project view, which every project
// shows, and the All Projects view. One at least is always shown. atm keeps it (api/customization.ts); what it answers,
// or the page's own copy, is read here as atm reads it: a tab this dashboard doesn't know left out, one it lacks added
// hidden at the end, a view showing nothing its default; the chips the same way, though cards may show none.
import type { OverviewTab } from './address';
import { ALL_TABS, PROJECT_TABS, type ViewId } from './tabs';

export interface ViewTab<T extends string = string> {
  tab: T;
  shown: boolean;
}

/** The chips a task card can show (§5.2), in their default order: what describes a task. Those saying where it stands
 * (its sprint, stage, review, branch) aren't chosen: a card shows them when they apply */
export const CARD_CHIPS = ['priority', 'kind', 'labels', 'components'] as const;
export type CardChipName = (typeof CARD_CHIPS)[number];

export const CHIP_LABELS: Record<CardChipName, string> = {
  priority: 'Priority',
  kind: 'Kind',
  labels: 'Labels',
  components: 'Components',
};

/** How a card shows a chip: its name (the badge cards have always had), or a swatch of its color, its name in its
 * tooltip and for screen readers */
export type ChipLook = 'text' | 'color';

export interface CardChip {
  chip: CardChipName;
  shown: boolean;
  look: ChipLook;
}

/** How the headers' Progress and Activity pills show: not at all; as plain information with its tooltip, not a button
 * (a new user's); or as buttons that open their popups */
export const PILL_STYLES = ['hidden', 'basic', 'advanced'] as const;
export type PillStyle = (typeof PILL_STYLES)[number];

export type ProjectView = ViewTab<ViewId>[];
export type AllProjectsView = ViewTab<OverviewTab>[];

export interface Customization {
  /** The tabs every project shows */
  project_view: ProjectView;
  /** All Projects' tabs */
  all_projects_view: AllProjectsView;
  /** All Projects' Overview shows its timeline strip */
  timeline_strip: boolean;
  /** The chips task cards show, in their order, each as text or color: every chip, shown or not */
  card_chips: CardChip[];
  /** How the headers' Progress and Activity pills show */
  pills: PillStyle;
}

/** The page a view is of: a project's (every project's), or All Projects' */
export type Page = 'project' | 'all';

const viewOf = <T extends string>(tabs: readonly T[], shown: readonly T[]): ViewTab<T>[] =>
  tabs.map((tab) => ({ tab, shown: shown.includes(tab) }));

/** Every chip, in `order`, those in `shown` shown, each as text */
const chipsOf = (order: readonly CardChipName[], shown: readonly CardChipName[]): CardChip[] =>
  order.map((chip) => ({ chip, shown: shown.includes(chip), look: 'text' }));

/** The chips in the order cards had them before they could be chosen */
const CARDS_AS_THEY_WERE: CardChipName[] = ['kind', 'priority', 'components', 'labels'];

/** A new user's (§5.1, §5.2): projects show Kanban only, All Projects its Overview only, without the timeline strip;
 * cards their priority only, as text */
export function defaultCustomization(): Customization {
  return {
    project_view: viewOf(PROJECT_TABS, ['kanban']),
    all_projects_view: viewOf(ALL_TABS, ['projects']),
    timeline_strip: false,
    card_chips: chipsOf(CARD_CHIPS, ['priority']),
    pills: 'basic',
  };
}

/** Show everything (§5.4): every tab of both views, in the default order, the timeline strip, and every chip as text,
 * in the order cards had them */
export function everything(): Customization {
  return {
    project_view: viewOf(PROJECT_TABS, PROJECT_TABS),
    all_projects_view: viewOf(ALL_TABS, ALL_TABS),
    timeline_strip: true,
    card_chips: chipsOf(CARDS_AS_THEY_WERE, CARDS_AS_THEY_WERE),
    pills: 'advanced',
  };
}

const isObject = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v);

/** The view a page with `tabs` has from `entries` (a record's): each entry naming one of them, the first for a tab
 * only, in their order, then each tab no entry names, hidden; null when that shows none */
function viewFrom<T extends string>(entries: unknown, tabs: readonly T[]): ViewTab<T>[] | null {
  if (!Array.isArray(entries)) return null;
  const view: ViewTab<T>[] = [];
  for (const entry of entries) {
    if (!isObject(entry) || typeof entry.shown !== 'boolean') continue;
    const tab = entry.tab as T;
    if (tabs.includes(tab) && !view.some((t) => t.tab === tab)) view.push({ tab, shown: entry.shown });
  }
  for (const tab of tabs) if (!view.some((t) => t.tab === tab)) view.push({ tab, shown: false });
  return view.some((t) => t.shown) ? view : null;
}

/** The cards' chips `entries` (a record's) give: each entry naming a chip, the first for a chip only, in their order,
 * then each chip no entry names, hidden, as text; null when `entries` isn't a list */
function chipsFrom(entries: unknown): CardChip[] | null {
  if (!Array.isArray(entries)) return null;
  const chips: CardChip[] = [];
  for (const entry of entries) {
    if (!isObject(entry) || typeof entry.shown !== 'boolean' || (entry.look !== 'text' && entry.look !== 'color'))
      continue;
    const chip = entry.chip as CardChipName;
    if (CARD_CHIPS.includes(chip) && !chips.some((c) => c.chip === chip))
      chips.push({ chip, shown: entry.shown, look: entry.look });
  }
  for (const chip of CARD_CHIPS)
    if (!chips.some((c) => c.chip === chip)) chips.push({ chip, shown: false, look: 'text' });
  return chips;
}

/** `value` (atm's answer, or the page's copy) read as a customization: what isn't one is the defaults' */
export function readCustomization(value: unknown): Customization {
  const defaults = defaultCustomization();
  const record = isObject(value) ? value : {};
  return {
    project_view: viewFrom(record.project_view, PROJECT_TABS) ?? defaults.project_view,
    all_projects_view: viewFrom(record.all_projects_view, ALL_TABS) ?? defaults.all_projects_view,
    timeline_strip: typeof record.timeline_strip === 'boolean' ? record.timeline_strip : defaults.timeline_strip,
    card_chips: chipsFrom(record.card_chips) ?? defaults.card_chips,
    pills: PILL_STYLES.includes(record.pills as PillStyle) ? (record.pills as PillStyle) : defaults.pills,
  };
}

/** The chips cards show, in their order */
export function shownChips(chips: readonly CardChip[]): CardChip[] {
  return chips.filter((c) => c.shown);
}

/** The chips as a list's rows (`ViewList`'s): each by its name, shown or not */
export function chipRows(chips: readonly CardChip[]): ViewTab<CardChipName>[] {
  return chips.map(({ chip, shown }) => ({ tab: chip, shown }));
}

/** `chips` in `rows`' order, each shown as they say, its look kept */
export function withChipRows(chips: readonly CardChip[], rows: readonly ViewTab<CardChipName>[]): CardChip[] {
  return rows.flatMap(({ tab, shown }) => {
    const chip = chips.find((c) => c.chip === tab);
    return chip ? [{ ...chip, shown }] : [];
  });
}

/** A copy of `chips` with `chip` shown as `look` */
export function withLook(chips: readonly CardChip[], chip: CardChipName, look: ChipLook): CardChip[] {
  return chips.map((c) => (c.chip === chip ? { ...c, look } : c));
}

/** The tabs a view shows, in its order */
export function shownTabs<T extends string>(view: readonly ViewTab<T>[]): T[] {
  return view.filter((t) => t.shown).map((t) => t.tab);
}

/** `page`'s view, as `c` has it */
export function viewFor(c: Customization, page: Page): ViewTab[] {
  return page === 'project' ? c.project_view : c.all_projects_view;
}

/** `c` with `page`'s view being `view` */
export function withView(c: Customization, page: Page, view: ViewTab[]): Customization {
  return page === 'project'
    ? { ...c, project_view: view as ProjectView }
    : { ...c, all_projects_view: view as AllProjectsView };
}

/** A copy of `view` with `tab` shown or hidden, whatever the others are */
export function setShown<T extends string>(view: readonly ViewTab<T>[], tab: T, shown: boolean): ViewTab<T>[] {
  return view.map((t) => (t.tab === tab ? { ...t, shown } : t));
}

/** A copy of `view` with `tab` shown or hidden; the same tabs when that would hide its last shown one (one stays) */
export function toggle<T extends string>(view: readonly ViewTab<T>[], tab: T, shown: boolean): ViewTab<T>[] {
  if (!shown && shownTabs(view).every((t) => t === tab)) return [...view];
  return setShown(view, tab, shown);
}

/** Whether `tab` is `view`'s last shown tab, which can't be hidden */
export function isLastShown<T extends string>(view: readonly ViewTab<T>[], tab: T): boolean {
  const shown = shownTabs(view);
  return shown.length === 1 && shown[0] === tab;
}

/** A copy of `view` with `tab` `step` places further (⌥↑ is -1), kept within it */
export function move<T extends string>(view: readonly ViewTab<T>[], tab: T, step: number): ViewTab<T>[] {
  const from = view.findIndex((t) => t.tab === tab);
  if (from < 0) return [...view];
  const to = Math.max(0, Math.min(view.length - 1, from + step));
  const next = [...view];
  const [entry] = next.splice(from, 1);
  next.splice(to, 0, entry);
  return next;
}

/** A copy of `view` with `tab` just before `before` (a drop there), or at the end without one */
export function moveBefore<T extends string>(view: readonly ViewTab<T>[], tab: T, before: T | null): ViewTab<T>[] {
  if (tab === before) return [...view];
  const entry = view.find((t) => t.tab === tab);
  if (!entry) return [...view];
  const rest = view.filter((t) => t.tab !== tab);
  const at = before === null ? rest.length : rest.findIndex((t) => t.tab === before);
  rest.splice(at < 0 ? rest.length : at, 0, entry);
  return rest;
}

/** `c` with `tab` shown in `page`'s view, after the tabs it shows: the visiting tab's Add to my tabs (§2.3) */
export function addTab(c: Customization, page: Page, tab: string): Customization {
  const others = viewFor(c, page).filter((t) => t.tab !== tab);
  const lastShown = others.reduce((last, t, at) => (t.shown ? at : last), -1);
  others.splice(lastShown + 1, 0, { tab, shown: true });
  return withView(c, page, others);
}

/** `tab` when `view` shows it, else the first tab it shows: where a page opens when its address names no tab */
export function shownOr<T extends string>(view: readonly ViewTab<T>[], tab: T | null): T {
  const shown = shownTabs(view);
  return tab !== null && shown.includes(tab) ? tab : (shown[0] ?? view[0].tab);
}

/** A page's row of tabs (§2.3): those its view shows, then `current` when the view hides it (a link to it), marked
 * as visiting */
export function rowOf<T extends string>(view: readonly ViewTab<T>[], current: T): { tabs: T[]; visiting: T | null } {
  const tabs = shownTabs(view);
  if (tabs.includes(current)) return { tabs, visiting: null };
  return { tabs: [...tabs, current], visiting: current };
}
