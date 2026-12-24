import { browserFetch, inApp } from './api/http';
import { listRemoteProjects, setRemoteHomes, type RemoteListing } from './api/remote';
import { apiWorkspace, DEFAULT_WORKSPACE, setApiWorkspace } from './api/workspace';
import { addressParams, withWorkspace, workspaceOf } from './address';
import { loadClaims } from './claims';
import { keepProjects, keptProjects } from './kept-projects';
import { latest, type Ticket } from './latest';
import {
  loadArchive,
  loadProjects,
  loadTasks,
  loadWorkspaces,
  type ProjectEntry,
  type RemoteProject,
  type Validators,
} from './load';
import { currentAddress, navigate } from './navigation';
import { loadProjectSources } from './overview-data';
import {
  remoteEntries,
  remoteSources,
  returnedMachines,
  sourceKey,
  type AbsentMachine,
  type RemoteEntry,
} from './remote-projects';
import type { DashboardState } from './state.svelte';
import { loadStats } from './stats';
import { loadSync } from './sync-line';
import { loadTally } from './tally';
import { forgetSavedViews } from './view-store';
import { loadWorktrees, type WorktreesResult } from './worktrees';

const RELOAD_SPIN_MS = 400;
/** How long the list waits for a machine's projects (ATM-1039): one slower, or away, shows its last answer */
const REMOTE_LIST_MS = 3000;

/** A project's validators, kept with it (T-525) so the load after going back to it asks only what changed */
export type ProjectValidators = { validators: Validators | undefined; worktreesValidators: Validators | undefined };

/** What the page asks the server, and when (ATM-1143, out of the dashboard's state): the workspaces, the project list,
 * the project's files, the archive and the overview's sources, each asked with what was last answered (its ETag) and
 * applied only while it is the latest answer for what is shown (ATM-675); the dashboard's state shows each answer. */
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

  // The last answers' ETag / Last-Modified: a poll asks whether they changed, and skips the work when they haven't
  #tasks: Validators | undefined;
  #projects: Validators | undefined;
  #archive: Validators | undefined;
  #worktrees: Validators | undefined;
  #archiveWanted = false;
  /** The old per-project views are removed on the first load (ATM-894) */
  #savedViewsForgotten = false;
  /** What is shown, by workspace, project and collection: a load's answer applies only while it is (ATM-675) */
  #shownKey = () =>
    this.#page.projectId === null ? '' : this.#page.keptKey(this.#page.projectId, this.#page.collection);
  /** The page's loads (a load, a task opened on the Omniboard), the archive's and the overview's: only the latest
   * one's answer is applied, and only while what it was for is shown (ATM-675, audit D1) */
  #loads = latest(this.#shownKey);
  #archiveLoads = latest(this.#shownKey);
  #sourcesLoads = latest(() => this.#page.workspace);
  /** A tick came while a load was out, and no load has started since */
  #pollMissed = false;
  /** The workspace's own projects, as its list gives them, before its remote ones */
  #local: ProjectEntry[] = [];
  /** The remote projects shown, as text: the list is replaced only when they change */
  #remoteShown = '[]';
  /** Each machine's workspace's last answer (its tag and projects), by source key: what its projects show while the
   * machine can't be read (§5.2: kept in memory only) */
  #remoteListed: Record<string, { tag: string | null; projects: unknown }> = {};

  async load() {
    // The per-project views older atms kept in the browser's storage: given up, on trial (ATM-894)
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

  /**
   * A view needs history (D-5.2): load the archive now, and keep it current with the polls from then on. Failures
   * are logged only; the views then show tasks.json alone.
   */
  wantArchive() {
    if (this.#archiveWanted) return;
    this.#archiveWanted = true;
    void this.#refreshArchive().catch((e) => console.error('Loading the archive failed:', e));
  }

  /** The workspaces read again, after the Workspaces screen changed them (ATM-844) */
  reloadWorkspaces(): Promise<void> {
    return this.#refreshWorkspaces();
  }

  /** A task of the Omniboard's (T-411): its project's data loaded underneath, its details shown once it is in */
  async peek(projectId: string) {
    const ticket = this.#loads.ask();
    try {
      // Not applied: another card was opened meanwhile, another page, or a newer load came (which shows the task)
      if (await this.#loadProjectData(projectId, ticket)) this.#page.showPeeked();
    } finally {
      ticket.done();
    }
  }

  /** Another project is shown: what was answered for the last one is not its */
  forgetProject() {
    this.loadError = null;
    this.#tasks = undefined;
    this.#archive = undefined;
    this.#worktrees = undefined;
    this.#archiveWanted = false;
  }

  /** A project shown again from what was kept of it (T-525): asked with its validators as they were */
  resumeProject(kept: ProjectValidators) {
    this.#tasks = kept.validators;
    this.#worktrees = kept.worktreesValidators;
  }

  /** The project shown's validators, to keep with it */
  projectValidators(): ProjectValidators {
    return { validators: this.#tasks, worktreesValidators: this.#worktrees };
  }

  async #refreshArchive() {
    const page = this.#page;
    if (!page.projectId) return;
    const key = this.#shownKey();
    const ticket = this.#archiveLoads.ask();
    try {
      const result = await loadArchive(page.projectId, browserFetch, page.archiveLoaded ? this.#archive : undefined);
      // Another project shown by now, or a newer answer already in: this one changes nothing
      if (!ticket.current(key)) return;
      if (!result.unchanged) {
        this.#archive = result.validators;
        page.archive = result.tasks;
      }
      page.archiveLoaded = true;
    } finally {
      ticket.done();
    }
  }

  async #fetchAndApply() {
    const ticket = this.#loads.ask();
    // A tick missed before this load started: this load asks for everything it would have
    this.#pollMissed = false;
    try {
      await this.#fetchAndApplyFor(ticket);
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
  async #fetchAndApplyFor(ticket: Ticket) {
    const page = this.#page;
    // The first load waits, as `/` may go to another workspace; a poll doesn't
    if (page.projectsLoaded) void this.#refreshWorkspaces();
    else await this.#refreshWorkspaces();
    if (!ticket.current()) return;
    // From the projects the page knows (listed already, or kept at the app's last start: ATM-776, ATM-777), the page at
    // once, and its project's data first, shown as soon as it is in; the fresh list after it, not before (waiting on it
    // first, a switch to another project's tab showed the last project's board; asked together, they slowed each other
    // down). A list out of date (a project gone) only means it wasn't shown early: the path below loads it, and says why
    // it can't
    const early = this.#showKnownProjects();
    const shownEarly = early ? await this.#loadProjectData(early, ticket).catch(() => false) : false;
    if (shownEarly) page.showProjectData();
    if (!ticket.current()) return;
    const project = await this.#refreshProjects(ticket);
    // A newer load was asked for meanwhile: its answers are the page's
    if (project === undefined) return;
    void page.updates.checkServerBuild(); // the server answered: ask which dashboard it holds now
    void page.updates.checkAppUpdate(); // in the app: on start, then now and then
    if (project === null) {
      if (page.route.page === 'overview') await this.#refreshProjectSources();
      // A task open on the Omniboard (T-411): its project's data kept current under the board
      if (page.peeking && page.projectId && (await this.#loadProjectData(page.projectId, ticket))) page.showPeeked();
      if (ticket.current()) page.loadedAt = Date.now();
      return;
    }
    // The kept list's project, when the fresh list names the same page: shown already
    if (shownEarly && project === early) return;
    // Another project by now, or a newer load: that load shows it
    if (!(await this.#loadProjectData(project, ticket))) return;
    page.showProjectData();
  }

  /** The workspaces; on the first load, `/` (no workspace, no page named) opens the last opened one (ADR-003 §5) */
  async #refreshWorkspaces() {
    const { workspaces, recent } = await loadWorkspaces();
    this.#page.workspaces = workspaces;
    if (this.#page.projectsLoaded) return;
    const params = addressParams(currentAddress());
    const landing = !params.has('workspace') && !params.has('project') && !params.has('overview');
    if (landing && recent !== DEFAULT_WORKSPACE) navigate(withWorkspace(currentAddress(), recent), { replace: true });
  }

  /** Re-fetch the project list and decide the page from the URL; returns the project to load, or null for a page
   * without one (the overview, how to add a project, an unknown project); undefined when a newer load was asked for
   * meanwhile (its answer is the page's). */
  async #refreshProjects(ticket: Ticket): Promise<string | null | undefined> {
    const page = this.#page;
    // Another workspace: its own projects, from its own routes; a project of the same ID there is another project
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
      page.listedIn = workspace;
      if (inApp) keepProjects(workspace, result.listed, result.remoteListed, result.validators);
    }
    // In the app, its remote projects too, read through their machines (ATM-1039); the browser's server reaches none
    const remote = inApp && page.remote.length ? await this.#listRemote(page.remote) : [];
    if (!ticket.current()) return undefined;
    if (!remote.length) setRemoteHomes([]);
    const shown = JSON.stringify(remote);
    if (!result.unchanged || shown !== this.#remoteShown) {
      this.#remoteShown = shown;
      page.projects = [...this.#local, ...remote];
    }
    return page.showRoute();
  }

  /** The workspace's remote projects as page projects, each machine's workspace read once (its last answer while it
   * can't be read, or doesn't answer within REMOTE_LIST_MS); the transport told where each is */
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

  /** The page decided from the projects the page knows, before the fresh list (ATM-776, ATM-777): those listed already
   * (a switch to another project's tab, a reload), else at the app's first load those kept at its last start, its tag
   * asked with the fresh list so an unchanged one costs atm nothing. The project to load at once, before the fresh
   * list; null for a page without one; undefined when the page knows no projects of this workspace yet */
  #showKnownProjects(): string | null | undefined {
    const page = this.#page;
    const workspace = workspaceOf(currentAddress());
    if (workspace !== apiWorkspace()) {
      // Another workspace (a switch), in the app: its list as last kept, at once, rather than none until atm answers
      // (an empty page, or the last workspace's page under the new address)
      const kept = inApp && page.projectsLoaded ? keptProjects(workspace) : null;
      if (!kept) return undefined;
      setApiWorkspace(workspace);
      page.workspace = workspace;
      page.projects = kept.projects;
      this.#local = kept.projects;
      this.#remoteShown = '[]';
      page.remote = kept.remote;
      page.listedIn = workspace;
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
    page.projects = kept.projects;
    this.#local = kept.projects;
    page.remote = kept.remote;
    page.listedIn = workspace;
    this.#projects = kept.validators;
    return page.showRoute();
  }

  /** The project's tasks, claims and worktrees, shown (the project's page, or a task opened on the Omniboard);
   * whether they were: not when another project (or the same ID in another workspace) is shown by the time they come,
   * or a newer load was asked for (ATM-675) */
  async #loadProjectData(project: string, ticket: Ticket): Promise<boolean> {
    const page = this.#page;
    const collection = page.collection;
    const key = page.keptKey(project, collection);
    const loads = Promise.all([
      // The validators are this project's collection's (forgetProject forgets another's), from its page or the
      // Omniboard
      loadTasks(project, browserFetch, this.#tasks, collection),
      loadClaims(project),
      // Worktrees are extra: a failure leaves the board on the main worktree's tasks (logged only)
      loadWorktrees(project, browserFetch, this.#worktrees).catch((e): WorktreesResult => {
        console.error('Loading the worktrees failed:', e);
        return { unchanged: true };
      }),
      this.#archiveWanted
        ? this.#refreshArchive().catch((e) => console.error('Reloading the archive failed:', e))
        : undefined,
      // The tally (ATM-1221): with the tasks, as their view is checked against it; a failure keeps the last (logged)
      loadTally(project, collection).catch((e): null => {
        console.error('Loading the tally failed:', e);
        return null;
      }),
    ]);
    // The whole project's figures (ATM-722), on every load: they run to now. Asked for with the rest, but the tasks
    // never wait for them (the figures take atm longer to work out): they come in when they come, if the page still
    // shows the project. A failure leaves the last ones
    void loadStats(project).then(
      (stats) => {
        if (ticket.current(key)) page.stats = stats;
      },
      (e) => console.error('Loading the stats failed:', e),
    );
    // How its syncing has gone (ATM-1215), the same way: the tasks never wait for it, and a failure leaves the last
    void loadSync(project).then(
      (sync) => {
        if (ticket.current(key)) page.sync = sync;
      },
      (e) => console.error('Loading the sync status failed:', e),
    );
    const [result, claims, trees, , tally] = await loads;
    // Another project shown meanwhile (a quick switch of tab), or a newer load: this answer is not the page's, the
    // worktrees neither
    if (!ticket.current(key)) return false;
    if (!trees.unchanged) this.#worktrees = trees.validators;
    if (!result.unchanged) this.#tasks = result.validators;
    page.showLoaded(project, {
      loaded: result.unchanged ? null : result.loaded,
      claims,
      worktrees: trees.unchanged ? null : trees.worktrees,
      tally,
    });
    return true;
  }

  /** Every listed project's tasks and claims, for the overview's views across projects; a failure keeps what was
   * there. A machine that isn't connected isn't asked: its projects are left out of those views (ATM-1041) */
  async #refreshProjectSources() {
    const page = this.#page;
    const key = page.workspace;
    const ticket = this.#sourcesLoads.ask();
    try {
      const sources = await loadProjectSources(page.present, page.projectSources);
      // Another workspace by now, or a newer answer already in (ATM-675)
      if (!ticket.current(key)) return;
      page.projectSources = sources;
      page.projectSourcesLoaded = true;
    } finally {
      ticket.done();
    }
  }
}
