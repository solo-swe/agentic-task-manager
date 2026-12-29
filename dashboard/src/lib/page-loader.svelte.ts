import { browserFetch, inApp } from './api/http';
import { listRemoteProjects, setRemoteHomes, type RemoteListing } from './api/remote';
import { apiWorkspace, DEFAULT_WORKSPACE, setApiWorkspace } from './api/workspace';
import { UNSAVED_LIVE, addressParams, reviewOf, withWorkspace, workspaceOf } from './address';
import { loadClaims } from './claims';
import { keepProjects, keptProjects } from './kept-projects';
import { latest, type Ticket } from './latest';
import { filterParamsOf } from './filter-params';
import type { FilterGroup } from './filters';
import { seededColumns } from './kanban';
import { graphSource } from './graph/graph-source.svelte';
import {
  loadGraphPage,
  loadKanban,
  loadProgressPage,
  loadProject,
  loadProjects,
  loadTasks,
  loadWorkspaces,
  type GraphLoad,
  type KanbanLoad,
  type ProgressLoad,
  type ProjectEntry,
  type RemoteProject,
  type Validators,
} from './load';
import { currentAddress, currentTab, navigate } from './navigation';
import { loadProjectSources } from './overview-data';
import {
  remoteEntries,
  remoteSources,
  returnedMachines,
  sourceKey,
  type AbsentMachine,
  type RemoteEntry,
} from './remote-projects';
import { loadPlan } from './plan';
import { projectHistory } from './progress/history-source.svelte';
import { askReviewEarly } from './review-data';
import type { DashboardState } from './state.svelte';
import { loadStats } from './stats';
import { loadSync } from './sync-line';
import { NO_SPRINTS } from './sprints';
import { loadTally } from './tally';
import { kanbanQuery } from './tasks/list-query';
import { listSource } from './tasks/list-source.svelte';
import { shownListQuery } from './tasks/shown-list';
import { forgetSavedViews, projectKey, readView } from './view-store';

const RELOAD_SPIN_MS = 400;
const REMOTE_LIST_MS = 3000;

type PagedTab = 'kanban' | 'graph' | 'progress';

const PAGED_TABS: readonly string[] = ['kanban', 'graph', 'progress'] satisfies PagedTab[];

function isPagedTab(tab: string): tab is PagedTab {
  return PAGED_TABS.includes(tab);
}

type TabLoad =
  | { tab: 'kanban'; answer: KanbanLoad }
  | { tab: 'graph'; answer: GraphLoad }
  | { tab: 'progress'; answer: ProgressLoad };

/** A project's validators, kept with it (T-525) so the load after going back to it asks only what changed */
export type ProjectValidators = { validators: Validators | undefined };

/** What the page asks the server, and when (ATM-1143, out of the dashboard's state): the workspaces, the project list,
 * what comes with the project's tasks (ATM-1218: its views ask for their own pages) and the overview's sources, each
 * asked with what was last answered (its ETag) and applied only while it is the latest answer for what is shown
 * (ATM-675); the dashboard's state shows each answer. */
export class PageLoader {
  readonly #page: DashboardState;

  constructor(page: DashboardState) {
    this.#page = page;
  }

  /** Message from a failed initial load; shown instead of the task grid. */
  loadError = $state<string | null>(null);
  /** Reload's spinner turns */
  reloading = $state(false);
  /** When the last reload started (a change atm told of, the Reload button, the app's window focused; 0: none yet): the
   * document viewer asks for its file again on one started after it last did, never on a navigation's load */
  reloadedAt = $state(0);

  #tasks: Validators | undefined;
  #projects: Validators | undefined;
  #tabText = '';
  #boardSeed: { project: string; answer: KanbanLoad } | null = null;
  #tabEarly: { project: string; tab: PagedTab; query: string; answer: Promise<TabLoad | null> } | null = null;
  #tabLast: { project: string; query: string; load: TabLoad } | null = null;
  #savedViewsForgotten = false;
  #shownKey = () =>
    this.#page.projectId === null ? '' : this.#page.keptKey(this.#page.projectId, this.#page.collection);
  #loads = latest(this.#shownKey);
  #sourcesLoads = latest(() => this.#page.workspace);
  #pollMissed = false;
  #local: ProjectEntry[] = [];
  #remoteShown = '[]';
  #remoteListed: Record<string, { tag: string | null; projects: unknown }> = {};

  async load() {
    if (!this.#savedViewsForgotten) {
      this.#savedViewsForgotten = true;
      forgetSavedViews();
    }
    try {
      await this.#fetchAndApply();
      this.loadError = null;
    } catch (e) {
      this.loadError = (e as Error).message;
    }
  }

  /** Re-fetch the project list and the project's files. Failures keep the current data (logged only). */
  async reload() {
    this.reloading = true;
    this.reloadedAt = Date.now();
    try {
      await this.#fetchAndApply();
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

  /** The machines left out of the views across projects changed from `before` (ATM-1041): one connected again has
   * its workspace's projects read again (their summaries are its list's) and their tasks asked for, on the overview,
   * as a load while it was out left them out. Never piled on a load still out: done once it is over, as a poll is */
  async machinesChanged(before: readonly AbsentMachine[]) {
    if (this.#page.route.page !== 'overview' || !returnedMachines(before, this.#page.absent).length) return;
    if (this.#loads.busy) this.#pollMissed = true;
    else await this.reload();
  }

  /** The workspaces read again, after the Workspaces screen changed them (ATM-844) */
  reloadWorkspaces(): Promise<void> {
    return this.#refreshWorkspaces();
  }

  /** A task of the Omniboard's (T-411): its project's data loaded underneath, its details shown once it is in */
  async peek(projectId: string) {
    const ticket = this.#loads.ask();
    try {
      if (await this.#loadProjectData(projectId, ticket)) this.#page.showPeeked();
    } finally {
      ticket.done();
    }
  }

  /** The releases with their notes, which the Kanban tab's answer leaves out (ATM-1352): for the Progress tab */
  async loadReleaseNotes() {
    const project = this.#page.projectId;
    if (!project) return;
    const { releases } = await loadPlan(project).catch((e: unknown) => {
      console.error('Loading the release notes failed:', e);
      return { releases: null };
    });
    if (releases && this.#page.projectId === project) this.#page.releases = releases;
  }

  /** The stats with their time histogram, which the Kanban tab's answer leaves out (ATM-1352): for the Project tab */
  async loadHistogram() {
    const project = this.#page.projectId;
    if (!project) return;
    const stats = await loadStats(project).catch((e: unknown) => {
      console.error('Loading the time histogram failed:', e);
      return null;
    });
    if (stats && this.#page.projectId === project) this.#page.stats = stats;
  }

  /** Another project is shown: what was answered for the last one is not its */
  forgetProject() {
    this.loadError = null;
    this.#tasks = undefined;
    this.#tabText = '';
    this.#boardSeed = null;
    this.#tabLast = null;
  }

  /** A project shown again from what was kept of it (T-525): asked with its validators as they were */
  resumeProject(kept: ProjectValidators) {
    this.#tasks = kept.validators;
  }

  /** The project shown's validators, to keep with it */
  projectValidators(): ProjectValidators {
    return { validators: this.#tasks };
  }

  async #fetchAndApply() {
    const ticket = this.#loads.ask();
    this.#pollMissed = false;
    try {
      await this.#fetchAndApplyFor(ticket);
    } finally {
      ticket.done();
      if (this.#pollMissed && !this.#loads.busy) {
        this.#pollMissed = false;
        void this.reload();
      }
    }
  }

  async #fetchAndApplyFor(ticket: Ticket) {
    const page = this.#page;
    this.#askTabEarly();
    this.#askReviewEarly();
    if (page.projectsLoaded) void this.#refreshWorkspaces();
    else await this.#refreshWorkspaces();
    if (!ticket.current()) return;
    const early = this.#showKnownProjects();
    const shownEarly =
      early && !this.#reviewingLoaded(early) ? await this.#loadProjectData(early, ticket).catch(() => false) : false;
    if (shownEarly) this.#showProjectData();
    if (!ticket.current()) return;
    const project = await this.#refreshProjects(ticket);
    if (project === undefined) return;
    void page.updates.checkServerBuild();
    void page.updates.checkAppUpdate();
    if (project === null) {
      if (page.route.page === 'overview') await this.#refreshProjectSources();
      if (page.peeking && page.projectId && (await this.#loadProjectData(page.projectId, ticket))) page.showPeeked();
      if (ticket.current()) page.loadedAt = Date.now();
      return;
    }
    if (shownEarly && project === early) return;
    if (this.#reviewingLoaded(project)) return;
    if (!(await this.#loadProjectData(project, ticket))) return;
    this.#showProjectData();
  }

  async #refreshWorkspaces() {
    const { workspaces, recent } = await loadWorkspaces();
    this.#page.workspaces = workspaces;
    if (this.#page.projectsLoaded) return;
    const params = addressParams(currentAddress());
    const landing = !params.has('workspace') && !params.has('project') && !params.has('overview');
    if (landing && recent !== DEFAULT_WORKSPACE) navigate(withWorkspace(currentAddress(), recent), { replace: true });
  }

  async #refreshProjects(ticket: Ticket): Promise<string | null | undefined> {
    const page = this.#page;
    const workspace = workspaceOf(currentAddress());
    if (workspace !== apiWorkspace()) {
      setApiWorkspace(workspace);
      this.#projects = undefined;
      page.projects = [];
      this.#local = [];
      this.#remoteShown = '[]';
      page.remote = [];
      page.listedIn = null;
      page.projectSources = [];
      page.projectId = null;
    }
    page.workspace = workspace;
    const result = await loadProjects(browserFetch, this.#projects);
    if (!ticket.current()) return undefined;
    if (!result.unchanged) {
      this.#projects = result.validators;
      this.#local = result.projects;
      page.remote = result.remote;
      if (inApp) keepProjects(workspace, result.listed, result.remoteListed, result.validators);
    }
    const remote = inApp && page.remote.length ? await this.#listRemote(page.remote) : [];
    if (!ticket.current()) return undefined;
    if (!remote.length) setRemoteHomes([]);
    const shown = JSON.stringify(remote);
    if (!result.unchanged || shown !== this.#remoteShown) {
      this.#remoteShown = shown;
      page.projects = [...this.#local, ...remote];
    }
    if (!result.unchanged) page.listedIn = workspace;
    return page.showRoute();
  }

  async #listRemote(remote: readonly RemoteProject[]): Promise<RemoteEntry[]> {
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

  #showKnownProjects(): string | null | undefined {
    const page = this.#page;
    const workspace = workspaceOf(currentAddress());
    if (workspace !== apiWorkspace()) {
      const kept = inApp && page.projectsLoaded ? keptProjects(workspace) : null;
      if (!kept) return undefined;
      setApiWorkspace(workspace);
      page.workspace = workspace;
      this.#showKept(kept);
      page.projectSources = [];
      page.projectId = null;
      this.#projects = kept.validators;
      return page.showRoute();
    }
    if (page.projectsLoaded) return page.workspace === workspace ? page.showRoute() : undefined;
    if (!inApp) return undefined;
    const kept = keptProjects(workspace);
    if (!kept) return undefined;
    page.workspace = workspace;
    this.#showKept(kept);
    this.#projects = kept.validators;
    return page.showRoute();
  }

  #showKept(kept: { projects: ProjectEntry[]; remote: RemoteProject[] }) {
    const page = this.#page;
    const remote = inApp
      ? remoteSources(kept.remote).flatMap((source) =>
          remoteEntries(source, this.#remoteListed[sourceKey(source)]?.projects ?? null),
        )
      : [];
    setRemoteHomes(remote.map((e) => [e.id, e.home] as const));
    this.#local = kept.projects;
    this.#remoteShown = JSON.stringify(remote);
    page.remote = kept.remote;
    page.projects = [...kept.projects, ...remote];
    page.listedIn = page.workspace;
  }

  #tabAsk(project: string): { filters: Record<FilterGroup, Iterable<string>>; search: string } | null {
    const page = this.#page;
    const fits = isPagedTab(page.tab) && page.collection === 'tasks' && page.viewsFit === 'compatible';
    if (!fits || page.includeArchived) return null;
    if (page.loaded && page.projectId === project) return { filters: page.view.filters, search: page.view.query };
    if (filterParamsOf(currentAddress(), NO_SPRINTS)) return null;
    const saved = readView(projectKey({ id: project }, currentTab()));
    return { filters: saved.filters, search: saved.query };
  }

  #tabQueryFor(project: string): URLSearchParams | null {
    const asked = this.#tabAsk(project);
    return asked && kanbanQuery({ ...asked, meta: this.#page.meta ?? undefined });
  }

  async #askTab(project: string, tab: PagedTab, query: URLSearchParams): Promise<TabLoad | null> {
    const kept = this.#tabLast;
    const last = kept?.project === project && kept.query === query.toString() ? kept.load : null;
    try {
      if (tab === 'graph') {
        const before = last?.tab === 'graph' ? last.answer : undefined;
        return { tab, answer: await loadGraphPage(project, query, browserFetch, before) };
      }
      if (tab === 'progress') {
        const before = last?.tab === 'progress' ? last.answer : undefined;
        return { tab, answer: await loadProgressPage(project, query, browserFetch, before) };
      }
      const before = last?.tab === 'kanban' ? last.answer : undefined;
      return { tab, answer: await loadKanban(project, query, browserFetch, before) };
    } catch (e) {
      console.warn(`The ${tab} tab’s route didn’t answer, its parts are asked apart:`, e);
      return null;
    }
  }

  #askTabEarly() {
    if (this.#page.projectsLoaded) return;
    const address = currentAddress();
    const project = addressParams(address).get('project');
    const tab = this.#page.tab;
    if (!project || workspaceOf(address) !== apiWorkspace() || !isPagedTab(tab)) return;
    const query = this.#tabQueryFor(project);
    if (!query) return;
    this.#tabEarly = { project, tab, query: query.toString(), answer: this.#askTab(project, tab, query) };
  }

  #askReviewEarly() {
    if (this.#page.projectsLoaded) return;
    const address = currentAddress();
    const project = addressParams(address).get('project');
    const at = reviewOf(address);
    if (!project || !at.review || at.review === UNSAVED_LIVE || workspaceOf(address) !== apiWorkspace()) return;
    askReviewEarly(project, at.review, at.round, at.against);
  }

  async #loadTabData(project: string, ticket: Ticket): Promise<boolean | null> {
    const page = this.#page;
    const tab = page.tab;
    const query = this.#tabQueryFor(project);
    const early = this.#tabEarly;
    this.#tabEarly = null;
    if (!query || !isPagedTab(tab)) return null;
    const key = page.keptKey(project, page.collection);
    const asked = early?.project === project && early.tab === tab && early.query === query.toString();
    const load = await (asked ? early.answer : this.#askTab(project, tab, query));
    if (!load) return null;
    if (!ticket.current(key)) return false;
    this.#tabLast = { project, query: query.toString(), load };
    const { answer } = load;
    const own = load.tab === 'kanban' ? load.answer.columns : load.tab === 'graph' ? load.answer.graph : null;
    const text = JSON.stringify([project, load.tab, answer.loaded, answer.tally, answer.facets, own]);
    const changed = text !== this.#tabText;
    this.#tabText = text;
    page.stats = answer.stats;
    page.sync = answer.sync;
    page.showLoaded(project, { loaded: changed ? answer.loaded : null, claims: answer.claims, tally: answer.tally });
    if (load.tab === 'graph') graphSource.seed(project, page.loadedAt, load.answer.graph);
    if (load.tab === 'progress') projectHistory.seed(project, page.dataVersion, load.answer.history);
    this.#boardSeed = changed && load.tab === 'kanban' ? { project, answer: load.answer } : null;
    if (page.loaded) this.#seedBoard();
    return true;
  }

  #seedBoard() {
    const page = this.#page;
    const seed = this.#boardSeed;
    this.#boardSeed = null;
    if (!seed || page.projectId !== seed.project || !page.loaded || page.includeArchived) return;
    const query = shownListQuery(page);
    listSource.seed(
      { project: seed.project, query, withArchive: false },
      page.dataVersion,
      seed.answer.facets,
      seededColumns(seed.answer.columns, page.vocab, query),
    );
  }

  #reviewingLoaded(project: string): boolean {
    const page = this.#page;
    return !inApp && page.loaded && page.projectId === project && !!reviewOf(currentAddress()).review;
  }

  #showProjectData() {
    this.#page.showProjectData();
    this.#seedBoard();
  }

  async #loadProjectData(project: string, ticket: Ticket): Promise<boolean> {
    const paged = await this.#loadTabData(project, ticket);
    if (paged !== null) return paged;
    const page = this.#page;
    const collection = page.collection;
    const key = page.keptKey(project, collection);
    const loads = Promise.all([
      (page.viewsFit === 'compatible' ? loadProject : loadTasks)(project, browserFetch, this.#tasks, collection),
      loadClaims(project),
      loadTally(project, collection).catch((e): null => {
        console.error('Loading the tally failed:', e);
        return null;
      }),
    ]);
    void loadStats(project).then(
      (stats) => {
        if (ticket.current(key)) page.stats = stats;
      },
      (e) => console.error('Loading the stats failed:', e),
    );
    void loadSync(project).then(
      (sync) => {
        if (ticket.current(key)) page.sync = sync;
      },
      (e) => console.error('Loading the sync status failed:', e),
    );
    const [result, claims, tally] = await loads;
    if (!ticket.current(key)) return false;
    const planned = page.viewsFit === 'compatible' && collection === 'tasks' && !result.unchanged;
    const loaded = planned
      ? { ...result.loaded, ...(await loadPlan(project)) }
      : result.unchanged
        ? null
        : result.loaded;
    if (!ticket.current(key)) return false;
    if (!result.unchanged) this.#tasks = result.validators;
    page.showLoaded(project, { loaded, claims, tally });
    return true;
  }

  async #refreshProjectSources() {
    const page = this.#page;
    const key = page.workspace;
    const ticket = this.#sourcesLoads.ask();
    try {
      const sources = await loadProjectSources(page.present, page.projectSources);
      if (!ticket.current(key)) return;
      page.projectSources = sources;
      page.projectSourcesLoaded = true;
    } finally {
      ticket.done();
    }
  }
}
