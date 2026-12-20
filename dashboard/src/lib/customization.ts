// The user's customization (docs/ui-simplification-design.md §5.1, ATM-903): which tabs each view shows, in which
// order, which chips task cards show, in which order, each as text or color (§5.2, ATM-905), and how the headers'
// Progress and Activity pills show (§5.3, ATM-906). A view is every tab it can have, each shown or not, in the user's order: the project view, which every project
// shows, and the All Projects view. One at least is always shown. atm keeps it (api/customization.ts); what it answers,
// or the page's own copy, is read here as atm reads it: a tab this dashboard doesn't know left out, one it lacks added
// hidden at the end, a view showing nothing its default; the chips the same way, though cards may show none.
import type { OverviewTab } from './address';
import { REVIEW_MODES, type ReviewMode } from './review';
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

/** The features a user turns on or off (docs/settings-page-design.md §3.4, ATM-964), in Settings' order, as atm has
 * them (atm-common's `FEATURES`): what the dashboard shows, never what atm does. `reviews` (the Review lane and a
 * task's review links, ATM-1119) and `analysis` are their groups' own switches. What is always on (a project's Kanban,
 * All Projects' Overview) has none, and neither has a tab that is only a tab (Task List, Omniboard, Dependencies, …):
 * Settings ▸ Tabs shows or hides it */
export const FEATURES = [
  'sprints',
  'releases',
  'components',
  'reviews',
  'live_reviews',
  'inbox',
  'timeline',
  'analysis',
  'progress',
  'forecasts',
  'activity',
  'workspaces',
  'frozen_tabs',
] as const;
export type Feature = (typeof FEATURES)[number];

export interface FeatureSwitch {
  feature: Feature;
  on: boolean;
}

/** The group switch a feature is under: shown only when both are on */
export const FEATURE_GROUP: Partial<Record<Feature, Feature>> = {
  live_reviews: 'reviews',
  progress: 'analysis',
  forecasts: 'analysis',
  activity: 'analysis',
};

/** The feature each of a project's tabs belongs to, for a tab that is part of one; none for a tab that is only a tab
 * (Settings ▸ Tabs alone shows or hides it) */
export const PROJECT_TAB_FEATURE: Record<ViewId, Feature | null> = {
  kanban: null,
  list: null,
  graph: null,
  project: null,
  inbox: 'inbox',
  reviews: null,
  documents: null,
  timeline: 'timeline',
  progress: 'progress',
  agents: null,
};

/** The feature each of All Projects' tabs belongs to, as for a project's */
export const ALL_TAB_FEATURE: Record<OverviewTab, Feature | null> = {
  projects: null,
  board: null,
  list: null,
  reviews: null,
  timeline: 'timeline',
  progress: 'progress',
  agents: null,
};

const featuresAll = (on: boolean): FeatureSwitch[] => FEATURES.map((feature) => ({ feature, on }));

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
  /** The features' switches: every feature, on or not, in Settings' order */
  features: FeatureSwitch[];
  /** The review mode chosen for the projects the user creates (ATM-1119), kept whether or not Review is on:
   * `newProjectReview` is the one a new project starts with */
  new_project_review: ReviewMode;
}

/** The review mode a project the user creates starts with (ATM-1119): the one chosen while Review is on, none while
 * it is off, as atm decides it */
export function newProjectReview(c: Customization): ReviewMode {
  return switchOn(c, 'reviews') ? c.new_project_review : 'none';
}

/** New projects' review mode before the user chooses one, as atm has it (atm-common's `UNCHOSEN_REVIEW`): async, a
 * project's own when it names none (ATM-1097), so Review on gives what new projects had before there was a choice */
const UNCHOSEN_REVIEW: ReviewMode = 'async';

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
 * cards their priority only, as text; every feature off (ATM-964: only what is always on) */
export function defaultCustomization(): Customization {
  return {
    project_view: viewOf(PROJECT_TABS, ['kanban']),
    all_projects_view: viewOf(ALL_TABS, ['projects']),
    timeline_strip: false,
    card_chips: chipsOf(CARD_CHIPS, ['priority']),
    pills: 'basic',
    features: featuresAll(false),
    new_project_review: UNCHOSEN_REVIEW,
  };
}

/** Show everything (§5.4): every tab of both views, in the default order, the timeline strip, and every chip as text,
 * in the order cards had them, with every feature on: what someone from an earlier atm starts with (ATM-961) */
export function everything(): Customization {
  return {
    project_view: viewOf(PROJECT_TABS, PROJECT_TABS),
    all_projects_view: viewOf(ALL_TABS, ALL_TABS),
    timeline_strip: true,
    card_chips: chipsOf(CARDS_AS_THEY_WERE, CARDS_AS_THEY_WERE),
    pills: 'advanced',
    features: featuresAll(true),
    new_project_review: UNCHOSEN_REVIEW,
  };
}

/** View's Show everything and Back to the defaults (docs/settings-page-design.md §3.3): `to`'s views, chips and pills,
 * `c`'s features and new projects' review mode, which these never change */
export function resetView(c: Customization, to: Customization): Customization {
  return { ...to, features: c.features, new_project_review: c.new_project_review };
}

/** Settings ▸ Header and tabs' Show all (ATM-964): every tab of both views shown, in their default order; the rest of
 * `c` (its pills, chips, strip and features) kept */
export function withEveryTab(c: Customization): Customization {
  const all = everything();
  return { ...c, project_view: all.project_view, all_projects_view: all.all_projects_view };
}

/** Its Reset: both views' tabs and the header's pills as a new user has them; the rest of `c` kept */
export function withDefaultTabsAndPills(c: Customization): Customization {
  const to = defaultCustomization();
  return { ...c, project_view: to.project_view, all_projects_view: to.all_projects_view, pills: to.pills };
}

/** Whether `feature`'s switch is on in `c` */
export function switchOn(c: Customization, feature: Feature): boolean {
  return c.features.some((f) => f.feature === feature && f.on);
}

/** Whether the dashboard shows `feature`: its switch on, and its group's, if it has one; always for none (what is
 * always on) */
export function featureOn(c: Customization, feature: Feature | null): boolean {
  if (feature === null) return true;
  const group = FEATURE_GROUP[feature];
  return switchOn(c, feature) && (group === undefined || switchOn(c, group));
}

/** A copy of `c` with `feature`'s switch `on`; the others as they were (a group's switches kept under it) */
export function withFeature(c: Customization, feature: Feature, on: boolean): Customization {
  return { ...c, features: c.features.map((f) => (f.feature === feature ? { ...f, on } : f)) };
}

/** The feature `tab` of `page` belongs to; none when always on */
export function tabFeature(page: Page, tab: string): Feature | null {
  return page === 'project'
    ? (PROJECT_TAB_FEATURE[tab as ViewId] ?? null)
    : (ALL_TAB_FEATURE[tab as OverviewTab] ?? null);
}

/** Each page's tab that is always shown (ATM-964): a project's Kanban, All Projects' Overview. Its place in the view
 * is the user's; hiding it is not */
export const ALWAYS_SHOWN = { project: 'kanban', all: 'projects' } as const satisfies Record<Page, string>;

/** Whether `tab` is `page`'s tab that is always shown */
export function alwaysShown(page: Page, tab: string): boolean {
  return ALWAYS_SHOWN[page] === tab;
}

/** `page`'s view as the dashboard shows it: the tabs of features turned off left out, and the page's always-shown tab
 * shown, whatever the view says (one saved before it was, ATM-964) */
export function availableView<T extends string>(
  c: Customization,
  page: Page,
  view: readonly ViewTab<T>[],
): ViewTab<T>[] {
  return view
    .filter((t) => featureOn(c, tabFeature(page, t.tab)))
    .map((t) => (alwaysShown(page, t.tab) && !t.shown ? { ...t, shown: true } : t));
}

/** `c` with `tab` added to `page`'s view (`addTab`), and its feature and that feature's group turned on */
export function withTabKept(c: Customization, page: Page, tab: string): Customization {
  const feature = tabFeature(page, tab);
  let next = addTab(c, page, tab);
  if (feature !== null) {
    next = withFeature(next, feature, true);
    const group = FEATURE_GROUP[feature];
    if (group) next = withFeature(next, group, true);
  }
  return next;
}

/** The features `feature`'s switch shows: itself, and a group's, each of its own switched on */
function shownBy(c: Customization, feature: Feature): Feature[] {
  const members = FEATURES.filter((f) => FEATURE_GROUP[f] === feature && switchOn(c, f));
  return [feature, ...members];
}

/** `c` with `feature`'s switch `on` (docs/settings-page-design.md §3.4); turned on, the tabs it shows again are ticked
 * in View, in their place */
export function withFeatureSwitched(c: Customization, feature: Feature, on: boolean): Customization {
  const next = withFeature(c, feature, on);
  if (!on) return next;
  const shown = shownBy(next, feature);
  const tick = <T extends string>(page: Page, view: readonly ViewTab<T>[]): ViewTab<T>[] =>
    view.map((t) => {
      const of = tabFeature(page, t.tab);
      return of !== null && shown.includes(of) ? { ...t, shown: true } : t;
    });
  return {
    ...next,
    project_view: tick('project', next.project_view),
    all_projects_view: tick('all', next.all_projects_view),
  };
}

/** The chips cards show as the features allow: the components' only with Components on */
export function availableChips(c: Customization): CardChip[] {
  return c.card_chips.filter((chip) => chip.chip !== 'components' || featureOn(c, 'components'));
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

/** The features that were always on before they had a switch (ATM-1119: the Review lane and the review links): a
 * record kept before then, which doesn't name them, has them on, as atm reads it */
const SWITCHED_LATER: readonly Feature[] = ['reviews'];

/** The switches `entries` (a record's) give: every feature in order, each as the first entry naming it says; off when
 * none does, unless it was always on before it had a switch; null when `entries` isn't a list */
function featuresFrom(entries: unknown): FeatureSwitch[] | null {
  if (!Array.isArray(entries)) return null;
  const named = (feature: Feature) =>
    entries.find(
      (e): e is { feature: string; on: boolean } => isObject(e) && e.feature === feature && typeof e.on === 'boolean',
    );
  return FEATURES.map((feature) => ({ feature, on: named(feature)?.on ?? SWITCHED_LATER.includes(feature) }));
}

/** `value` (atm's answer, or the page's copy) read as a customization: what isn't one is the defaults'. Features not
 * kept, as atm reads them: off for nothing kept, on for a customization kept before there were features */
export function readCustomization(value: unknown): Customization {
  const defaults = defaultCustomization();
  const record = isObject(value) ? value : {};
  const keepsAny = Object.keys(record).length > 0;
  return {
    features: featuresFrom(record.features) ?? featuresAll(keepsAny),
    project_view: viewFrom(record.project_view, PROJECT_TABS) ?? defaults.project_view,
    all_projects_view: viewFrom(record.all_projects_view, ALL_TABS) ?? defaults.all_projects_view,
    timeline_strip: typeof record.timeline_strip === 'boolean' ? record.timeline_strip : defaults.timeline_strip,
    card_chips: chipsFrom(record.card_chips) ?? defaults.card_chips,
    pills: PILL_STYLES.includes(record.pills as PillStyle) ? (record.pills as PillStyle) : defaults.pills,
    new_project_review: REVIEW_MODES.includes(record.new_project_review as ReviewMode)
      ? (record.new_project_review as ReviewMode)
      : defaults.new_project_review,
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

/** The tab a project's address that names none opens on: the first its view shows (ATM-1122: the page shows it, and
 * its tab's title names it, whatever was shown before) */
export function firstProjectTab(c: Customization): (typeof c.project_view)[number]['tab'] {
  return shownOr(availableView(c, 'project', c.project_view), null);
}

/** The tabs a project's page shows, as the user's view has them (a project's remembered tab is one of them: ATM-1074) */
export function shownProjectTabs(c: Customization): (typeof c.project_view)[number]['tab'][] {
  return shownTabs(availableView(c, 'project', c.project_view));
}

/** A page's row of tabs (§2.3): those its view shows, then `current` when the view hides it (a link to it), marked
 * as visiting */
export function rowOf<T extends string>(view: readonly ViewTab<T>[], current: T): { tabs: T[]; visiting: T | null } {
  const tabs = shownTabs(view);
  if (tabs.includes(current)) return { tabs, visiting: null };
  return { tabs: [...tabs, current], visiting: current };
}
