import { inApp } from './api/http';
import { onWriteLost, remoteHome } from './api/remote';
import { keptProjects } from './kept-projects';
import { linkDown } from './machine-link';
import { machineLinks } from './machines/links.svelte';
import { absentMachines, onMachine, presentProjects } from './remote-projects';
import { UpdateOffer } from './update-offer.svelte';
import { DEFAULT_WORKSPACE } from './api/workspace';
import type { ClaimMap } from './claims';
import { collectionOfTab, EVERY_FEATURE, type Collection, type Feature } from './collections';
import {
  DEFAULT_PROJECT_NAME,
  type LoadedTasks,
  type ProjectEntry,
  type RemoteProject,
  type WorkspaceEntry,
} from './load';
import { compareVersions } from './changelog';
import { getPref, setPref, storageAvailable } from './prefs';
import { dashboardVersion } from './release-notes';
import {
  knownProjectName,
  knownTabLayout,
  knownTabLayouts,
  knownTabSize,
  type ProjectNameShown,
  type TabLayouts,
  type TabSection,
  type TabSize,
} from './sidebar-look';
import { knownChoice, type NeedsYouChoice } from './needs-you-choice';
import {
  DEFAULT_DOC_STYLE,
  isModePref,
  knownBoardStyle,
  knownDocSize,
  knownDocStyle,
  knownOverrides,
  knownTheme,
  layoutIn,
  resolveMode,
  type BoardStyle,
  type ThemeColor,
  type ThemeOverrides,
  type DocSize,
  type DocStyle,
  type Layout,
  type Mode,
  type ModePref,
} from './appearance';
import {
  emptyFilters,
  FILTER_GROUPS,
  filterOptions,
  filtersFrom,
  filterTasks,
  type FilterGroup,
  type Filters,
} from './filters';
import { TaskSearch } from './task-search.svelte';
import type { DialogId } from './dialogs';
import { openPage } from './page-tabs';
import { docOf, documentPageAddress, withDoc, type DocumentRef } from './documents';
import { back, closeTo, currentAddress, currentTab, entryState, navigate, rememberScroll, showTab } from './navigation';
import { appTabs } from './app-tabs.svelte';

/** How many of the document viewer's own history entries lead to this one (0: not the viewer's) */
function documentDepth(): number {
  const state = entryState();
  if (!state.atmDocument) return 0;
  return typeof state.atmDocumentDepth === 'number' && state.atmDocumentDepth > 0 ? state.atmDocumentDepth : 1;
}
import { namesView, SPRINT_VIEWS, viewOf, withView, type ViewId } from './tabs';
import { availableView, firstProjectTab, shownOr, shownProjectTabs } from './customization';
import { customization } from './customization.svelte';
import { onOwnTab, rememberTab } from './project-tabs';
import {
  isOverviewTab,
  overviewTabOf,
  projectOf,
  routeFor,
  taskOf,
  withProject,
  withTask,
  type OverviewTab,
  type Route,
} from './routes';
import {
  addressParams,
  formatAddress,
  helpPage,
  namesHelp,
  namesSettings,
  namesWorkspaces,
  settingsPage,
  taskPageAddress,
  taskPageOf,
  withBoardHidden,
  withWorkspace,
  workspaceOf,
  workspacesPage,
  type SettingsSection,
} from './address';
import type { BoardScope } from './allboard';
import type { ActivityRange } from './insights';
import type { ViewWindow } from './time-window';
import type { Task } from './types';
import type { ArchiveMode, ProjectStats, SyncStatus, TaskTallies } from '$generated/api';
import { offeredValues } from './tally';
import type { ForeignTask } from '$generated/api';
import { findTask, refView, taskLabel, type OtherProject, type RefView } from './keys';
import type { ListGroupBy } from './list-groups';
import type { ProjectSource } from './overview-data';
import { scopeOf } from './scope';
import { statusListAddress } from './sprint-param';
import { filterParamsOf, sameFilters, statusesAddress, withFilterParams, withoutFilterParams } from './filter-params';
import type { Release } from './releases';
import { NO_SPRINTS, type SprintModel } from './sprints';
import { DEFAULT_VOCABULARY, statusLabel, taskKind, type StatusKind, type Vocabulary } from './vocab';
import { mergeWorktrees, type Worktree } from './worktrees';
import { projectKey, readView, sanitizeView } from './view-store';
import { ProjectCache } from './project-cache.svelte';
import { ViewSettings } from './view-settings.svelte';
import { PageLoader } from './page-loader.svelte';

/** A filter group with nothing selected ("All"), for the groups the Progress tab doesn't apply */
const NO_VALUES = emptyFilters().status;

/** All projects' last tab, if the user's All Projects view still shows it; else the first it shows (ATM-903) */
function savedOverviewTab(): OverviewTab {
  const tab = getPref('overviewTab', 'projects');
  const c = customization.value;
  return shownOr(availableView(c, 'all', c.all_projects_view), isOverviewTab(tab) ? tab : null);
}

/** The tab a project's `address` shows: the one it names (a link, even to a tab the user's view hides: it visits it,
 * docs/ui-simplification-design.md §2.3), else the first its view shows. Never the tab shown before, another
 * project's (ATM-1122: a project reached with no tab named took the last one's, so the order they were clicked in
 * decided it); a project's own last tab is in its address (its row's, its tab's) */
export function tabOf(address: string): ViewId {
  return namesView(address) ? viewOf(address) : firstProjectTab(customization.value);
}

/** The projects the Omniboard last left out (ATM-796): their ids, none when what is stored isn't a list of them */
function savedBoardHidden(): string[] {
  const hidden: unknown = getPref('boardHidden', []);
  return Array.isArray(hidden) ? hidden.filter((id): id is string => typeof id === 'string') : [];
}

function releaseNotesUnseen(): boolean {
  const version = dashboardVersion();
  const lastSeen = getPref('lastSeenVersion', '');
  return !!version && storageAvailable() && (lastSeen === '' || compareVersions(version, lastSeen) > 0);
}

export class DashboardState {
  /** The workspace shown (ADR-003 §5): its address's `/w/<w>`, else `default` */
  workspace = $state(workspaceOf(currentAddress()));
  /** The workspaces the server has (api/v2/workspaces); `default` alone until they load, or from an older server */
  workspaces = $state.raw<WorkspaceEntry[]>([{ id: DEFAULT_WORKSPACE, projects: 0 }]);
  /** The projects the server lists (api/projects) */
  projects = $state.raw<ProjectEntry[]>([]);
  /** Its remote projects (ATM-1043): on other machines, listed only, as this server reaches none */
  remote = $state.raw<RemoteProject[]>([]);
  /** The workspace whose list `projects` is (ATM-904: the sidebar's rows follow it); none between a switch and the new
   * workspace's list */
  listedIn = $state<string | null>(null);
  /** True once the project list has loaded */
  projectsLoaded = $state(false);
  /** The page shown: a project, the overview, how to add a project, or an unknown project (lib/routes.ts) */
  route = $state.raw<Route>({ page: 'project', id: '' });
  /** The project whose files are loaded, by id; null until one is shown */
  projectId = $state<string | null>(null);
  /** What the page offers to update: a newer dashboard on the server, a newer app (ATM-745) */
  readonly updates = new UpdateOffer(() => inApp);
  /** The overview shows only active projects (open work, or activity lately); remembered per browser */
  overviewActiveOnly = $state(getPref('overviewActiveOnly', true));
  /** The overview's tab, project cards or the board (T-259): /board in a link, else the last one chosen */
  overviewTab = $state<OverviewTab>(overviewTabOf(currentAddress()) ?? savedOverviewTab());
  /** The All projects board in a lane per project (T-260); remembered per browser */
  boardGroupByProject = $state(getPref('boardGroupByProject', false));
  /** The All projects board's search (T-261), over every project's tasks through api/search; remembered per browser */
  boardQuery = $state(getPref('boardQuery', ''));
  /** The All projects board: the active sprints' tasks (the default) or every task (T-340); remembered per browser */
  boardScope = $state<BoardScope>(getPref('boardScope', 'active') === 'all' ? 'all' : 'active');
  /** The projects the Omniboard last left out (ATM-796), by id: what it shows when its address doesn't say; remembered
   * per browser */
  boardHidden = $state.raw<string[]>(savedBoardHidden());
  /** The projects' colors picked for the All projects board (ATM-795), by project id: palette indices */
  projectColorPicks = $state.raw<Record<string, number>>(getPref('projectColors', {}));
  /** Every listed project's tasks and claims, for the overview's views across projects (Agents T-333, Activity T-328,
   * Progress T-329): loaded while the overview is shown, refreshed with it */
  projectSources = $state.raw<ProjectSource[]>([]);
  projectSourcesLoaded = $state(false);
  /** The overview's Agents timeline: its zoomed range and Live, apart from a project's (not saved) */
  overviewAgents = $state<{ agentsWindow: ViewWindow | null; agentsLive: boolean }>({
    agentsWindow: null,
    agentsLive: false,
  });
  /** The overview's Activity period, apart from a project's (not saved) */
  overviewActivity = $state<{ activityRange: ActivityRange }>({ activityRange: { preset: 'all' } });
  tasks = $state.raw<Task[]>([]);
  // Never mutated, only replaced on (re)load, so a plain Map in $state.raw is reactive enough
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  taskMap = $state.raw<ReadonlyMap<string, Task>>(new Map());
  projectName = $state(DEFAULT_PROJECT_NAME);
  /** tasks.json's meta, as loaded */
  meta = $state.raw<LoadedTasks['meta']>(undefined);
  /** The project's vocabularies (statuses with kinds, types, priorities, phase names), defaults where meta has none */
  vocab = $state.raw<Vocabulary>(DEFAULT_VOCABULARY);
  /** The collection whose tasks the page holds (ADR-019): the Inbox tab's the inbox's items, the other tabs' the
   * project's tasks */
  collection = $state<Collection>(collectionOfTab(tabOf(currentAddress())));
  /** What its policy turns on, as atm served it with them: a view shows a sprint, a priority, a claim or a review only
   * where it applies */
  features = $state.raw<Feature[]>([...EVERY_FEATURE]);

  /** Whether the collection shown has `feature`: on a project's page, its policy's; elsewhere (a settings preview of a
   * card) the tasks' */
  has(feature: Feature): boolean {
    return this.route.page !== 'project' || this.features.includes(feature);
  }
  /** Live claims by task ID (who works on what), from the optional claims.json; empty without it. */
  // Replaced on every (re)load, never mutated (like taskMap)
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  claims = $state.raw<ClaimMap>(new Map());
  /** The branch a task is shown from, when one of the project's linked git worktrees has it further along (T-179) */
  // Replaced on every (re)load, never mutated (like taskMap)
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  branches = $state.raw<ReadonlyMap<string, string>>(new Map());
  /** When the data was last loaded; "12 m ago" labels are relative to it. */
  loadedAt = $state(Date.now());
  /** True once tasks.json has loaded successfully at least once. */
  loaded = $state(false);

  /** tasks.json's size (characters), for the archive notice */
  tasksBytes = $state(0);
  /** What atm finds wrong with the task file as a whole, read as far as it can be (T-377) */
  fileProblems = $state<string[]>([]);
  /** atm's suggestion to archive, when tasks.json is over meta.archive's thresholds (T-372) */
  archiveHint = $state<LoadedTasks['archiveHint']>(null);
  /** Why a workspace change from a project's right-click was refused (ATM-845), until the next one; the status bar
   * shows it */
  workspaceNotice = $state<string | null>(null);
  /**
   * tasks-archive.json's tasks (DM-5), loaded only once a view needs history (D-5.2: wantArchive); empty until then,
   * and when there is no archive. A task in both files is shown from tasks.json (DM-5.2).
   */
  archive = $state.raw<Task[]>([]);
  archiveLoaded = $state(false);
  /** Whether the project's store keeps an archive, as atm served it with the tasks (ATM-1216): on sidedb it keeps
   * none, so no view shows an archive, nor asks for one */
  archiveMode = $state<ArchiveMode>('kept');
  /** Search, the lists and the graph include archived tasks ("Include archived") */
  includeArchived = $state(false);
  /** The ⋯ settings popup and the Filters popup are open: their buttons, and in the app the menu (T-512) */
  settingsOpen = $state(false);
  filtersOpen = $state(false);
  /** The app's sidebar is shown (T-515): its button, View ▸ Show Sidebar; remembered */
  sidebarOpen = $state(getPref('sidebarOpen', true));

  toggleSidebar() {
    this.sidebarOpen = !this.sidebarOpen;
    setPref('sidebarOpen', this.sidebarOpen);
  }

  /** What the sidebar shows (Settings ▸ Sidebar, ATM-1091; lib/sidebar-look.ts), remembered: its rows' and tabs'
   * project color at their left edge, how they name a project, and its tabs titled with their project or grouped */
  sidebarStripe = $state(getPref('sidebarStripe', true));
  sidebarProjectName = $state<ProjectNameShown>(knownProjectName(getPref('sidebarProjectName', 'both')));
  /** Pinned's and Open's layouts, each its own (ATM-1151); until set, the one layout both had before */
  sidebarTabLayouts = $state<TabLayouts>(
    knownTabLayouts(getPref('sidebarTabLayouts', {}), getPref('sidebarTabLayout', 'titled')),
  );

  setSidebarStripe(on: boolean) {
    this.sidebarStripe = on;
    setPref('sidebarStripe', on);
  }

  setSidebarProjectName(value: string) {
    this.sidebarProjectName = knownProjectName(value);
    setPref('sidebarProjectName', this.sidebarProjectName);
  }

  setSidebarTabLayout(section: TabSection, value: string) {
    this.sidebarTabLayouts = { ...this.sidebarTabLayouts, [section]: knownTabLayout(value) };
    setPref('sidebarTabLayouts', this.sidebarTabLayouts);
  }

  /** The sidebar's tabs one line each, or cards with the title and status of what they show (ATM-1110) */
  sidebarTabSize = $state<TabSize>(knownTabSize(getPref('sidebarTabSize', 'minimal')));

  setSidebarTabSize(value: string) {
    this.sidebarTabSize = knownTabSize(value);
    setPref('sidebarTabSize', this.sidebarTabSize);
  }

  /** Task `ref` of project `id` as a card tab shows it (ATM-1110): its name, its status's kind (atm's) and label, from the
   * project shown or one kept from before (T-525); null for a project not loaded, or a task it doesn't have */
  cardTask(id: string, ref: string): { name: string; kind: StatusKind | undefined; label: string } | null {
    let task: Task | undefined;
    let vocab: Vocabulary;
    if (id === this.projectId && this.loaded) [task, vocab] = [this.findTask(ref), this.vocab];
    else {
      const kept = this.kept.get(this.keptKey(id))?.loaded;
      if (!kept) return null;
      [task, vocab] = [findTask(ref, [kept.taskMap], kept.meta), kept.vocab];
    }
    return task ? { name: task.name, kind: taskKind(task), label: statusLabel(vocab, task.status) } : null;
  }

  /** The app's icon shows the needs-you count (Settings, T-517; the badge itself is T-518's); remembered */
  needsYouBadge = $state(getPref('needsYouBadge', true));

  setNeedsYouBadge(on: boolean) {
    this.needsYouBadge = on;
    setPref('needsYouBadge', on);
  }

  /** The app notifies when a project's needs-you count goes up (Settings, T-520); remembered */
  needsYouNotify = $state(getPref('needsYouNotify', true));

  setNeedsYouNotify(on: boolean) {
    this.needsYouNotify = on;
    setPref('needsYouNotify', on);
  }

  /** What counts as needing the user, its kinds and scope (Settings, ATM-1094; lib/needs-you-choice.ts); remembered */
  needsYouChoice = $state<NeedsYouChoice>(knownChoice(getPref('needsYouChoice', {})));

  setNeedsYouChoice(change: Partial<NeedsYouChoice>) {
    this.needsYouChoice = knownChoice({ ...this.needsYouChoice, ...change });
    setPref('needsYouChoice', { ...this.needsYouChoice });
  }

  /** The title bar shows the workspace's count (Settings, ATM-1094); remembered */
  needsYouTitle = $state(getPref('needsYouTitle', true));

  setNeedsYouTitle(on: boolean) {
    this.needsYouTitle = on;
    setPref('needsYouTitle', on);
  }

  /** The sidebar's project rows show their count (Settings, ATM-1094); remembered */
  needsYouTab = $state(getPref('needsYouTab', true));

  setNeedsYouTab(on: boolean) {
    this.needsYouTab = on;
    setPref('needsYouTab', on);
  }

  /** A project's page is shown */
  get onProject(): boolean {
    return this.route.page === 'project';
  }
  /** tasks.json's tasks, then the archived ones it doesn't have: the history views use these */
  history = $derived(
    this.archive.length ? [...this.tasks, ...this.archive.filter((t) => !this.taskMap.has(t.id))] : this.tasks,
  );
  /** The project's sprints and which sprint each task is in (lib/sprints.ts); read from phases until it is migrated */
  sprints = $state.raw<SprintModel>(NO_SPRINTS);
  /** The project's releases, with their figures, as atm serves them (ATM-720) */
  releases = $state.raw<Release[]>([]);
  /** The whole project's stats, progress and forecast, as atm serves them (ATM-722); null before they come */
  stats = $state.raw<ProjectStats | null>(null);
  /** How the project's syncing has gone, as atm says it (ATM-1215): null for a store that doesn't sync, and before it
   * comes */
  sync = $state.raw<SyncStatus | null>(null);
  /** The project's tasks counted and the values its filters offer, as atm counts them (ATM-1221, lib/tally.ts): the
   * header, the scope bar and the filters read these, not the tasks; null before it comes */
  tally = $state.raw<TaskTallies | null>(null);
  /** The values the filters offer: the working tasks', the archive's too while it is shown */
  offered = $derived(offeredValues(this.tally, this.includeArchived));
  /** The project's components, as atm serves them with the vocabulary, in their order; tasks name them by ID (T-323) */
  components = $derived(this.vocab.components);
  /** Open tasks left in closed sprints, which no loop takes until they are moved (T-323), as atm says it (ATM-719) */
  leftovers = $derived(this.tasks.filter((t) => t.derived?.in_closed_sprint === true));
  // Archived tasks by ID, for dependency stubs in the detail panel
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  archiveMap = $derived<ReadonlyMap<string, Task>>(new Map(this.archive.map((t) => [t.id, t])));
  /** How many tasks are archived: meta.archived (written by atm archive), else the loaded archive's size; none where
   * no archive is kept (ATM-1216), whatever a project moved to sidedb still has in its meta */
  archivedCount = $derived(
    this.archiveMode === 'not_needed'
      ? 0
      : typeof this.meta?.archived === 'number'
        ? this.meta.archived
        : this.archiveLoaded
          ? this.archive.length
          : 0,
  );

  /** The other listed projects, for a reference to another project's task (ADR-007 §7): their tasks when the overview
   * has loaded them, by the id a reference names them by (their meta.id) */
  otherProjects = $derived<OtherProject[]>(
    this.projects.map((p) => {
      const source = this.projectSources.find((s) => s.project.id === p.id);
      return { id: source?.meta?.id || p.id, name: p.name, tasks: source?.tasks };
    }),
  );

  /** The task a reference people type or link names (a key, an earlier prefix's key, an alias, the UUID; an ID before
   * task keys), among the loaded tasks and the archive */
  findTask(ref: string): Task | undefined {
    return findTask(ref, [this.taskMap, this.archiveMap], this.meta);
  }

  /** The other projects' tasks this project's tasks name, as the server found them there (ADR-007 §7, T-549): each
   * task view's `derived.foreign`, by reference */
  foreignTasks = $derived<ReadonlyMap<string, ForeignTask>>(
    // eslint-disable-next-line svelte/prefer-svelte-reactivity -- made anew from the tasks, never changed
    new Map(this.tasks.flatMap((t) => Object.entries(t.derived?.foreign ?? {}))),
  );

  /** How a dependency or related task shows: by its key, another project's as far as it is known (lib/keys.ts) */
  refOf(ref: string): RefView {
    return refView(
      ref,
      (id) => this.taskMap.get(id) ?? this.archiveMap.get(id),
      this.otherProjects,
      (r) => this.foreignTasks.get(r),
      this.workspace,
    );
  }

  /** The page's address as the last navigation left it, for what a page reads from its query (the Inbox's filter,
   * ATM-762): the router's, kept here so a component needn't read the router itself */
  address = $state(typeof location === 'undefined' ? '/' : currentAddress());

  /** The filters, the search and each page's settings, saved per project and window tab (ATM-1143) */
  readonly view = new ViewSettings(
    () => this.sprints,
    () => this.tab,
  );
  /** The tasks the lists, the board and the graph start from: tasks.json's, plus the archive's with Include archived */
  base = $derived(this.includeArchived ? this.history : this.tasks);
  /** The search, answered by atm (ATM-1214); asked by the layout as the text, the project or its data change */
  readonly search = new TaskSearch();
  /** Tasks matching the search, before the filters (the filter counts are based on these) */
  searched = $derived(this.search.matches(this.base, this.view.query));
  filtered = $derived(filterTasks(this.searched, this.view.filters, this.vocab, this.sprints));
  /** What the Kanban, List and Graph show, by sprint (the scope bar) */
  scope = $derived(scopeOf(this.sprints, this.view.sprintSelection));
  /** The tasks matching the search and the filters but Sprint, which scopes only the Kanban, List and Graph (T-323) */
  unscoped = $derived(
    filterTasks(this.searched, { ...this.view.filters, sprint: NO_VALUES }, this.vocab, this.sprints),
  );
  /**
   * The Progress tab's tasks: the history (archived tasks too, once loaded) matching the search and filters, except
   * the status and stage filters. Progress *is* the split by status, so those would make it meaningless (T-239).
   * Nor the Sprint filter: the tab shows every sprint and focuses one itself (T-323).
   */
  historyFiltered = $derived(
    filterTasks(
      this.search.matches(this.history, this.view.query),
      { ...this.view.filters, sprint: NO_VALUES, status: NO_VALUES, stage: NO_VALUES },
      this.vocab,
      this.sprints,
    ),
  );

  /** Task shown in the detail panel; the panel keeps its last content while closed. */
  detailId = $state<string | null>(null);
  detailOpen = $state(false);
  /** A task of the Omniboard is open over it (T-411): its project's data is loaded, the page is still the overview */
  peeking = $state(false);

  /** The selected view tab; mirrored in the address (/projects/<id>/kanban) */
  tab = $state<ViewId>(tabOf(currentAddress()));
  /** The List's groups as they apply: by sprint only where it shows more than one sprint */
  listGroups = $derived<ListGroupBy>(
    this.view.listGroupBy === 'sprint' && this.scope.kind !== 'all' && this.scope.kind !== 'several'
      ? 'none'
      : this.view.listGroupBy,
  );
  whatsNewOpen = $state(false);
  /** The open About or Help dialog: app-wide, not in the address (ATM-697); an older address's flag opens it */
  dialog = $state<DialogId | null>(null);
  /** The file open in the document viewer, from the address (?doc=<path>:L<n>), so it can be linked and Reload
   * keeps it (docs/compmd-viewer-design.md V2) */
  docRef = $state.raw<DocumentRef | null>(docOf(currentAddress()));
  /** "New" on the version until this version's release notes are opened once (FR-1.5). Without working storage
   * it could never be cleared, so it is not shown at all. */
  releaseNotesUnseen = $state(releaseNotesUnseen());

  // Light/dark mode and theme, per browser (FR-2.3, FR-3.2). "System" follows the OS setting, live.
  modePref = $state<ModePref>(
    isModePref(getPref('mode', 'system')) ? (getPref('mode', 'system') as ModePref) : 'system',
  );
  theme = $state(knownTheme(getPref('theme', 'default')));
  /** How the board is drawn (ATM-964), per browser like the theme: a drawn board's theme before then draws it still */
  boardStyle = $state<BoardStyle>(knownBoardStyle(getPref('board', ''), knownTheme(getPref('theme', 'default'))));
  /** The person's own theme colors, by mode (ATM-964): over the theme's, until another theme is chosen */
  themeColors = $state<ThemeOverrides>(knownOverrides(getPref('themeColors', {})));
  /** The document viewer's page (T-404), per browser like the theme */
  docStyle = $state<DocStyle>(knownDocStyle(getPref('docStyle', DEFAULT_DOC_STYLE)));
  /** The size of a document's text (ATM-691), per browser like its style */
  docSize = $state<DocSize>(knownDocSize(getPref('docSize', 'medium')));
  /** The layout: the app's sidebar, the web app's page (ATM-961: one each, no choice; a component test sets the app's) */
  layout: Layout = layoutIn(inApp);
  /** Whether the window has the app's sidebar: the app's (ATM-961); the web app has its project chooser instead */
  get withSidebar(): boolean {
    return this.layout === 'tab';
  }
  systemPrefersLight = $state(prefersLight());
  mode = $derived<Mode>(resolveMode(this.modePref, this.systemPrefersLight));

  // On by default (FR-6.1); the user's choice is remembered per browser (FR-6.2)
  autoRefresh = $state(getPref('autoRefresh', true));
  autoRefreshSeconds = $state(getPref('autoRefreshSeconds', 5));
  /** The page reacts to atm's changes instead of polling, in the app (T-506) and in the browser (ATM-1213): no refresh
   * settings, and the stored ones are ignored, not deleted */
  live = $state(true);
  /** A remote project is shown and its machine isn't connected (ATM-1039, docs/remote-projects-design.md §5.2): its
   * page keeps its last answer, dimmed and read-only, and reads again on a timer until the machine is back */
  remoteDown = $derived.by(() => {
    const home = this.projectId ? remoteHome(this.projectId) : undefined;
    return !!home && linkDown(machineLinks.of(home.machine)?.state);
  });
  /** Whether the List and the board load their tasks from atm a page at a time (ATM-1235, ATM-1236): not yet where a
   * page can't show what the loaded tasks do, until they go (ATM-1218): another collection (the inbox's items), a
   * remote project, phases read as sprints, tasks shown from a linked worktree */
  pagedViews = $derived(
    this.collection === 'tasks' &&
      !(this.projectId && remoteHome(this.projectId)) &&
      !this.sprints.derived &&
      this.branches.size === 0,
  );
  /** The machines the views across projects leave out now, as their connections say (ATM-1041,
   * docs/remote-projects-design.md §5.4): each with how many projects and why */
  absent = $derived(absentMachines(this.projects, (machine) => machineLinks.of(machine)?.state));
  /** The projects the views across projects show: the workspace's, but those on a machine that isn't connected */
  present = $derived(presentProjects(this.projects, this.absent));
  /** Whether the page polls: in the browser, with auto-refresh on (a remote page whose machine is away reads again on
   * its own timer: machines/RemoteStatus.svelte) */
  polls = $derived(!this.live && this.autoRefresh);

  #pendingNeedsYou = false;
  /** ?sprint= in the address (syncSprintParam): not until the project's view is restored, then replaced once, then
   * pushed */
  #sprintParam: 'pending' | 'restored' | 'synced' = 'pending';
  /** The addresses the filters and search wrote (syncFilterParams) whose echo hasn't come yet: an echo arrives after
   * them, maybe after a newer change (a search typed since), so it isn't followed back into them */
  // Nothing drawn reads it: a plain set
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  #filterEchoes = new Set<string>();
  /** What the page asks the server, and when: the project list, the project's files, the archive (ATM-1143) */
  readonly loader = new PageLoader(this);
  /** The task opened on the Omniboard whose details show once its project's data is in */
  #peekTask: string | null = null;
  // The main worktree's tasks as loaded, and the project's worktrees: `tasks` is the two merged
  #mainTasks: Task[] = [];
  #worktrees: Worktree[] = [];
  /** The tasks as last loaded (what `tasks` was made from) */
  #loaded: LoadedTasks | undefined;
  /** The projects shown lately, by workspace and ID, as last loaded (T-525): going back to one (an app tab, the
   * picker, Back) shows it at once, and the load that follows finds it unchanged or brings what changed */
  readonly kept = new ProjectCache();

  /** Include the archived tasks or not: never where no archive is kept (ATM-1216; the app's menu can still ask) */
  setIncludeArchived(on: boolean) {
    if (on && this.archiveMode === 'not_needed') return;
    this.includeArchived = on;
    if (on) this.loader.wantArchive();
  }

  /** The page the address names, with the projects listed now (the loader's): the project to load, or null for a page
   * without one */
  showRoute(): string | null {
    this.projectsLoaded = true;
    this.route = routeFor(this.projects, currentAddress());
    if (this.route.page !== 'project') {
      // A task's details belong to its project's page (Back from a task opened on the overview), unless the task was
      // opened on the Omniboard (T-411)
      if (!this.peeking) this.detailOpen = false;
      return null;
    }
    this.peeking = false;
    // The landing page showing the one project: the address becomes the project's, so tabs and links name it
    if (projectOf(currentAddress()) === null) navigate(withProject(currentAddress(), this.route.id), { replace: true });
    if (this.route.id !== this.projectId) {
      this.switchProject(this.route.id);
      this.showKept(this.route.id);
    }
    // The project page wasn't shown, so nothing followed the tab in the link that opened it; without one, its first
    this.#showTab(currentAddress());
    return this.route.id;
  }

  /** The tab project `address` names, or its first (`tabOf`), shown; a tab it names becomes the project's own, opened
   * the next time it is (ATM-1074) */
  #showTab(address: string) {
    this.tab = tabOf(address);
    if (this.route.page === 'project' && this.route.id && namesView(address)) rememberTab(this.route.id, this.tab);
    this.#followCollection();
  }

  /** The key a project's `collection` is kept under: its workspace's and its own, and the inbox's apart from its tasks */
  keptKey(id: string, collection: Collection = 'tasks'): string {
    return collection === 'tasks' ? `${this.workspace}/${id}` : `${this.workspace}/${id}?${collection}`;
  }

  /** Show project `id` at once from what was kept of it, with its saved view, the page's view and task from the
   * address (T-525); the load that follows brings what changed. Whether it was kept. */
  private showKept(id: string): boolean {
    const kept = this.kept.get(this.keptKey(id, this.collection));
    if (!kept) return false;
    this.loader.resumeProject(kept);
    this.#worktrees = kept.worktrees;
    this.apply(kept.loaded, kept.claims);
    this.restoreView();
    this.#showTab(currentAddress());
    this.loaded = true;
    const task = taskOf(currentAddress());
    if (task) this.openAddressed(task);
    return true;
  }

  /** Project `id`'s name: its own, once loaded (its page's title), else as the workspace lists it; none when unknown */
  nameOf(id: string): string | undefined {
    return this.kept.names[this.keptKey(id)] ?? this.projects.find((p) => p.id === id)?.name;
  }

  /** Project `id`'s own name as its page shows it: a remote one's with its machine's (`ATM @ build-box`, ATM-1039) */
  #named(id: string | null, name: string): string {
    const home = id ? remoteHome(id) : undefined;
    return home ? onMachine(name, home.machineName) : name;
  }

  /** Keep project `id` as loaded now, the latest of the few kept */
  #keep(id: string) {
    if (!this.#loaded) return;
    this.kept.keep(this.keptKey(id, this.#loaded.collection), this.#named(id, this.#loaded.projectName), {
      ...this.loader.projectValidators(),
      loaded: this.#loaded,
      claims: this.claims,
      worktrees: this.#worktrees,
    });
  }

  /** Forget the shown project's data and view state, so the next load brings in `id`'s files and saved view. */
  private switchProject(id: string) {
    this.projectId = id;
    // The collection its address's tab shows, kept or loaded
    this.collection = collectionOfTab(tabOf(currentAddress()));
    this.loaded = false;
    this.loader.forgetProject();
    this.#forgetCollection();
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    this.claims = new Map();
    this.#worktrees = [];
    this.stats = null;
    this.sync = null;
    this.projectName = DEFAULT_PROJECT_NAME;
    this.detailId = null;
    this.view.key = null;
    this.#sprintParam = 'pending';
  }

  /** Forget the tasks shown, their collection's (ADR-019): the project's tasks, or its inbox's items */
  #forgetCollection() {
    this.tally = null;
    this.archive = [];
    this.archiveLoaded = false;
    this.includeArchived = false;
    this.tasks = [];
    // Replaced whole, never mutated (like on a load)
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    this.taskMap = new Map();
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    this.branches = new Map();
    this.#mainTasks = [];
    this.meta = undefined;
    this.#loaded = undefined;
    this.vocab = DEFAULT_VOCABULARY;
    this.features = [...EVERY_FEATURE];
    this.archiveMode = 'kept';
    this.sprints = NO_SPRINTS;
    this.releases = [];
    this.detailOpen = false;
  }

  /** The collection the tab shown shows, its tasks held: another collection's are forgotten, the page shows it from
   * what was kept of it, and a load brings it (the Inbox's items, the other tabs' tasks: one set of views for both,
   * docs/inbox-as-tasks-design.md §5) */
  #followCollection() {
    const wanted = this.peeking ? 'tasks' : collectionOfTab(this.tab);
    if (wanted === this.collection) return;
    this.collection = wanted;
    const id = this.projectId;
    if (!id || this.route.page !== 'project') return;
    this.loaded = false;
    this.loader.forgetProject();
    this.#forgetCollection();
    this.showKept(id);
    void this.loader.reload();
  }

  /** Show project `id`, or the overview for null (a new history entry, so Back returns). With `needsYou`, the project
   * opens on the Kanban board filtered to the tasks in review and blocked; with `task`, with that task's details open;
   * with `view`, on that tab. */
  openProject(
    id: string | null,
    { needsYou = false, task, view }: { needsYou?: boolean; task?: string; view?: ViewId } = {},
  ) {
    let address = this.projectAddress(id);
    if (id !== null && needsYou) {
      address = withView(address, 'kanban');
      this.#pendingNeedsYou = true;
    } else if (id !== null && view) address = withView(address, view);
    // The task's details open once its project has loaded (fetchAndApply)
    if (id !== null && task) address = withTask(address, task);
    navigate(address);
  }

  /** Where project `id` (the overview for null) is, from here: what openProject goes to, and the app opens in a new
   * tab (T-515) */
  projectAddress(id: string | null): string {
    // Another project's filters and sprints are not this one's (ATM-894): it opens on the tab's own, or the defaults.
    // Nor is its tab: it opens on the one it was last on, or its first (ATM-1074)
    const address = withoutFilterParams(withProject(currentAddress(), id, this.overviewTab));
    return id === null ? address : onOwnTab(address, id, shownProjectTabs(customization.value));
  }

  /** The address changed (a link, Back, or the dashboard's own move): pick up the dialog, the document, the tab and
   * the task, and the page when it names another one. */
  onNavigate() {
    const address = currentAddress();
    this.address = address;
    // The same document stays the same reference (its own moves land here too): the viewer doesn't load it again
    const docRef = docOf(address);
    if (JSON.stringify(docRef) !== JSON.stringify(this.docRef)) this.docRef = docRef;
    // Before the project list is in, the first load reads the page from the address itself
    if (!this.projectsLoaded) return;
    // An overview tab from the address (Back, a link) is the last one shown, so it is remembered too
    const overviewTab = overviewTabOf(address);
    if (overviewTab) {
      this.overviewTab = overviewTab;
      setPref('overviewTab', overviewTab);
    }
    const route = routeFor(this.projects, address);
    if (workspaceOf(address) !== this.workspace || JSON.stringify(route) !== JSON.stringify(this.route)) {
      // Another page: a task opened on the Omniboard closes with it
      if (this.peeking) {
        this.peeking = false;
        this.detailOpen = false;
      }
      // A project of this workspace shown lately: at once, from what was kept of it, before the workspace's list and
      // its files are asked again (T-525: each switch of tab waited for both, showing nothing meanwhile)
      if (
        route.page === 'project' &&
        route.id !== this.projectId &&
        workspaceOf(address) === this.workspace &&
        this.kept.has(this.keptKey(route.id, collectionOfTab(tabOf(address))))
      ) {
        this.route = route;
        this.switchProject(route.id);
        this.showKept(route.id);
      }
      void this.loader.reload();
      return;
    }
    if (route.page !== 'project' || !this.loaded) return;
    this.#showTab(address);
    // Back past a task's details closes them, Forward opens them again. A link to the task already open, written
    // another way (`~ATM-10`, `atm-10`, an alias), still puts its key in the address
    if (!this.peeking) {
      const task = taskOf(address);
      if (task === null) this.detailOpen = false;
      else this.openAddressed(task);
    }
    if (this.#sprintParam === 'pending') return;
    // Another of the app's tabs of the project shown: its own view (ATM-894)
    this.followTab();
    // Back, a tab's own address, or a link to other filters of the project shown (T-323, ATM-894); never the echo of
    // the address the filters wrote themselves, which arrives after them (a search typed since would be undone)
    if (this.#filterEchoes.delete(address)) return;
    // A step of its own (Back, a link, another tab): what was waiting for an echo is past
    this.#filterEchoes.clear();
    this.followFilterParams(address);
  }

  /** Show workspace `id`: in the app, in either layout, its own tabs as the window left them (ATM-842); in the webapp
   * (docs/workspaces-sidebar-design.md §7) the page it last showed here, or its landing page, a new history entry.
   * Never this page carried over: a project of this workspace isn't the other's */
  openWorkspace(id: string) {
    if (id === this.workspace) return;
    if (inApp && appTabs.perWorkspace) {
      // The tab left keeps where its page is scrolled, as a tab switch does
      rememberScroll();
      if (appTabs.switchTo(id) !== null) showTab();
      return;
    }
    // The Workspaces screen is no workspace's own page: left from it (its Open workspace, the web app's way to another
    // workspace, ATM-907), coming back opens the page shown before it, or the landing page, never the screen again
    if (!namesWorkspaces(currentAddress())) this.#lastShown[this.workspace] = currentAddress();
    navigate(this.#lastShown[id] ?? withWorkspace('/', id));
  }
  /** Each workspace's page shown last in this window, as a switch left it (not drawn: no reactivity needed) */
  #lastShown: Record<string, string> = {};

  /** Project `id` as workspace `workspace` lists it: the shown one's list, another's as last kept (the app's
   * project-focused strip has tabs of several workspaces, ATM-845); none when unknown */
  projectIn(workspace: string, id: string): ProjectEntry | undefined {
    const listed = workspace === this.workspace ? this.projects : (keptProjects(workspace)?.projects ?? []);
    return listed.find((p) => p.id === id);
  }

  /** The Workspaces screen (ATM-844) at `at`, on the workspace shown unless it says otherwise: as Settings opens
   * (ATM-964), in the app the one Workspaces tab, shown again (there) if it is open, else a new one */
  openWorkspaces(at: Parameters<typeof workspacesPage>[0] = { selected: this.workspace }) {
    openPage(this.workspacesScreen(at), namesWorkspaces);
  }

  /** The Settings page on `section` (ATM-964, docs/settings-page-design.md §3), in the workspace shown: in the app,
   * the one Settings tab, shown again if it is open, else a new one; in the browser, the page */
  openSettings(section: SettingsSection = 'look') {
    openPage(withWorkspace(settingsPage(section), this.workspace), namesSettings);
  }

  /** The Help page (ATM-964, docs/settings-page-design.md §4) on `topic`, as Settings opens */
  openHelp(topic: string | null = null) {
    openPage(withWorkspace(helpPage(topic), this.workspace), namesHelp);
  }

  /** The Workspaces screen's page `at`, in the workspace shown: following it keeps the window there (tab-focused, a page
   * of another workspace takes the window to it, ATM-842) */
  workspacesScreen(at: Parameters<typeof workspacesPage>[0]): string {
    return withWorkspace(workspacesPage(at), this.workspace);
  }

  /** The project's data is in (the loader's): its page shown, with its saved view the first time */
  showProjectData() {
    const first = !this.loaded;
    if (first) this.restoreView();
    if (this.#pendingNeedsYou) {
      // Opened from an overview card's "needs you": only what waits for a review or a decision
      this.#pendingNeedsYou = false;
      const status = this.vocab.statuses.filter((s) => s.kind === 'review' || s.kind === 'blocked').map((s) => s.id);
      const none = Object.fromEntries(FILTER_GROUPS.map((g) => [g, []])) as unknown as Record<FilterGroup, string[]>;
      this.view.filters = filtersFrom({ ...none, status });
    }
    this.loaded = true;
    // A task's address (?task=, a link, or an overview card's "needs you" list): its details
    const task = first ? taskOf(currentAddress()) : null;
    if (task) this.openAddressed(task);
  }

  /** A task of the Omniboard's (T-411): its details open over the board, which stays (the page and the URL don't
   * change). Its project's data is loaded underneath, as its page would load it, without its saved view: that is
   * applied when the project's page opens. Closing the details, or another page, ends it. */
  async openOnBoard(projectId: string, taskId: string) {
    // Its tasks, never its inbox's items (the overview's address names no tab: switchProject asks for its tasks)
    if (projectId !== this.projectId || this.collection !== 'tasks') this.switchProject(projectId);
    this.peeking = true;
    this.#peekTask = taskId;
    await this.loader.peek(projectId);
  }

  /** The details of the task opened on the Omniboard, once its project's data is in (the loader's) */
  showPeeked() {
    const taskId = this.#peekTask;
    this.#peekTask = null;
    if (!taskId || !this.peeking || !this.projectId) return;
    if (this.findTask(taskId)) {
      this.showDetail(taskId);
      return;
    }
    // Not in the data loaded (the board and the project disagree for a moment): its project's page, as before
    this.peeking = false;
    this.openProject(this.projectId, { task: taskId });
  }

  /** Project `project`'s answer is in (the loader's, for the project shown): its tasks when they changed, its claims,
   * and its worktrees when they changed, its tally when it came (ATM-1221: before the tasks, whose view is checked
   * against it); then it is kept as shown (T-525) */
  showLoaded(
    project: string,
    answer: { loaded: LoadedTasks | null; claims: ClaimMap; worktrees: Worktree[] | null; tally?: TaskTallies | null },
  ) {
    if (answer.tally) this.tally = answer.tally;
    if (answer.worktrees) this.#worktrees = answer.worktrees;
    if (answer.loaded) this.apply(answer.loaded, answer.claims);
    else {
      // tasks.json is as it was: keep the tasks (no re-parse, no re-render); claims and the clock still move
      this.claims = answer.claims;
      if (answer.worktrees) this.mergeWorktrees();
      this.loadedAt = Date.now();
    }
    this.#keep(project);
  }

  /** Select an overview tab: remembered per browser, and in the URL so Back returns to the other */
  selectOverviewTab(tab: OverviewTab) {
    setPref('overviewTab', tab);
    if (tab !== this.overviewTab) {
      const params = addressParams(currentAddress());
      params.delete('project');
      params.set('overview', '');
      params.set('view', tab);
      navigate(formatAddress(params));
    }
    this.overviewTab = tab;
  }

  setBoardGroupByProject(on: boolean) {
    this.boardGroupByProject = on;
    setPref('boardGroupByProject', on);
  }

  setBoardScope(scope: BoardScope) {
    this.boardScope = scope;
    setPref('boardScope', scope);
  }

  /** The projects the Omniboard leaves out chosen (ATM-796): a step in the page's history, as another filter is, and
   * remembered for when its address doesn't say */
  setBoardHidden(hidden: string[]) {
    this.boardHidden = hidden;
    setPref('boardHidden', hidden);
    navigate(withBoardHidden(currentAddress(), hidden));
  }

  /** A project's color on the All projects board picked (ATM-795), or with `null` its own again; kept per browser */
  pickProjectColor(id: string, index: number | null) {
    const rest = Object.fromEntries(Object.entries(this.projectColorPicks).filter(([key]) => key !== id));
    this.projectColorPicks = index === null ? rest : { ...rest, [id]: index };
    setPref('projectColors', this.projectColorPicks);
  }

  setBoardQuery(query: string) {
    this.boardQuery = query;
    setPref('boardQuery', query);
  }

  setOverviewActiveOnly(on: boolean) {
    this.overviewActiveOnly = on;
    setPref('overviewActiveOnly', on);
  }

  setAutoRefresh(on: boolean) {
    this.autoRefresh = on;
    setPref('autoRefresh', on);
  }

  setModePref(pref: ModePref) {
    this.modePref = pref;
    setPref('mode', pref);
  }

  /** Another theme: its own colors, the person's given up (in both modes) */
  setTheme(id: string) {
    this.theme = knownTheme(id);
    setPref('theme', this.theme);
    this.resetThemeColors();
  }

  setBoardStyle(id: string) {
    // An unknown style is the plain cards (no theme to fall back on: this is a choice, not an upgrade)
    this.boardStyle = knownBoardStyle(id, '');
    setPref('board', this.boardStyle);
  }

  /** One of the theme's colors changed, in the mode shown: the theme is then the person's own (Custom) */
  setThemeColor(token: ThemeColor, color: string) {
    const mode = this.mode;
    this.themeColors = knownOverrides({ ...this.themeColors, [mode]: { ...this.themeColors[mode], [token]: color } });
    setPref('themeColors', this.themeColors as Record<string, Record<string, string>>);
  }

  /** Back to the theme's own colors */
  resetThemeColors() {
    this.themeColors = {};
    setPref('themeColors', {});
  }

  setDocStyle(id: string) {
    this.docStyle = knownDocStyle(id);
    setPref('docStyle', this.docStyle);
  }

  setDocSize(id: string) {
    this.docSize = knownDocSize(id);
    setPref('docSize', this.docSize);
  }

  setAutoRefreshSeconds(seconds: number) {
    this.autoRefreshSeconds = seconds;
    setPref('autoRefreshSeconds', seconds);
  }

  /** The List of the project's tasks in `status`, in every sprint, as the Overview counts them (its status counts'
   * links, ATM-756): the other filters and the search cleared, in place */
  showStatus(status: string) {
    // The filter in the address (ATM-894): one step, which a frozen Overview opens in a new tab with its filter
    navigate(this.statusesAddress(statusListAddress(currentAddress()), [status]));
  }

  /** `address` on the tasks in `statuses`, every sprint, nothing else (the Overview's and the Progress popup's links) */
  statusesAddress(address: string, statuses: readonly string[]): string {
    return statusesAddress(address, statuses, this.sprints.sprints.length > 0);
  }

  /** The address of task `task`'s details over this page (ATM-698): a card's and a row's link, for Copy Link and a new
   * tab; reads the page's address and tab so a card's link follows them (a Sprint filter written after the card was
   * drawn, ATM-776) */
  taskAddress(task: Task): string {
    void this.address;
    void this.tab;
    void this.projectId;
    const page = this.pageOfTask(taskLabel(task));
    if (page) return page;
    return withTask(currentAddress(), taskLabel(task));
  }

  /** Tab-focused, on a project's page (ATM-809, docs/tab-focused-layout-design.md §5.2, §8.2): where task `key` opens,
   * its own page in the tab; none elsewhere, where its details open over the page */
  private pageOfTask(key: string): string | null {
    if (!this.withSidebar || this.peeking || this.route.page !== 'project' || !this.projectId) return null;
    return taskPageAddress(currentAddress(), this.projectId, key);
  }

  /** A task's details, in the address (?task=) on a project's page: opening them is a new history entry, so Back
   * closes them; another task's replace them in place. A task opened on the Omniboard isn't in the address (T-411).
   * Tab-focused, the task's own page instead, in the tab, Back returning to where it was opened from (ATM-809) */
  showDetail(id: string) {
    const found = this.findTask(id);
    const page = found ? this.pageOfTask(taskLabel(found)) : null;
    if (page) {
      navigate(page);
      return;
    }
    const wasOpen = this.detailOpen;
    const task = this.openDetail(id);
    if (!task || this.peeking || this.route.page !== 'project') return;
    // The address names it by its key (ADR-007 §5), or its ID before task keys
    const address = withTask(currentAddress(), taskLabel(task));
    if (address !== currentAddress()) navigate(address, { replace: wasOpen });
  }

  /** Shows the details of the task `id` names (its key, an earlier prefix's key, an alias, its UUID), without changing
   * the address; the task, if one is found */
  private openDetail(id: string): Task | undefined {
    const task = this.findTask(id);
    if (!task) return undefined;
    this.detailId = task.id;
    this.detailOpen = true;
    return task;
  }

  /** The address names task `ref` (?task=): its details, and the address then names it by its current key (an
   * earlier prefix, an alias or the UUID becomes the key, in place) */
  private openAddressed(ref: string) {
    const task = this.openDetail(ref);
    if (!task || this.peeking || this.route.page !== 'project') return;
    // Only when the address names it otherwise; in place, keeping the entry's own state (the document viewer's depth,
    // which its Back goes by)
    if (taskOf(currentAddress()) === taskLabel(task)) return;
    navigate(withTask(currentAddress(), taskLabel(task)), { replace: true, state: entryState() });
  }

  /** Closes the details: Back, when they were opened over the page under them (ATM-696), so Back after the close
   * doesn't land on that page twice; else (a link, a reload) the entry replaced by the page */
  closeDetail() {
    this.detailOpen = false;
    this.peeking = false;
    const address = withTask(currentAddress(), null);
    if (address !== currentAddress()) closeTo(address);
  }

  openWhatsNew() {
    this.whatsNewOpen = true;
    const version = dashboardVersion();
    if (version) setPref('lastSeenVersion', version);
    this.releaseNotesUnseen = false;
  }

  closeWhatsNew() {
    this.whatsNewOpen = false;
  }

  /** Opens an app-wide dialog, above every tab: no step in any history (ATM-697) */
  openDialog(id: DialogId) {
    this.dialog = id;
  }

  closeDialog() {
    this.dialog = null;
  }

  /** Opens a file of the project in the document viewer: a new history entry, marked as the viewer's, so the
   * browser's Back (and the viewer's) returns to the previous document or to the task */
  /** Where document `ref` opens from this page, for a link: tab-focused, on a project's page, its own page in the tab
   * (ATM-809); else the viewer over this page (`?doc=`) */
  documentAddress(ref: DocumentRef): string {
    void this.address;
    const page = this.pageOfDocument(ref);
    return page ?? withDoc(currentAddress(), ref);
  }

  private pageOfDocument(ref: DocumentRef): string | null {
    if (!this.withSidebar || this.peeking || this.route.page !== 'project' || !this.projectId) return null;
    return documentPageAddress(currentAddress(), this.projectId, ref);
  }

  openDocument(ref: DocumentRef) {
    // Tab-focused, on a project's page: the document's own page, in the tab (ATM-809)
    const page = this.pageOfDocument(ref);
    if (page) {
      navigate(page);
      return;
    }
    this.docRef = ref;
    // How many of the viewer's entries lead here, so Close can go back past all of them
    const depth = documentDepth() + 1;
    navigate(withDoc(currentAddress(), ref), { state: { atmDocument: true, atmDocumentDepth: depth } });
  }

  /** The viewer's Back (its button, Escape): the previous history entry when this one was the viewer's own; for a
   * document opened from a link or a reload, closes it without a new history entry */
  documentBack() {
    if (documentDepth() > 0) {
      // The tab's history: the app's tab's own (ATM-694), else the browser's
      back(1);
      return;
    }
    this.closeDocument();
  }

  /** The viewer's Close: back past every document opened in it, to where the first was opened from (so the browser's
   * Back doesn't bring one back); a document opened from a link or a reload closes without a new history entry */
  closeDocument() {
    const depth = documentDepth();
    if (depth > 0) {
      back(depth);
      return;
    }
    this.docRef = null;
    navigate(withDoc(currentAddress(), null), { replace: true });
  }

  selectTab(tab: ViewId) {
    if (tab !== this.tab) navigate(withView(currentAddress(), tab));
    this.tab = tab;
    if (this.route.page === 'project' && this.route.id) rememberTab(this.route.id, tab);
    this.#followCollection();
  }

  /** This tab's view of the project shown (ATM-894): its filters, search, sorts and each page's settings, kept for the
   * window's session; the defaults when it has none. The page is the address's: one without a tab is the project's
   * Overview (ATM-751), not the one seen last. Then the filters and search the address names win (a link, Back) */
  private restoreView() {
    // The server's project id is meta.id (or stands in for it)
    this.view.key = projectKey(this.projectId ? { id: this.projectId } : this.meta, currentTab());
    this.view.apply(sanitizeView(readView(this.view.key), offeredValues(this.tally, false)));
    this.followFilterParams(currentAddress());
    this.#sprintParam = 'restored';
  }

  /** Another tab of the project shown (ATM-894): its own view, kept apart from this one's */
  private followTab() {
    const key = projectKey(this.projectId ? { id: this.projectId } : this.meta, currentTab());
    if (!this.view.key || key === this.view.key) return;
    this.view.key = key;
    this.view.apply(sanitizeView(readView(key), offeredValues(this.tally, false)));
  }

  /** The filters and search `address` names, when it names them (a link, Back, a tab's own address): the state's.
   * Each group keeps the values the Filters offer (filters.ts filterOptions: a status no task has yet is one, a type no
   * task has any more isn't); unknown sprints are dropped (filter-params.ts). A project without sprints keeps its
   * Sprint filter, which the address never names */
  private followFilterParams(address: string) {
    const linked = filterParamsOf(address, this.sprints);
    if (!linked) return;
    const offered = filterOptions(offeredValues(this.tally, false), this.vocab, this.sprints, this.components);
    const filters = Object.fromEntries(
      FILTER_GROUPS.map((g) => {
        if (g === 'sprint') return [g, this.sprints.sprints.length ? linked.filters.sprint : this.view.filters.sprint];
        const values = offered[g].map((o) => o.value);
        // A fresh set, never changed
        // eslint-disable-next-line svelte/prefer-svelte-reactivity
        return [g, new Set([...linked.filters[g]].filter((v) => values.includes(v)))];
      }),
    ) as unknown as Filters;
    if (sameFilters({ filters, query: linked.query }, { filters: this.view.filters, query: this.view.query })) return;
    this.view.filters = filters;
    this.view.query = linked.query;
  }

  /**
   * The filters and the search into the address (ATM-894; the Sprint filter first, T-323), so a tab's are its own, a
   * link shares them and Back returns to the previous ones; App runs it on every change. A filter change is a step, the
   * search's (a step a key would be too many) changes the entry; the first write after a view is restored too.
   */
  syncFilterParams() {
    const current = { filters: this.view.filters, query: this.view.query };
    if (this.#sprintParam === 'pending' || this.route.page !== 'project') return;
    // Only on the views they filter (ATM-784): a review's page, the Inbox and the Documents never gain them, nor a
    // task's page (ATM-805), whose tab reads as the default view
    if (!SPRINT_VIEWS.has(this.tab) || taskPageOf(currentAddress())) return;
    const sprints = this.sprints.sprints.length > 0;
    const address = withFilterParams(currentAddress(), current.filters, current.query, sprints);
    if (address === currentAddress()) {
      this.#sprintParam = 'synced';
      return;
    }
    const linked = filterParamsOf(currentAddress(), this.sprints);
    const searchOnly = linked !== null && sameFilters({ ...linked, query: current.query }, current);
    // A few at most wait for their echo; one that never came (another step first) is forgotten
    if (this.#filterEchoes.size > 8) this.#filterEchoes.clear();
    this.#filterEchoes.add(address);
    navigate(address, { replace: this.#sprintParam === 'restored' || searchOnly });
    this.#sprintParam = 'synced';
  }

  private apply(loaded: LoadedTasks, claims: ClaimMap) {
    this.tasksBytes = loaded.bytes;
    this.fileProblems = loaded.problems ?? [];
    this.archiveHint = loaded.archiveHint ?? null;
    this.meta = loaded.meta;
    this.#loaded = loaded;
    this.vocab = loaded.vocab ?? DEFAULT_VOCABULARY;
    this.features = loaded.features ?? [...EVERY_FEATURE];
    this.archiveMode = loaded.archive ?? 'kept';
    // Turned on before it was known there is none (a project moved to sidedb): off, so nothing asks for one
    if (this.archiveMode === 'not_needed') this.includeArchived = false;
    this.sprints = loaded.sprints ?? NO_SPRINTS;
    this.releases = loaded.releases ?? [];
    this.#mainTasks = loaded.tasks;
    this.tasks = loaded.tasks;
    this.taskMap = loaded.taskMap;
    this.mergeWorktrees();
    this.projectName = this.#named(this.projectId, loaded.projectName);
    this.claims = claims;
    this.loadedAt = Date.now();
  }

  /** Show each task from the worktree where it got furthest (lib/worktrees.ts): the worktrees' copies are of the
   * project's tasks, so another collection's are shown as loaded */
  private mergeWorktrees() {
    const copies = (this.#loaded?.collection ?? 'tasks') === 'tasks' ? this.#worktrees : [];
    const merged = mergeWorktrees(this.#mainTasks, copies);
    if (merged.tasks !== this.tasks) {
      this.tasks = merged.tasks;
      // eslint-disable-next-line svelte/prefer-svelte-reactivity
      this.taskMap = new Map(merged.tasks.map((t) => [t.id, t]));
    }
    if (merged.branches.size || this.branches.size) this.branches = merged.branches;
  }
}

function prefersLight(): boolean {
  return typeof matchMedia === 'function' && matchMedia('(prefers-color-scheme: light)').matches;
}

export const dashboard = new DashboardState();

// A change to a remote project whose link dropped before its answer may or may not have been made: the page reads
// again before it is offered again (ATM-1039, docs/remote-projects-design.md §5.2)
onWriteLost(() => void dashboard.loader.reload());
