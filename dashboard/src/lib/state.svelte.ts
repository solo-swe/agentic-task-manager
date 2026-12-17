import { browserFetch, inApp } from './api/http';
import { listRemoteProjects, onWriteLost, remoteHome, setRemoteHomes, type RemoteListing } from './api/remote';
import { keepProjects, keptProjects } from './kept-projects';
import { linkDown } from './machine-link';
import { machineLinks } from './machines/links.svelte';
import {
  absentMachines,
  onMachine,
  presentProjects,
  remoteEntries,
  remoteSources,
  returnedMachines,
  sourceKey,
  type AbsentMachine,
  type RemoteEntry,
} from './remote-projects';
import {
  checkAppUpdate,
  installAppUpdate,
  RESTART_WAIT_MS,
  restartApp,
  UPDATE_CHECK_MS,
  type AppUpdate,
  type ReleaseStatus,
} from './api/updates';
import { apiWorkspace, DEFAULT_WORKSPACE, setApiWorkspace } from './api/workspace';
import { loadClaims, type ClaimMap } from './claims';
import {
  DEFAULT_PROJECT_NAME,
  loadArchive,
  loadProjects,
  loadTasks,
  loadWorkspaces,
  newBuildReady,
  serverBuild,
  type LoadedTasks,
  type ProjectEntry,
  type RemoteProject,
  type Validators,
  type WorkspaceEntry,
} from './load';
import { compareVersions } from './changelog';
import { getPref, setPref, storageAvailable } from './prefs';
import { dashboardBuild, dashboardVersion } from './release-notes';
import { knownProjectName, knownTabLayout, type ProjectNameShown, type TabLayout } from './sidebar-look';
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
  searchTasks,
  sprintSelection as appliedSprintSelection,
  toggleFilter,
  type FilterGroup,
  type Filters,
  type ListSort,
} from './filters';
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
import { availableView, shownOr } from './customization';
import { customization } from './customization.svelte';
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
import type { BurndownRange } from './burndown';
import type { ActivityRange } from './insights';
import type { ViewWindow } from './time-window';
import type { Task } from './types';
import type { ForeignTask, Stats } from '$generated/types';
import { loadStats } from './stats';
import { findTask, refView, taskLabel, type OtherProject, type RefView } from './keys';
import { latest, type Ticket } from './latest';
import type { ListGroupBy } from './list-groups';
import { loadProjectSources, type ProjectSource } from './overview-data';
import { scopeOf } from './scope';
import { statusListAddress } from './sprint-param';
import { filterParamsOf, sameFilters, statusesAddress, withFilterParams, withoutFilterParams } from './filter-params';
import type { Release } from './releases';
import { NO_SPRINTS, type SprintModel } from './sprints';
import { DEFAULT_VOCABULARY, type Vocabulary } from './vocab';
import { loadWorktrees, mergeWorktrees, type Worktree, type WorktreesResult } from './worktrees';
import {
  defaultView,
  forgetSavedViews,
  projectKey,
  readView,
  sanitizeView,
  writeView,
  type SavedView,
} from './view-store';

/** A project as last loaded, kept to show it again at once (T-525) */
interface KeptProject {
  loaded: LoadedTasks;
  validators: Validators | undefined;
  claims: ClaimMap;
  worktrees: Worktree[];
  worktreesValidators: Validators | undefined;
}
/** How many projects are kept */
const KEPT_PROJECTS = 8;

const RELOAD_SPIN_MS = 400;
/** How long the list waits for a machine's projects (ATM-1039): one slower, or away, shows its last answer */
const REMOTE_LIST_MS = 3000;
/** A filter group with nothing selected ("All"), for the groups the Progress tab doesn't apply */
const NO_VALUES = emptyFilters().status;

/** All projects' last tab, if the user's All Projects view still shows it; else the first it shows (ATM-903) */
function savedOverviewTab(): OverviewTab {
  const tab = getPref('overviewTab', 'projects');
  const c = customization.value;
  return shownOr(availableView(c, 'all', c.all_projects_view), isOverviewTab(tab) ? tab : null);
}

/** The tab a project's `address` shows: the one it names (a link, even to a tab the user's view hides: it visits it,
 * docs/ui-simplification-design.md §2.3), else `current` if the project's view shows it, else the first it shows */
function tabOf(address: string, current: ViewId | null): ViewId {
  if (namesView(address)) return viewOf(address);
  const c = customization.value;
  return shownOr(availableView(c, 'project', c.project_view), current);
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
  /** The server holds a newer dashboard than this page (after a plugin update): a bar offers to reload */
  newVersionReady = $state(false);
  /** The atm version of that dashboard, when the server says it (ATM-891: "atm 0.48.0 is ready") */
  newVersion = $state<string | null>(null);
  /** In the atm app, a newer version of the app it can install (T-483): a bar offers it, never installs by itself */
  appUpdate = $state.raw<AppUpdate | null>(null);
  /** What Check for Updates found, when it offers nothing (ATM-908): up to date, a build that doesn't update itself,
   * or why the check failed; until it is closed or an update is offered */
  updateAnswer = $state.raw<Exclude<ReleaseStatus, { status: 'available' }> | null>(null);
  /** Where the offered update's install is (T-526): downloading, installing, restarting, or installed and waiting for
   * Restart Now (the app didn't restart by itself); null before the click and after a failure */
  updateStep = $state<'downloading' | 'installing' | 'restarting' | 'installed' | null>(null);
  /** The download's bytes so far, and the archive's size when the app knows it */
  updateDownload = $state.raw<{ downloaded: number; total: number | null } | null>(null);
  /** The install has started and not failed: the bar's buttons wait */
  get installingUpdate() {
    return this.updateStep !== null && this.updateStep !== 'installed';
  }
  /** Why the last install failed, shown on the bar */
  updateError = $state<string | null>(null);
  #updateCheckedAt = 0;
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
  /** Message from a failed initial load; shown instead of the task grid. */
  loadError = $state<string | null>(null);
  reloading = $state(false);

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
  sidebarTabLayout = $state<TabLayout>(knownTabLayout(getPref('sidebarTabLayout', 'titled')));

  setSidebarStripe(on: boolean) {
    this.sidebarStripe = on;
    setPref('sidebarStripe', on);
  }

  setSidebarProjectName(value: string) {
    this.sidebarProjectName = knownProjectName(value);
    setPref('sidebarProjectName', this.sidebarProjectName);
  }

  setSidebarTabLayout(value: string) {
    this.sidebarTabLayout = knownTabLayout(value);
    setPref('sidebarTabLayout', this.sidebarTabLayout);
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
  stats = $state.raw<Stats | null>(null);
  /** The project's components, as atm serves them with the vocabulary, in their order; tasks name them by ID (T-323) */
  components = $derived(this.vocab.components);
  /** Open tasks left in closed sprints, which no loop takes until they are moved (T-323), as atm says it (ATM-719) */
  leftovers = $derived(this.tasks.filter((t) => t.derived?.in_closed_sprint === true));
  // Archived tasks by ID, for dependency stubs in the detail panel
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  archiveMap = $derived<ReadonlyMap<string, Task>>(new Map(this.archive.map((t) => [t.id, t])));
  /** How many tasks are archived: meta.archived (written by atm archive), else the loaded archive's size */
  archivedCount = $derived(
    typeof this.meta?.archived === 'number' ? this.meta.archived : this.archiveLoaded ? this.archive.length : 0,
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

  filters = $state.raw<Filters>(emptyFilters());
  /** Keyword search over ID, name, description and type; part of the saved view */
  query = $state('');
  /** Tasks matching the search, before the phase/type/status filters (the filter counts are based on these) */
  /** The tasks the lists, the board and the graph start from: tasks.json's, plus the archive's with Include archived */
  base = $derived(this.includeArchived ? this.history : this.tasks);
  searched = $derived(searchTasks(this.base, this.query));
  filtered = $derived(filterTasks(this.searched, this.filters, this.vocab, this.sprints));
  /** The Sprint filter as it applies: "the active sprint" selects nothing while no sprint is active */
  sprintSelection = $derived(appliedSprintSelection(this.filters.sprint, this.sprints));
  /** What the Kanban, List and Graph show, by sprint (the scope bar) */
  scope = $derived(scopeOf(this.sprints, this.sprintSelection));
  /** Filters other than Sprint, or a search, narrow the board within its sprints (the scope bar says "filtered") */
  narrowed = $derived(
    this.query.trim() !== '' || FILTER_GROUPS.some((g) => g !== 'sprint' && this.filters[g].size > 0),
  );
  /** The tasks matching the search and the filters but Sprint, which scopes only the Kanban, List and Graph (T-323) */
  unscoped = $derived(filterTasks(this.searched, { ...this.filters, sprint: NO_VALUES }, this.vocab, this.sprints));
  /**
   * The Progress tab's tasks: the history (archived tasks too, once loaded) matching the search and filters, except
   * the status and stage filters. Progress *is* the split by status, so those would make it meaningless (T-239).
   * Nor the Sprint filter: the tab shows every sprint and focuses one itself (T-323).
   */
  historyFiltered = $derived(
    filterTasks(
      searchTasks(this.history, this.query),
      { ...this.filters, sprint: NO_VALUES, status: NO_VALUES, stage: NO_VALUES },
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
  tab = $state<ViewId>(tabOf(currentAddress(), null));
  kanbanGroupBySprint = $state(false);
  kanbanShowSkipped = $state(false);
  /** The Kanban done column shows every card, not just the most recent */
  kanbanShowAllDone = $state(false);
  /** The List tab's order: as in the file, or by priority */
  listSort = $state<ListSort>('file');
  /** The List tab's groups, and whether its closed sprints are open (part of the saved view) */
  listGroupBy = $state<ListGroupBy>('sprint');
  listShowClosed = $state(false);
  /** The List's groups as they apply: by sprint only where it shows more than one sprint */
  listGroups = $derived<ListGroupBy>(
    this.listGroupBy === 'sprint' && this.scope.kind !== 'all' && this.scope.kind !== 'several'
      ? 'none'
      : this.listGroupBy,
  );
  /** The sprint the Progress tab focuses on (its ID, BACKLOG, or ACTIVE: the active one); null for all of them */
  progressSprint = $state<string | null>(defaultView().progressSprint);
  /** The filter panel's Sprint group lists the closed sprints too (part of the saved view) */
  filterClosedSprints = $state(false);
  /** The Progress tab's burndown range (part of the saved view) */
  progressRange = $state<BurndownRange>('sprint');
  /** Tasks outside the search and filters: left out of the graph, or grayed out in it */
  graphFiltered = $state<'hide' | 'dim'>('hide');
  /** The graph grays out done tasks, whatever the filters (part of the saved view) */
  graphDimDone = $state(false);
  /** The graph keeps the matching tasks fitted; panning or zooming turns it off (part of the saved view) */
  graphAutoFit = $state(true);
  /** What auto-fit keeps fitted, set by the fit buttons (part of the saved view) */
  graphFitTarget = $state<'all' | 'matches'>('matches');
  /** The graph's zoom and position once the user moved it; null while it is the automatic view */
  graphView = $state.raw<{ k: number; x: number; y: number } | null>(null);
  /** The Agents tab's zoomed time range; null shows everything */
  agentsWindow = $state.raw<ViewWindow | null>(null);
  /** The Agents timeline runs up to now and moves with time */
  agentsLive = $state(false);
  /** The period the Activity panel shows */
  activityRange = $state.raw<ActivityRange>({ preset: 'all' });
  /** Where this project's view is saved; set once the first load says which project this is */
  viewKey = $state<string | null>(null);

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
  /** In the atm app the page reacts to the app's changes instead of polling (T-506): no refresh settings there, and
   * the stored ones are ignored, not deleted */
  live = $state(inApp);
  /** A remote project is shown and its machine isn't connected (ATM-1039, docs/remote-projects-design.md §5.2): its
   * page keeps its last answer, dimmed and read-only, and reads again on a timer until the machine is back */
  remoteDown = $derived.by(() => {
    const home = this.projectId ? remoteHome(this.projectId) : undefined;
    return !!home && linkDown(machineLinks.of(home.machine)?.state);
  });
  /** The machines the views across projects leave out now, as their connections say (ATM-1041,
   * docs/remote-projects-design.md §5.4): each with how many projects and why */
  absent = $derived(absentMachines(this.projects, (machine) => machineLinks.of(machine)?.state));
  /** The projects the views across projects show: the workspace's, but those on a machine that isn't connected */
  present = $derived(presentProjects(this.projects, this.absent));
  /** Whether the page polls: in the browser, with auto-refresh on (a remote page whose machine is away reads again on
   * its own timer: machines/RemoteStatus.svelte) */
  polls = $derived(!this.live && this.autoRefresh);

  // The last tasks.json's ETag / Last-Modified: polls ask whether it changed, and skip the work when it hasn't
  #validators: Validators | undefined;
  #projectsValidators: Validators | undefined;
  #pendingNeedsYou = false;
  /** ?sprint= in the address (syncSprintParam): not until the project's view is restored, then replaced once, then
   * pushed */
  #sprintParam: 'pending' | 'restored' | 'synced' = 'pending';
  /** The old per-project views are removed on the first load (ATM-894) */
  #savedViewsForgotten = false;
  /** The addresses the filters and search wrote (syncFilterParams) whose echo hasn't come yet: an echo arrives after
   * them, maybe after a newer change (a search typed since), so it isn't followed back into them */
  // Nothing drawn reads it: a plain set
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  #filterEchoes = new Set<string>();
  // The build the server last said it holds, and the one dismissed in this page (for when storage is unavailable)
  #serverBuild: string | null = null;
  #dismissedBuild = '';
  #archiveValidators: Validators | undefined;
  #archiveWanted = false;
  /** What is shown, by workspace and project: a load's answer applies only while it is (ATM-675) */
  #shownKey = () => (this.projectId === null ? '' : this.#keptKey(this.projectId));
  /** The page's loads (fetchAndApply, a task opened on the Omniboard), the archive's and the overview's: only the
   * latest one's answer is applied, and only while what it was for is shown (ATM-675, audit D1) */
  #loads = latest(this.#shownKey);
  #archiveLoads = latest(this.#shownKey);
  #sourcesLoads = latest(() => this.workspace);
  /** The task opened on the Omniboard whose details show once its project's data is in */
  #peekTask: string | null = null;
  // The main worktree's tasks as loaded, and the project's worktrees: `tasks` is the two merged
  #mainTasks: Task[] = [];
  #worktrees: Worktree[] = [];
  #worktreesValidators: Validators | undefined;
  /** The tasks as last loaded (what `tasks` was made from) */
  #loaded: LoadedTasks | undefined;
  /** The projects shown lately, by workspace and ID, as last loaded (T-525): going back to one (an app tab, the
   * picker, Back) shows it at once, and the load that follows finds it unchanged or brings what changed. Not
   * reactive: nothing draws from it (keptNames is what the tabs show) */
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  #kept = new Map<string, KeptProject>();

  /**
   * A view needs history (D-5.2): load the archive now, and keep it current with the polls from then on. Failures
   * are logged only; the views then show tasks.json alone.
   */
  wantArchive() {
    if (this.#archiveWanted) return;
    this.#archiveWanted = true;
    void this.refreshArchive().catch((e) => console.error('Loading the archive failed:', e));
  }

  setIncludeArchived(on: boolean) {
    this.includeArchived = on;
    if (on) this.wantArchive();
  }

  private async refreshArchive() {
    if (!this.projectId) return;
    const key = this.#shownKey();
    const ticket = this.#archiveLoads.ask();
    try {
      const result = await loadArchive(
        this.projectId,
        browserFetch,
        this.archiveLoaded ? this.#archiveValidators : undefined,
      );
      // Another project shown by now, or a newer answer already in: this one changes nothing
      if (!ticket.current(key)) return;
      if (!result.unchanged) {
        this.#archiveValidators = result.validators;
        this.archive = result.tasks;
      }
      this.archiveLoaded = true;
    } finally {
      ticket.done();
    }
  }

  async load() {
    // The per-project views older atms kept in the browser's storage: given up, on trial (ATM-894)
    if (!this.#savedViewsForgotten) {
      this.#savedViewsForgotten = true;
      forgetSavedViews();
    }
    try {
      await this.fetchAndApply();
      this.loadError = null;
    } catch (e) {
      this.loadError = (e as Error).message;
    }
  }

  /** Re-fetch the project list and the project's files. Failures keep the current data (logged only). */
  async reload() {
    this.reloading = true;
    try {
      await this.fetchAndApply();
      this.loadError = null;
    } catch (e) {
      console.error('Reload failed:', e);
    }
    setTimeout(() => (this.reloading = false), RELOAD_SPIN_MS);
  }

  /** The timer's reload: never piled on a load still out (ATM-675), so slow answers don't pile up; but not lost either
   * (ATM-781): the tick is kept, and done once the loads are over, unless a load started after it brought the page up
   * to date. At most one waits, whatever the ticks */
  poll() {
    if (this.#loads.busy) {
      this.#pollMissed = true;
      return;
    }
    void this.reload();
  }
  /** A tick came while a load was out, and no load has started since */
  #pollMissed = false;

  /** Re-fetch the project list and decide the page from the URL; returns the project to load, or null for a page
   * without one (the overview, how to add a project, an unknown project); undefined when a newer load was asked for
   * meanwhile (its answer is the page's). */
  private async refreshProjects(ticket: Ticket): Promise<string | null | undefined> {
    // Another workspace: its own projects, from its own routes; a project of the same ID there is another project
    const workspace = workspaceOf(currentAddress());
    if (workspace !== apiWorkspace()) {
      setApiWorkspace(workspace);
      this.#projectsValidators = undefined;
      this.projects = [];
      this.#local = [];
      this.#remoteShown = '[]';
      this.remote = [];
      this.listedIn = null;
      this.projectSources = [];
      this.projectId = null;
    }
    this.workspace = workspace;
    const result = await loadProjects(browserFetch, this.#projectsValidators);
    if (!ticket.current()) return undefined;
    if (!result.unchanged) {
      this.#projectsValidators = result.validators;
      this.#local = result.projects;
      this.remote = result.remote;
      this.listedIn = workspace;
      if (inApp) keepProjects(workspace, result.listed, result.remoteListed, result.validators);
    }
    // In the app, its remote projects too, read through their machines (ATM-1039); the browser's server reaches none
    const remote = inApp && this.remote.length ? await this.listRemote(this.remote) : [];
    if (!ticket.current()) return undefined;
    if (!remote.length) setRemoteHomes([]);
    const shown = JSON.stringify(remote);
    if (!result.unchanged || shown !== this.#remoteShown) {
      this.#remoteShown = shown;
      this.projects = [...this.#local, ...remote];
    }
    return this.showRoute();
  }

  /** The remote projects shown, as text: the list is replaced only when they change */
  #remoteShown = '[]';

  /** The workspace's own projects, as its list gives them, before its remote ones */
  #local: ProjectEntry[] = [];
  /** Each machine's workspace's last answer (its tag and projects), by source key: what its projects show while the
   * machine can't be read (§5.2: kept in memory only) */
  #remoteListed: Record<string, { tag: string | null; projects: unknown }> = {};

  /** The workspace's remote projects as page projects, each machine's workspace read once (its last answer while it
   * can't be read, or doesn't answer within REMOTE_LIST_MS); the transport told where each is */
  private async listRemote(remote: readonly RemoteProject[]): Promise<RemoteEntry[]> {
    const read = await Promise.all(
      remoteSources(remote).map(async (source) => {
        const key = sourceKey(source);
        const known = this.#remoteListed[key];
        const answer = await Promise.race([
          listRemoteProjects(source.machine, source.workspace, known?.tag ?? undefined),
          new Promise<RemoteListing>((resolve) =>
            setTimeout(() => resolve({ ok: false, message: 'no answer' }), REMOTE_LIST_MS),
          ),
        ]);
        if (answer.ok && !answer.unchanged) this.#remoteListed[key] = { tag: answer.tag, projects: answer.projects };
        return remoteEntries(source, this.#remoteListed[key]?.projects ?? null);
      }),
    );
    const entries = read.flat();
    setRemoteHomes(entries.map((e) => [e.id, e.home] as const));
    return entries;
  }

  /** The page decided from the projects the page knows, before the fresh list (ATM-776, ATM-777): those listed already
   * (a switch to another project's tab, a reload), else at the app's first load those kept at its last start, its tag
   * asked with the fresh list so an unchanged one costs atm nothing. The project to load at once, before the fresh
   * list; null for a page without one; undefined when the page knows no projects of this workspace yet */
  private showKnownProjects(): string | null | undefined {
    const workspace = workspaceOf(currentAddress());
    if (workspace !== apiWorkspace()) {
      // Another workspace (a switch), in the app: its list as last kept, at once, rather than none until atm answers
      // (an empty page, or the last workspace's page under the new address)
      const kept = inApp && this.projectsLoaded ? keptProjects(workspace) : null;
      if (!kept) return undefined;
      setApiWorkspace(workspace);
      this.workspace = workspace;
      this.projects = kept.projects;
      this.#local = kept.projects;
      this.#remoteShown = '[]';
      this.remote = kept.remote;
      this.listedIn = workspace;
      this.projectSources = [];
      this.projectId = null;
      this.#projectsValidators = kept.validators;
      return this.showRoute();
    }
    if (this.projectsLoaded) return this.workspace === workspace ? this.showRoute() : undefined;
    if (!inApp) return undefined;
    const kept = keptProjects(workspace);
    if (!kept) return undefined;
    this.workspace = workspace;
    this.projects = kept.projects;
    this.#local = kept.projects;
    this.remote = kept.remote;
    this.listedIn = workspace;
    this.#projectsValidators = kept.validators;
    return this.showRoute();
  }

  /** The page the address names, with the projects listed now: the project to load, or null for a page without one */
  private showRoute(): string | null {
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
    // The project page wasn't shown, so nothing followed the tab in the link that opened it; without one, the tab shown
    // if this project's view shows it too
    this.tab = tabOf(currentAddress(), this.tab);
    return this.route.id;
  }

  /** The key a project is kept under: its workspace's and its own */
  #keptKey(id: string): string {
    return `${this.workspace}/${id}`;
  }

  /** Show project `id` at once from what was kept of it, with its saved view, the page's view and task from the
   * address (T-525); the load that follows brings what changed. Whether it was kept. */
  private showKept(id: string): boolean {
    const kept = this.#kept.get(this.#keptKey(id));
    if (!kept) return false;
    this.#validators = kept.validators;
    this.#worktreesValidators = kept.worktreesValidators;
    this.#worktrees = kept.worktrees;
    this.apply(kept.loaded, kept.claims);
    this.restoreView();
    this.tab = tabOf(currentAddress(), this.tab);
    this.loaded = true;
    const task = taskOf(currentAddress());
    if (task) this.openAddressed(task);
    return true;
  }

  /** The kept projects' own names (their tasks.json's), by key: the app's tabs name a project as its page does */
  keptNames = $state.raw<Record<string, string>>({});

  /** Project `id`'s name: its own, once loaded (its page's title), else as the workspace lists it; none when unknown */
  nameOf(id: string): string | undefined {
    return this.keptNames[this.#keptKey(id)] ?? this.projects.find((p) => p.id === id)?.name;
  }

  /** Project `id`'s own name as its page shows it: a remote one's with its machine's (`ATM @ build-box`, ATM-1039) */
  #named(id: string | null, name: string): string {
    const home = id ? remoteHome(id) : undefined;
    return home ? onMachine(name, home.machineName) : name;
  }

  /** Keep project `id` as loaded now, the latest of the few kept */
  #keep(id: string) {
    if (!this.#loaded) return;
    const key = this.#keptKey(id);
    const name = this.#named(id, this.#loaded.projectName);
    if (this.keptNames[key] !== name) this.keptNames = { ...this.keptNames, [key]: name };
    this.#kept.delete(key);
    this.#kept.set(key, {
      loaded: this.#loaded,
      validators: this.#validators,
      claims: this.claims,
      worktrees: this.#worktrees,
      worktreesValidators: this.#worktreesValidators,
    });
    if (this.#kept.size > KEPT_PROJECTS) this.#kept.delete(this.#kept.keys().next().value!);
  }

  /** Forget the shown project's data and view state, so the next load brings in `id`'s files and saved view. */
  private switchProject(id: string) {
    this.projectId = id;
    this.loaded = false;
    this.loadError = null;
    this.#validators = undefined;
    this.#archiveValidators = undefined;
    this.#archiveWanted = false;
    this.archive = [];
    this.archiveLoaded = false;
    this.includeArchived = false;
    this.tasks = [];
    // Replaced whole, never mutated (like on a load)
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    this.taskMap = new Map();
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    this.claims = new Map();
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    this.branches = new Map();
    this.#mainTasks = [];
    this.#worktrees = [];
    this.#worktreesValidators = undefined;
    this.meta = undefined;
    this.#loaded = undefined;
    this.vocab = DEFAULT_VOCABULARY;
    this.sprints = NO_SPRINTS;
    this.releases = [];
    this.stats = null;
    this.projectName = DEFAULT_PROJECT_NAME;
    this.detailOpen = false;
    this.detailId = null;
    this.viewKey = null;
    this.#sprintParam = 'pending';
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
    // Another project's filters and sprints are not this one's (ATM-894): it opens on the tab's own, or the defaults
    return withoutFilterParams(withProject(currentAddress(), id, this.overviewTab));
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
        this.#kept.has(this.#keptKey(route.id))
      ) {
        this.route = route;
        this.switchProject(route.id);
        this.showKept(route.id);
      }
      void this.reload();
      return;
    }
    if (route.page !== 'project' || !this.loaded) return;
    this.tab = tabOf(address, null);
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

  /** Whether the server now holds a newer dashboard than this page (the plugin was updated): offer a reload, unless
   * the user dismissed this build already (in this tab, another, or before a reload). A failed check changes nothing. */
  private async checkServerBuild() {
    const server = await serverBuild();
    if (server === null) return;
    this.#serverBuild = server.build;
    this.newVersion = server.version;
    const dismissed = getPref('dismissedBuild', '') || this.#dismissedBuild;
    this.newVersionReady = newBuildReady(dashboardBuild(), server.build, dismissed);
  }

  /** In the atm app (T-483): look for a newer version of the app, at most every UPDATE_CHECK_MS (now, `force`d by
   * the menu's Check for Updates, T-512). One put off ("Not now") isn't offered again on its own, a newer one is; asked
   * for, it is (ATM-908). Asked for, the check always answers: the update, or `updateAnswer` (up to date, a build
   * that doesn't update itself, or why it failed). A failed check on its own keeps what it offered, and says nothing */
  async checkAppUpdate(now = Date.now(), force = false) {
    if (!this.live || (!force && now - this.#updateCheckedAt < UPDATE_CHECK_MS)) return;
    this.#updateCheckedAt = now;
    const found = await checkAppUpdate();
    if (found.status === 'available') {
      const dismissed = force ? '' : getPref('dismissedAppUpdate', '');
      this.appUpdate = found.update.version !== dismissed ? found.update : null;
      if (this.appUpdate) this.updateAnswer = null;
      return;
    }
    if (found.status !== 'unknown') this.appUpdate = null;
    if (force) this.updateAnswer = found;
  }

  /** The answer to Check for Updates closed */
  dismissUpdateAnswer() {
    this.updateAnswer = null;
  }

  /** Install the offered update, on the user's click, showing how it goes: the app restarts into it, or the bar says
   * why it couldn't */
  async installAppUpdate() {
    if (!this.appUpdate || this.installingUpdate) return;
    this.updateStep = 'downloading';
    this.updateDownload = null;
    this.updateError = null;
    const result = await installAppUpdate((p) => {
      if (p.step === 'downloading') this.updateDownload = { downloaded: p.downloaded, total: p.total };
      else this.updateStep = 'installing';
    });
    if ('error' in result) {
      this.updateStep = null;
      this.updateError = result.error;
    } else if (!result.installed) {
      this.updateStep = null;
      this.appUpdate = null; // nothing was left to install
    } else await this.restartApp();
  }

  /** Restart into the installed update (after the install, or Restart Now): the app quits and starts again; a page
   * still here after RESTART_WAIT_MS offers Restart Now */
  async restartApp(wait = RESTART_WAIT_MS) {
    this.updateStep = 'restarting';
    await restartApp();
    setTimeout(() => {
      if (this.updateStep === 'restarting') this.updateStep = 'installed';
    }, wait);
  }

  /** "Not now" on the app's update: not offered again until a newer version */
  dismissAppUpdate() {
    if (this.appUpdate) setPref('dismissedAppUpdate', this.appUpdate.version);
    this.appUpdate = null;
    this.updateError = null;
  }

  /** "Not now": the bar stays away for this build, also after a reload; only another build brings it back */
  dismissNewVersion() {
    if (this.#serverBuild) {
      this.#dismissedBuild = this.#serverBuild;
      setPref('dismissedBuild', this.#serverBuild);
    }
    this.newVersionReady = false;
  }

  /** The workspaces read again, after the Workspaces screen changed them (ATM-844) */
  reloadWorkspaces(): Promise<void> {
    return this.refreshWorkspaces();
  }

  /** The workspaces; on the first load, `/` (no workspace, no page named) opens the last opened one (ADR-003 §5) */
  private async refreshWorkspaces() {
    const { workspaces, recent } = await loadWorkspaces();
    this.workspaces = workspaces;
    if (this.projectsLoaded) return;
    const params = addressParams(currentAddress());
    const landing = !params.has('workspace') && !params.has('project') && !params.has('overview');
    if (landing && recent !== DEFAULT_WORKSPACE) navigate(withWorkspace(currentAddress(), recent), { replace: true });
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

  private async fetchAndApply() {
    const ticket = this.#loads.ask();
    // A tick missed before this load started: this load asks for everything it would have
    this.#pollMissed = false;
    try {
      await this.fetchAndApplyFor(ticket);
    } finally {
      ticket.done();
      // The loads over, and a tick missed meanwhile: done now, once (ATM-781)
      if (this.#pollMissed && !this.#loads.busy) {
        this.#pollMissed = false;
        void this.reload();
      }
    }
  }

  /** One load of the page, its answers applied only while it is the latest (ATM-675) */
  private async fetchAndApplyFor(ticket: Ticket) {
    // The first load waits, as `/` may go to another workspace; a poll doesn't
    if (this.projectsLoaded) void this.refreshWorkspaces();
    else await this.refreshWorkspaces();
    if (!ticket.current()) return;
    // From the projects the page knows (listed already, or kept at the app's last start: ATM-776, ATM-777), the page at
    // once, and its project's data first, shown as soon as it is in; the fresh list after it, not before (waiting on it
    // first, a switch to another project's tab showed the last project's board; asked together, they slowed each other
    // down). A list out of date (a project gone) only means it wasn't shown early: the path below loads it, and says why
    // it can't
    const early = this.showKnownProjects();
    const shownEarly = early ? await this.loadProjectData(early, ticket).catch(() => false) : false;
    if (shownEarly) this.showProjectData();
    if (!ticket.current()) return;
    const project = await this.refreshProjects(ticket);
    // A newer load was asked for meanwhile: its answers are the page's
    if (project === undefined) return;
    void this.checkServerBuild(); // the server answered: ask which dashboard it holds now
    void this.checkAppUpdate(); // in the app: on start, then now and then
    if (project === null) {
      if (this.route.page === 'overview') await this.refreshProjectSources();
      // A task open on the Omniboard (T-411): its project's data kept current under the board
      if (this.peeking && this.projectId && (await this.loadProjectData(this.projectId, ticket))) this.showPeeked();
      if (ticket.current()) this.loadedAt = Date.now();
      return;
    }
    // The kept list's project, when the fresh list names the same page: shown already
    if (shownEarly && project === early) return;
    // Another project by now, or a newer load: that load shows it
    if (!(await this.loadProjectData(project, ticket))) return;
    this.showProjectData();
  }

  /** The project's data is in: its page shown, with its saved view the first time */
  private showProjectData() {
    const first = !this.loaded;
    if (first) this.restoreView();
    if (this.#pendingNeedsYou) {
      // Opened from an overview card's "needs you": only what waits for a review or a decision
      this.#pendingNeedsYou = false;
      const status = this.vocab.statuses.filter((s) => s.kind === 'review' || s.kind === 'blocked').map((s) => s.id);
      const none = Object.fromEntries(FILTER_GROUPS.map((g) => [g, []])) as unknown as Record<FilterGroup, string[]>;
      this.filters = filtersFrom({ ...none, status });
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
    if (projectId !== this.projectId) this.switchProject(projectId);
    this.peeking = true;
    this.#peekTask = taskId;
    const ticket = this.#loads.ask();
    try {
      // Not applied: another card was opened meanwhile, another page, or a newer load came (which shows the task)
      if (await this.loadProjectData(projectId, ticket)) this.showPeeked();
    } finally {
      ticket.done();
    }
  }

  /** The details of the task opened on the Omniboard, once its project's data is in */
  private showPeeked() {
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

  /** The project's tasks, claims and worktrees, applied to the state (the project's page, or a task opened on the
   * Omniboard); whether they were: not when another project (or the same ID in another workspace) is shown by the
   * time they come, or a newer load was asked for (ATM-675) */
  private async loadProjectData(project: string, ticket: Ticket): Promise<boolean> {
    const key = this.#keptKey(project);
    const loads = Promise.all([
      // The validators are this project's (switchProject forgets another's), from its page or the Omniboard
      loadTasks(project, browserFetch, this.#validators),
      loadClaims(project),
      // Worktrees are extra: a failure leaves the board on the main worktree's tasks (logged only)
      loadWorktrees(project, browserFetch, this.#worktreesValidators).catch((e): WorktreesResult => {
        console.error('Loading the worktrees failed:', e);
        return { unchanged: true };
      }),
      this.#archiveWanted
        ? this.refreshArchive().catch((e) => console.error('Reloading the archive failed:', e))
        : undefined,
    ]);
    // The whole project's figures (ATM-722), on every load: they run to now. Asked for with the rest, but the tasks
    // never wait for them (the figures take atm longer to work out): they come in when they come, if the page still
    // shows the project. A failure leaves the last ones
    void loadStats(project).then(
      (stats) => {
        if (ticket.current(key)) this.stats = stats;
      },
      (e) => console.error('Loading the stats failed:', e),
    );
    const [result, claims, trees] = await loads;
    // Another project shown meanwhile (a quick switch of tab), or a newer load: this answer is not the page's, the
    // worktrees neither
    if (!ticket.current(key)) return false;
    if (!trees.unchanged) {
      this.#worktreesValidators = trees.validators;
      this.#worktrees = trees.worktrees;
    }
    if (result.unchanged) {
      // tasks.json is as it was: keep the tasks (no re-parse, no re-render); claims and the clock still move
      this.claims = claims;
      if (!trees.unchanged) this.mergeWorktrees();
      this.loadedAt = Date.now();
    } else {
      this.#validators = result.validators;
      this.apply(result.loaded, claims);
    }
    this.#keep(project);
    return true;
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

  /** The machines left out of the views across projects changed from `before` (ATM-1041): one connected again has
   * its workspace's projects read again (their summaries are its list's) and their tasks asked for, on the overview,
   * as a load while it was out left them out. Never piled on a load still out: done once it is over, as a poll is */
  async machinesChanged(before: readonly AbsentMachine[]) {
    if (this.route.page !== 'overview' || !returnedMachines(before, this.absent).length) return;
    if (this.#loads.busy) this.#pollMissed = true;
    else await this.reload();
  }

  /** Every listed project's tasks and claims, for the overview's views across projects; a failure keeps what was
   * there. A machine that isn't connected isn't asked: its projects are left out of those views (ATM-1041) */
  private async refreshProjectSources() {
    const key = this.workspace;
    const ticket = this.#sourcesLoads.ask();
    try {
      const sources = await loadProjectSources(this.present, this.projectSources);
      // Another workspace by now, or a newer answer already in (ATM-675)
      if (!ticket.current(key)) return;
      this.projectSources = sources;
      this.projectSourcesLoaded = true;
    } finally {
      ticket.done();
    }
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

  toggleFilter(group: FilterGroup, value: string) {
    // A Sprint pick replaces "the active sprint" kept while none is active: it isn't shown, so it isn't kept either
    const filters = group === 'sprint' ? { ...this.filters, sprint: this.sprintSelection } : this.filters;
    this.filters = toggleFilter(filters, group, value);
  }

  /** No filters and no search */
  clearFilters() {
    this.filters = emptyFilters();
    this.query = '';
  }

  /** The scope bar's choice: exactly these sprints (ACTIVE, a sprint's ID, BACKLOG), or none for all tasks */
  setSprintScope(values: string[]) {
    // A fresh set replaces the old one (filters is $state.raw): nothing mutates it
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    this.filters = { ...this.filters, sprint: new Set(values) };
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

  /** The other filters and the search cleared, the sprints kept (the scope bar's "filtered ✕") */
  clearNarrowing() {
    this.filters = { ...emptyFilters(), sprint: this.filters.sprint };
    this.query = '';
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
  }

  /** The current view, as saved per project. */
  currentView(): SavedView {
    return {
      filters: Object.fromEntries(FILTER_GROUPS.map((g) => [g, [...this.filters[g]]])) as SavedView['filters'],
      version: defaultView().version,
      query: this.query,
      tab: this.tab,
      kanban: {
        groupBySprint: this.kanbanGroupBySprint,
        showSkipped: this.kanbanShowSkipped,
        showAllDone: this.kanbanShowAllDone,
      },
      listSort: this.listSort,
      listGroupBy: this.listGroupBy,
      listShowClosed: this.listShowClosed,
      progressSprint: this.progressSprint,
      filterClosedSprints: this.filterClosedSprints,
      progressRange: this.progressRange,
      graphFiltered: this.graphFiltered,
      graphDimDone: this.graphDimDone,
      graphAutoFit: this.graphAutoFit,
      graphFitTarget: this.graphFitTarget,
      graph: this.graphView,
      agents: this.agentsWindow,
      agentsLive: this.agentsLive,
      activity: this.activityRange,
    };
  }

  saveView() {
    const view = this.currentView(); // read first, so an $effect calling this tracks every field
    if (this.viewKey) writeView(this.viewKey, view);
  }

  /** This tab's view of the project shown (ATM-894): its filters, search, sorts and each page's settings, kept for the
   * window's session; the defaults when it has none. The page is the address's: one without a tab is the project's
   * Overview (ATM-751), not the one seen last. Then the filters and search the address names win (a link, Back) */
  private restoreView() {
    // The server's project id is meta.id (or stands in for it)
    this.viewKey = projectKey(this.projectId ? { id: this.projectId } : this.meta, currentTab());
    this.applyView(sanitizeView(readView(this.viewKey), this.tasks, this.vocab, this.sprints), false);
    this.followFilterParams(currentAddress());
    this.#sprintParam = 'restored';
  }

  /** Another tab of the project shown (ATM-894): its own view, kept apart from this one's */
  private followTab() {
    const key = projectKey(this.projectId ? { id: this.projectId } : this.meta, currentTab());
    if (!this.viewKey || key === this.viewKey) return;
    this.viewKey = key;
    this.applyView(sanitizeView(readView(key), this.tasks, this.vocab, this.sprints), false);
  }

  /** The filters and search `address` names, when it names them (a link, Back, a tab's own address): the state's.
   * Each group keeps the values the Filters offer (filters.ts filterOptions: a status no task has yet is one, a type no
   * task has any more isn't); unknown sprints are dropped (filter-params.ts). A project without sprints keeps its
   * Sprint filter, which the address never names */
  private followFilterParams(address: string) {
    const linked = filterParamsOf(address, this.sprints);
    if (!linked) return;
    const offered = filterOptions(this.tasks, this.vocab, this.sprints, this.components);
    const filters = Object.fromEntries(
      FILTER_GROUPS.map((g) => {
        if (g === 'sprint') return [g, this.sprints.sprints.length ? linked.filters.sprint : this.filters.sprint];
        const values = offered[g].map((o) => o.value);
        // A fresh set, never changed
        // eslint-disable-next-line svelte/prefer-svelte-reactivity
        return [g, new Set([...linked.filters[g]].filter((v) => values.includes(v)))];
      }),
    ) as unknown as Filters;
    if (sameFilters({ filters, query: linked.query }, { filters: this.filters, query: this.query })) return;
    this.filters = filters;
    this.query = linked.query;
  }

  /**
   * The filters and the search into the address (ATM-894; the Sprint filter first, T-323), so a tab's are its own, a
   * link shares them and Back returns to the previous ones; App runs it on every change. A filter change is a step, the
   * search's (a step a key would be too many) changes the entry; the first write after a view is restored too.
   */
  syncFilterParams() {
    const current = { filters: this.filters, query: this.query };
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

  private applyView(view: SavedView, includeTab: boolean) {
    this.filters = filtersFrom(view.filters);
    this.query = view.query;
    this.kanbanGroupBySprint = view.kanban.groupBySprint;
    this.kanbanShowSkipped = view.kanban.showSkipped;
    this.kanbanShowAllDone = view.kanban.showAllDone;
    this.listSort = view.listSort;
    this.listGroupBy = view.listGroupBy;
    this.listShowClosed = view.listShowClosed;
    this.progressSprint = view.progressSprint;
    this.filterClosedSprints = view.filterClosedSprints;
    this.progressRange = view.progressRange;
    this.graphFiltered = view.graphFiltered;
    this.graphDimDone = view.graphDimDone;
    this.graphAutoFit = view.graphAutoFit;
    this.graphFitTarget = view.graphFitTarget;
    this.graphView = view.graph;
    this.agentsWindow = view.agents;
    this.agentsLive = view.agentsLive;
    this.activityRange = view.activity;
    if (includeTab && view.tab !== this.tab) {
      navigate(withView(currentAddress(), view.tab), { replace: true });
      this.tab = view.tab;
    }
  }

  private apply(loaded: LoadedTasks, claims: ClaimMap) {
    this.tasksBytes = loaded.bytes;
    this.fileProblems = loaded.problems ?? [];
    this.archiveHint = loaded.archiveHint ?? null;
    this.meta = loaded.meta;
    this.#loaded = loaded;
    this.vocab = loaded.vocab ?? DEFAULT_VOCABULARY;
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

  /** Show each task from the worktree where it got furthest (lib/worktrees.ts) */
  private mergeWorktrees() {
    const merged = mergeWorktrees(this.#mainTasks, this.#worktrees);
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
onWriteLost(() => void dashboard.reload());
