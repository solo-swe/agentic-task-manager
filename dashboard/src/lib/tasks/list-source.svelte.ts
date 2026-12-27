import type { KindCounts, TaskTallies } from '$generated/api';
import type { ListGroupBy } from '../list-groups';
import { loadListGroups, loadTaskPage, type TaskPageAnswer } from '../load';
import { loadTally } from '../tally';
import type { Task } from '../types';
import { groupQuery, PAGE_SIZE, pageQuery, type ListGroupKey } from './list-query';

const NO_KINDS: KindCounts = { todo: 0, active: 0, review: 0, blocked: 0, done: 0, skipped: 0 };

/** How long a search typed waits for the next key before it is asked (ATM-1359): a word asks once, not per letter */
export const SEARCH_PAUSE_MS = 80;

const withoutSearch = (query: URLSearchParams) =>
  [...query]
    .filter(([name]) => name !== 'search')
    .map(([name, value]) => `${name}=${value}`)
    .join('&');

const onlySearchChanged = (shown: ListShown | null, next: ListShown | null) =>
  !!shown &&
  !!next &&
  shown.project === next.project &&
  shown.withArchive === next.withArchive &&
  shown.query.get('search') !== next.query.get('search') &&
  withoutSearch(shown.query) === withoutSearch(next.query);

interface PagedList {
  archived: boolean;
  total: number | null;
  kinds: KindCounts;
  tasks: Task[];
}

const addKinds = (a: KindCounts, b: KindCounts): KindCounts => ({
  todo: a.todo + b.todo,
  active: a.active + b.active,
  review: a.review + b.review,
  blocked: a.blocked + b.blocked,
  done: a.done + b.done,
  skipped: a.skipped + b.skipped,
});

/** One group's tasks, a page at a time */
export class GroupPages {
  /** The tasks loaded so far, the working ones first */
  tasks = $state.raw<Task[]>([]);
  /** How many tasks the group holds and by kind, once its lists' first pages came; null before */
  total = $state<number | null>(null);
  kinds = $state.raw<KindCounts>(NO_KINDS);
  loading = $state(false);
  /** Why the last page failed, or null */
  failed = $state<string | null>(null);
  #lists: PagedList[];
  readonly #project: string;
  readonly #query: URLSearchParams;
  readonly #load: typeof loadTaskPage;
  #asked = 0;

  constructor(project: string, query: URLSearchParams, withArchive: boolean, load: typeof loadTaskPage = loadTaskPage) {
    this.#project = project;
    this.#query = query;
    this.#load = load;
    this.#lists = [false, ...(withArchive ? [true] : [])].map((archived) => ({
      archived,
      total: null,
      kinds: NO_KINDS,
      tasks: [],
    }));
  }

  /** Whether some of its tasks aren't loaded yet */
  more = $state(true);

  #unfinished(): PagedList | undefined {
    return this.#lists.find((l) => l.total === null || l.tasks.length < l.total);
  }

  /** Its working tasks' first page as atm answered it with another request (the kanban route's column, ATM-1352) */
  fill(answer: TaskPageAnswer) {
    const list = this.#lists[0];
    [list.total, list.kinds, list.tasks] = [answer.total, answer.kinds, answer.tasks];
    this.tasks = this.#lists.flatMap((l) => l.tasks);
    this.total = this.#lists.every((l) => l.total !== null)
      ? this.#lists.reduce((n, l) => n + (l.total ?? 0), 0)
      : null;
    this.kinds = this.#lists.reduce((k, l) => addKinds(k, l.kinds), NO_KINDS);
    this.more = this.#unfinished() !== undefined;
    this.failed = null;
  }

  /** Load its first pages: each list's, so its total and kinds are known at once */
  async start(): Promise<void> {
    await this.#ask(this.#lists.map((list) => ({ list, offset: 0, size: PAGE_SIZE })));
  }

  /** Its working tasks' first page from `first`, another request's answer for several groups (the list route's);
   * asked of its own when that has none for it. An ask since, as a refresh, wins over it */
  async startFrom(first: Promise<TaskPageAnswer | null>): Promise<void> {
    const asked = ++this.#asked;
    this.loading = true;
    const answer = await first;
    if (asked !== this.#asked) return;
    if (!answer) return this.start();
    this.fill(answer);
    this.loading = false;
  }

  /** Load its next page: of the working tasks until they are all here, then of the archive's */
  async next(): Promise<void> {
    const list = this.#unfinished();
    if (this.loading || !list) return;
    await this.#ask([{ list, offset: list.tasks.length, size: PAGE_SIZE }]);
  }

  /** Ask again for as much as is loaded, after a change to the project's data */
  async refresh(): Promise<void> {
    await this.#ask(this.#lists.map((list) => ({ list, offset: 0, size: Math.max(list.tasks.length, PAGE_SIZE) })));
  }

  async #ask(pages: { list: PagedList; offset: number; size: number }[]): Promise<void> {
    const asked = ++this.#asked;
    this.loading = true;
    try {
      const answers: TaskPageAnswer[] = await Promise.all(
        pages.map(({ list, offset, size }) =>
          this.#load(this.#project, pageQuery(this.#query, offset, list.archived, Math.min(size, 1000))),
        ),
      );
      if (asked !== this.#asked) return;
      pages.forEach(({ list, offset }, i) => {
        list.total = answers[i].total;
        list.kinds = answers[i].kinds;
        list.tasks = offset === 0 ? answers[i].tasks : [...list.tasks, ...answers[i].tasks];
      });
      this.tasks = this.#lists.flatMap((l) => l.tasks);
      this.total = this.#lists.every((l) => l.total !== null)
        ? this.#lists.reduce((n, l) => n + (l.total ?? 0), 0)
        : null;
      this.kinds = this.#lists.reduce((k, l) => addKinds(k, l.kinds), NO_KINDS);
      this.more = this.#unfinished() !== undefined;
      this.failed = null;
    } catch (e) {
      if (asked === this.#asked) this.failed = e instanceof Error ? e.message : String(e);
    } finally {
      if (asked === this.#asked) this.loading = false;
    }
  }
}

/** A group's first page answered by another request, with the query its next pages are asked by */
export interface SeededPage {
  query: URLSearchParams;
  answer: TaskPageAnswer;
}

/** The key of a List group's pages in its source */
export const groupPagesKey = (group: ListGroupKey): string => `${group.by}:${group.key}`;

/** What the List shows: its project, its query (lib/tasks/list-query.ts's `listQuery`) and Include archived */
export interface ListShown {
  project: string;
  query: URLSearchParams;
  withArchive: boolean;
}

interface ShownPages {
  facets: TaskTallies | null;
  groups: Map<string, GroupPages>;
  version: DataVersion;
}

/** Which load of the project's data the page has, counted (the dashboard's `dataVersion`): pages asked of an earlier
 * one are asked again */
export type DataVersion = number;

const KEPT_SHOWN = 8;

/** The List's facets and its groups' pages */
export class ListSource {
  /** atm's tally with the facets of the filters on; null before it answers */
  facets = $state.raw<TaskTallies | null>(null);
  /** The query shown (the filters on): what a board column narrows (ATM-1236); null while nothing is shown */
  query = $state.raw<URLSearchParams | null>(null);
  #shown: ListShown | null = null;
  #key = '';
  #version: DataVersion | null = null;
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- a cache: each group's pages hold their own state
  #groups = new Map<string, GroupPages>();
  #asked = 0;
  #waits = 0;
  #made = $state(0);
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- a cache, read only by show()
  #kept = new Map<string, ShownPages>();
  readonly #loadTally: typeof loadTally;
  readonly #loadPage: typeof loadTaskPage;
  readonly #loadGroups: typeof loadListGroups;
  #wanted: { by: ListGroupBy; groups: Map<string, GroupPages> } | null = null;

  constructor(
    load: typeof loadTally = loadTally,
    loadPage: typeof loadTaskPage = loadTaskPage,
    loadGroups: typeof loadListGroups = loadListGroups,
  ) {
    this.#loadTally = load;
    this.#loadPage = loadPage;
    this.#loadGroups = loadGroups;
  }

  #keep(key: string, pages: ShownPages) {
    this.#kept.delete(key);
    this.#kept.set(key, pages);
    if (this.#kept.size > KEPT_SHOWN) this.#kept.delete(this.#kept.keys().next().value!);
  }

  /** Show `shown` of the project's data `version`: a new project, query or Include archived starts over, but one
   * shown lately (the last KEPT_SHOWN) comes back as it was left (a switch of tab back to a project shows it at once,
   * T-525). What is loaded is asked again only when the data moved since it was asked (ATM-1238: a switch of tab in
   * the app ran this again, asking every page it held) */
  async show(shown: ListShown | null, version: DataVersion): Promise<void> {
    const key = shown ? JSON.stringify([shown.project, shown.query.toString(), shown.withArchive]) : '';
    const waiting = ++this.#waits;
    if (key === this.#key && version === this.#version) return;
    if (onlySearchChanged(this.#shown, shown)) {
      await new Promise((resolve) => setTimeout(resolve, SEARCH_PAUSE_MS));
      if (waiting !== this.#waits) return;
    }
    const asked = ++this.#asked;
    if (key !== this.#key) {
      if (this.#key && this.#version !== null)
        this.#keep(this.#key, { facets: this.facets, groups: this.#groups, version: this.#version });
      const kept = this.#kept.get(key);
      this.#kept.delete(key);
      this.#key = key;
      this.#shown = shown;
      this.query = shown?.query ?? null;
      // eslint-disable-next-line svelte/prefer-svelte-reactivity -- a cache: each group's pages hold their own state
      this.#groups = kept?.groups ?? new Map();
      this.#made++;
      this.facets = kept?.facets ?? null;
      this.#version = version;
      if (kept?.facets && kept.version === version) return;
    }
    this.#version = version;
    for (const group of this.#groups.values()) void group.refresh();
    if (!shown) return;
    try {
      const facets = await this.#loadTally(shown.project, 'tasks', undefined, shown.query);
      if (asked === this.#asked) this.facets = facets;
    } catch (e) {
      if (asked === this.#asked) console.error('Loading the list’s counts failed:', e);
    }
  }

  /** What `shown` holds at data `version` as another request answered it (the kanban route, ATM-1352): its facets and
   * these groups' first pages by their keys, so showing it asks atm for none of them */
  seed(shown: ListShown, version: DataVersion, facets: TaskTallies, pages: ReadonlyMap<string, SeededPage>) {
    const key = JSON.stringify([shown.project, shown.query.toString(), shown.withArchive]);
    const groups =
      key === this.#key
        ? this.#groups
        : // eslint-disable-next-line svelte/prefer-svelte-reactivity -- a cache: each group's pages hold their own state
          (this.#kept.get(key)?.groups ?? new Map<string, GroupPages>());
    for (const [pagesKey, { query, answer }] of pages) {
      const known = groups.get(pagesKey);
      const filled = known ?? new GroupPages(shown.project, query, shown.withArchive, this.#loadPage);
      filled.fill(answer);
      if (!known) groups.set(pagesKey, filled);
    }
    if (key === this.#key) {
      ++this.#asked;
      this.#version = version;
      this.facets = facets;
      this.#made++;
    } else this.#keep(key, { facets, groups, version });
  }

  /** The pages of `group`, its first asked for when it is first wanted; none before anything is shown. The groups
   * first wanted together (a render of the List) are asked in one request, the list route's */
  pages(group: ListGroupKey): GroupPages | null {
    const shown = this.#shown;
    if (!shown) return null;
    void this.#made;
    const key = groupPagesKey(group);
    const made = this.#groups.get(key);
    if (made) return made;
    const pages = new GroupPages(shown.project, groupQuery(shown.query, group), shown.withArchive, this.#loadPage);
    this.#groups.set(key, pages);
    if (!this.#wanted) {
      // eslint-disable-next-line svelte/prefer-svelte-reactivity -- a batch asked once, never read by a render
      const wanted = { by: group.by, groups: new Map<string, GroupPages>() };
      this.#wanted = wanted;
      queueMicrotask(() => this.#startWanted(shown, wanted));
    }
    if (this.#wanted.by === group.by) this.#wanted.groups.set(group.key, pages);
    else
      queueMicrotask(() => {
        this.#made++;
        void pages.start();
      });
    return pages;
  }

  #startWanted(shown: ListShown, { by, groups }: { by: ListGroupBy; groups: Map<string, GroupPages> }) {
    this.#wanted = null;
    this.#made++;
    if (groups.size < 2 || shown.withArchive) {
      for (const pages of groups.values()) void pages.start();
      return;
    }
    const answer = this.#loadGroups(shown.project, shown.query, by, [...groups.keys()]).catch((e: unknown): null => {
      console.warn('The list route didn’t answer, the List’s groups are asked apart:', e);
      return null;
    });
    for (const [key, pages] of groups) void pages.startFrom(answer.then((a) => a?.get(key) ?? null));
  }

  /** The pages of `key` made already, asking for none: what a view kept while its tab is hidden shows */
  made(key: string): GroupPages | null {
    void this.#made;
    return this.#shown ? (this.#groups.get(key) ?? null) : null;
  }

  /** The pages of a query of the shown filters' own (a board column's, ATM-1236), by its key; made, and its first page
   * asked after the render, when first wanted; none before anything is shown */
  pagesOf(key: string, query: URLSearchParams): GroupPages | null {
    const shown = this.#shown;
    if (!shown) return null;
    void this.#made;
    let pages = this.#groups.get(key);
    if (!pages) {
      pages = new GroupPages(shown.project, query, shown.withArchive, this.#loadPage);
      this.#groups.set(key, pages);
      const first = pages;
      queueMicrotask(() => {
        this.#made++;
        void first.start();
      });
    }
    return pages;
  }
}

/** The List's source, driven by its grid while it is shown */
export const listSource = new ListSource();
