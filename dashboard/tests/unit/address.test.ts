import { describe, expect, it } from 'vitest';
import {
  ALL_ITEMS,
  addProjectPage,
  addressOf,
  asksToAddProject,
  addressParams,
  boardHiddenOf,
  formatAddress,
  isPagePath,
  itemOf,
  ITEMS,
  legacyParams,
  namesNewTab,
  OVERVIEW_PATHS as ADDRESS_OVERVIEW_PATHS,
  REVIEW_SECTIONS,
  reviewListOf,
  reviewOf,
  reviewProjectsOf,
  sameAddress,
  taskPageAddress,
  taskPageOf,
  UNSAVED_LIVE,
  withBoardHidden,
  withReview,
  withReviewList,
  withReviewProjects,
  withWorkspace,
  namesWorkspaces,
  workspaceOf,
  workspacesOf,
  workspacesPage,
  helpPage,
  helpTopicOf,
  namesHelp,
  namesSettings,
  settingsPage,
  settingsSectionOf,
  SETTINGS_SECTIONS,
  placeOf,
  placeAddress,
  type Place,
} from '../../src/lib/address';

describe('a page’s place among the zoom shell’s levels (ATM-1391)', () => {
  const project = (id: string) => ({ kind: 'project', id }) as const;
  const all = { kind: 'all' } as const;
  it.each([
    ['/workspaces', { level: 'workspaces' }],
    ['/', { level: 'workspace', workspace: 'default' }],
    ['/projects', { level: 'workspace', workspace: 'default' }],
    ['/w/home/projects', { level: 'workspace', workspace: 'home' }],
    ['/projects/atm', { level: 'project', workspace: 'default', scope: project('atm') }],
    ['/all', { level: 'project', workspace: 'default', scope: all }],
    ['/w/home/all', { level: 'project', workspace: 'home', scope: all }],
    ['/projects/atm/list', { level: 'view', workspace: 'default', scope: project('atm'), view: 'list' }],
    ['/w/home/board', { level: 'view', workspace: 'home', scope: all, view: 'board' }],
    ['/all/projects', { level: 'view', workspace: 'default', scope: all, view: 'projects' }],
    ['/w/home/all/projects', { level: 'view', workspace: 'home', scope: all, view: 'projects' }],
    [
      '/projects/atm/tasks/ATM-1',
      { level: 'item', workspace: 'default', project: 'atm', item: { kind: 'task', key: 'ATM-1' } },
    ],
    [
      '/projects/atm/reviews/CR-4',
      { level: 'item', workspace: 'default', project: 'atm', item: { kind: 'review', id: 'CR-4' } },
    ],
    [
      '/projects/atm/documents/docs/x.md',
      { level: 'item', workspace: 'default', project: 'atm', item: { kind: 'document', path: 'docs/x.md' } },
    ],
    ['/settings', { level: 'page', page: 'settings' }],
    ['/help', { level: 'page', page: 'help' }],
    ['/new', { level: 'page', page: 'new' }],
  ] as [string, Place][])('%s, and back', (address, place) => {
    expect(placeOf(address)).toEqual(place);
    expect(placeAddress(place)).toBe(address === '/' ? '/projects' : address);
  });

  it('what is open over a page, a review’s sub-tab or round, and the settings’ section are not its place', () => {
    expect(placeOf('/projects/atm/kanban?task=ATM-1&sprint=a')).toEqual(placeOf('/projects/atm/kanban'));
    expect(placeOf('/projects/atm/reviews/CR-4/diffs?round=2')).toEqual(placeOf('/projects/atm/reviews/CR-4'));
    expect(placeOf('/settings/keys')).toEqual(placeOf('/settings'));
    expect(formatAddress(addressParams('/w/home/all?x=1'))).toBe('/w/home/all?x=1');
  });

  it('a workspace’s page with Add project open (ATM-1411): its own address, and asked only there', () => {
    expect(addProjectPage('default')).toBe('/projects?add');
    expect(addProjectPage('home')).toBe('/w/home/projects?add');
    expect(formatAddress(addressParams('/w/home/projects?add'))).toBe('/w/home/projects?add');
    expect(asksToAddProject('/projects?add')).toBe(true);
    expect(asksToAddProject('/w/home/projects?add')).toBe(true);
    expect(asksToAddProject('/projects')).toBe(false);
    expect(asksToAddProject('/workspaces?w=default&add')).toBe(false);
    expect(asksToAddProject('/projects/atm?add')).toBe(false);
  });

  it('All projects’ Overview under its level (ATM-1409): kept through a query, the Overview’s page, a page path', () => {
    expect(formatAddress(addressParams('/all/projects?sprint=active'))).toBe('/all/projects?sprint=active');
    expect(addressParams('/all/projects').get('view')).toBe('projects');
    expect(addressParams('/all/projects').has('overview')).toBe(true);
    expect(isPagePath('/all/projects')).toBe(true);
    expect(isPagePath('/w/home/all/projects/')).toBe(true);
    expect(isPagePath('/all/board')).toBe(false);
  });
});

describe('two addresses showing the same thing', () => {
  it.each([
    ['the same page', '/projects/a/list', '/projects/a/list'],
    ['the same task over it', '/projects/a/list?task=ATM-1', '/projects/a/list?task=ATM-1'],
    ['the query in another order', '/projects/a/list?task=ATM-1&sprint=S1', '/projects/a/list?sprint=S1&task=ATM-1'],
    ['a filter or the view’s state aside', '/projects/a/list?status=todo', '/projects/a/list?q=x&group=sprint'],
    ['a review’s sub-tab aside', '/projects/a/reviews/CR-7', '/projects/a/reviews/CR-7/diffs'],
    ['the default workspace written or not', '/w/default/projects/a', '/projects/a'],
    ['a hash aside', '/projects/a/documents/docs/x.md#top', '/projects/a/documents/docs/x.md'],
  ])('%s: the same', (_, a, b) => {
    expect(sameAddress(a, b)).toBe(true);
  });

  it.each([
    ['another task over it', '/projects/a/list?task=ATM-1', '/projects/a/list?task=ATM-2'],
    ['a task over one, none over the other', '/projects/a/list?task=ATM-1', '/projects/a/list'],
    ['another document over it', '/projects/a/list?doc=docs/x.md', '/projects/a/list?doc=docs/y.md'],
    ['another sprint', '/projects/a/list?sprint=S1', '/projects/a/list?sprint=S2'],
    ['another view', '/projects/a/list', '/projects/a/kanban'],
    ['another project', '/projects/a/list', '/projects/b/list'],
    ['another workspace', '/w/team/projects/a/list', '/projects/a/list'],
    ['another review', '/projects/a/reviews/CR-7', '/projects/a/reviews/CR-8'],
    ['a task’s page and its project', '/projects/a/tasks/ATM-1', '/projects/a/tasks'],
    ['Settings’ sections', '/settings', '/settings/about'],
  ])('%s: not the same', (_, a, b) => {
    expect(sameAddress(a, b)).toBe(false);
  });
});

describe('the Settings and Help pages’ addresses', () => {
  it('Settings is /settings on Look, its first section, and /settings/<section> on each other', () => {
    expect(SETTINGS_SECTIONS.map((s) => settingsPage(s))).toEqual([
      '/settings',
      '/settings/documents',
      '/settings/tabs',
      '/settings/sidebar',
      '/settings/features',
      '/settings/keys',
      '/settings/general',
      '/settings/about',
    ]);
    expect(settingsPage()).toBe('/settings');
    for (const section of SETTINGS_SECTIONS) expect(settingsSectionOf(settingsPage(section))).toBe(section);
  });

  it.each([
    ['/settings', 'look'],
    ['/settings/look', 'look'],
    ['/settings/about/', 'about'],
    ['/w/work/settings/tabs', 'tabs'],
    ['/settings/view', 'look'],
    ['/settings/cards', 'look'],
    ['/settings/header', 'look'],
    ['/settings/notifications', 'look'],
    ['/settings/colors', 'look'],
    ['/projects/abc', 'look'],
  ])('%s shows %s', (address, section) => {
    expect(settingsSectionOf(address)).toBe(section);
  });

  it('tells Settings and Help apart from every other page, and from each other', () => {
    for (const address of ['/settings', '/settings/features', '/w/work/settings/about'])
      expect([namesSettings(address), namesHelp(address)], address).toEqual([true, false]);
    for (const address of ['/help', '/help?topic=views', '/w/work/help'])
      expect([namesSettings(address), namesHelp(address)], address).toEqual([false, true]);
    for (const address of ['/', '/settings/colors', '/projects/abc?help', '/workspaces', '/projects/settings'])
      expect([namesSettings(address), namesHelp(address)], address).toEqual([false, false]);
  });

  it('Help is /help, on a topic with ?topic=', () => {
    expect(helpPage()).toBe('/help');
    expect(helpPage('the-skills')).toBe('/help?topic=the-skills');
    expect(helpPage('a b')).toBe('/help?topic=a%20b');
    expect(helpTopicOf('/help?topic=views')).toBe('views');
    expect(helpTopicOf('/w/work/help?topic=a%20b')).toBe('a b');
    expect(helpTopicOf('/help')).toBeNull();
    expect(helpTopicOf('/help?topic=')).toBeNull();
  });

  it('written and read back, the same', () => {
    for (const address of [
      '/settings',
      '/settings/tabs',
      '/settings/look',
      '/w/work/settings/about',
      '/help?topic=views',
      '/w/a/help',
    ])
      expect(formatAddress(addressParams(address))).toBe(address);
    expect(settingsPage('look')).toBe('/settings');
  });

  it('a section the Settings page hasn’t is no page, as SvelteKit’s matcher has it', () => {
    expect(namesSettings('/settings/nope')).toBe(false);
  });
});

describe('the Workspaces screen’s address', () => {
  it.each([
    [{}, '/workspaces'],
    [{ selected: 'work' }, '/workspaces?w=work'],
    [{ selected: 'work', adding: true }, '/workspaces?w=work&add'],
    [{ draft: true }, '/workspaces?draft'],
    [{ draft: true, selected: 'work', adding: true }, '/workspaces?draft'],
    [{ selected: 'a b/c' }, '/workspaces?w=a%20b%2Fc'],
    [{ selected: 'work', deleting: true }, '/workspaces?w=work&delete'],
    [{ draft: true, deleting: true }, '/workspaces?draft'],
    [{ selected: 'work', removing: 'atm' }, '/workspaces?w=work&remove=atm'],
    [{ draft: true, removing: 'atm' }, '/workspaces?draft'],
    [{ machine: 'build-box' }, '/workspaces?machine=build-box'],
    [
      { machine: 'build-box', selected: 'work', adding: true, deleting: true, removing: 'atm' },
      '/workspaces?machine=build-box',
    ],
    [{ draft: true, machine: 'build-box' }, '/workspaces?draft'],
  ])('%o is %s', (at, address) => {
    expect(workspacesPage(at)).toBe(address);
  });

  const none = { selected: null, draft: false, adding: false, deleting: false, removing: null, machine: null };
  it.each([
    ['/workspaces', none],
    ['/workspaces?w=work', { ...none, selected: 'work' }],
    ['/workspaces?w=work&add', { ...none, selected: 'work', adding: true }],
    ['/workspaces?w=work&delete', { ...none, selected: 'work', deleting: true }],
    ['/workspaces?w=work&remove=atm', { ...none, selected: 'work', removing: 'atm' }],
    ['/workspaces?draft', { ...none, draft: true }],
    ['/workspaces?draft&w=work&add', { ...none, draft: true }],
    ['/workspaces?w=my.work_2', { ...none, selected: 'my.work_2' }],
    ['/workspaces?machine=build-box', { ...none, machine: 'build-box' }],
    ['/workspaces?machine=build-box&w=work&add&remove=atm', { ...none, machine: 'build-box' }],
    ['/workspaces?draft&machine=build-box', { ...none, draft: true }],
  ])('%s names %o', (address, named) => {
    expect(namesWorkspaces(address)).toBe(true);
    expect(workspacesOf(address)).toEqual(named);
    expect(isPagePath(address.split('?')[0])).toBe(true);
    expect(formatAddress(addressParams(address))).toBe(address);
  });

  it('only /workspaces is the screen', () => {
    for (const other of ['/', '/new', '/projects', '/workspaces/work', '/w/work/projects/a']) {
      expect(namesWorkspaces(other)).toBe(false);
    }
  });
});

describe('the All reviews project filter in the address', () => {
  const known = ['atm', 'compmd', 'blog'];

  it('reads the projects named, in the workspace’s order; unknown and empty ones are left out', () => {
    expect(reviewProjectsOf('/reviews', known)).toEqual([]);
    expect(reviewProjectsOf('/reviews?projects=', known)).toEqual([]);
    expect(reviewProjectsOf('/reviews?projects=atm', known)).toEqual(['atm']);
    expect(reviewProjectsOf('/reviews?projects=blog,atm', known)).toEqual(['atm', 'blog']);
    expect(reviewProjectsOf('/reviews?projects=atm,gone,,%20compmd%20', known)).toEqual(['atm', 'compmd']);
    expect(reviewProjectsOf('/reviews?projects=gone', known)).toEqual([]);
    expect(reviewProjectsOf('/w/work/reviews?projects=compmd&q=x', known)).toEqual(['compmd']);
  });

  it('writes them as one parameter, none for every project, keeping the rest of the address', () => {
    expect(withReviewProjects('/reviews', ['atm', 'compmd'])).toBe('/reviews?projects=atm,compmd');
    expect(withReviewProjects('/reviews?projects=atm&task=T-1', [])).toBe('/reviews?task=T-1');
    expect(withReviewProjects('/w/work/reviews', ['blog'])).toBe('/w/work/reviews?projects=blog');
    const written = withReviewProjects('/reviews', ['compmd', 'blog']);
    expect(reviewProjectsOf(written, known)).toEqual(['compmd', 'blog']);
  });
});

describe('the Omniboard project filter in the address', () => {
  const known = ['atm', 'compmd', 'blog'];

  it('reads the projects left out, in the workspace’s order; unknown and empty ones are dropped', () => {
    expect(boardHiddenOf('/board?hide=compmd', known)).toEqual(['compmd']);
    expect(boardHiddenOf('/list?hide=blog,atm', known)).toEqual(['atm', 'blog']);
    expect(boardHiddenOf('/board?hide=atm,gone,,%20compmd%20', known)).toEqual(['atm', 'compmd']);
    expect(boardHiddenOf('/board?hide=atm,compmd,blog', known)).toEqual(known);
    expect(boardHiddenOf('/w/work/board?hide=blog&q=x', known)).toEqual(['blog']);
  });

  it('says when the address doesn’t say, so the remembered choice applies', () => {
    expect(boardHiddenOf('/board', known)).toBeNull();
    expect(boardHiddenOf('/list?q=x', known)).toBeNull();
    expect(boardHiddenOf('/board?hide=', known)).toEqual([]);
    expect(boardHiddenOf('/board?hide=gone', known)).toEqual([]);
  });

  it('writes them as one parameter, none when every project shows, keeping the rest of the address', () => {
    expect(withBoardHidden('/board', ['atm', 'compmd'])).toBe('/board?hide=atm,compmd');
    expect(withBoardHidden('/board?hide=atm&task=T-1', [])).toBe('/board?task=T-1');
    expect(withBoardHidden('/w/work/list', ['blog'])).toBe('/w/work/list?hide=blog');
    expect(boardHiddenOf(withBoardHidden('/board', ['blog', 'atm']), known)).toEqual(['atm', 'blog']);
  });
});
import { VIEWS } from '../../src/lib/tabs';
import { OVERVIEW_PATHS, PROJECT_TABS, REVIEW_SECTION_PATHS } from '../../src/params';

const params = (address: string) => [...addressParams(address)];
const at = (href: string) => {
  const url = new URL(href, 'http://localhost:7000');
  return { pathname: url.pathname, search: url.search, hash: url.hash };
};

describe('. and .. are no IDs (ATM-676, audit D7)', () => {
  it('a path with a . or .. segment, written or escaped, names no page', () => {
    for (const path of [
      '/projects/../reviews',
      '/projects/%2E%2E',
      '/projects/%2e/list',
      '/projects/p1/reviews/..',
      '/projects/p1/reviews/%2E%2E',
      '/w/../projects/p1',
      '/w/%2E%2E/projects/p1',
    ]) {
      const params = addressParams(path);
      expect(
        ['workspace', 'project', 'review'].map((k) => params.get(k)),
        path,
      ).toEqual([null, null, null]);
    }
    expect(addressParams('/projects/a..b/reviews/CR-1.2').get('review')).toBe('CR-1.2');
  });

  it('an old link naming project . or .. names none', () => {
    expect(legacyParams('#project=..&view=list')?.get('project')).toBeNull();
    expect(legacyParams('#project=.&view=list')?.get('project')).toBeNull();
    expect(legacyParams('#project=p1')?.get('project')).toBe('p1');
  });
});

describe('the address (T-429)', () => {
  it('reads the page from the path and the rest from the query', () => {
    expect(params('/')).toEqual([]);
    expect(params('/projects')).toEqual([
      ['overview', ''],
      ['view', 'projects'],
    ]);
    expect(params('/board')).toEqual([
      ['overview', ''],
      ['view', 'board'],
    ]);
    expect(params('/projects/a%20b')).toEqual([['project', 'a b']]);
    expect(params('/projects/abc/list?sprint=a,b&doc=docs/x.md:L3&about')).toEqual([
      ['project', 'abc'],
      ['view', 'list'],
      ['sprint', 'a,b'],
      ['doc', 'docs/x.md:L3'],
      ['about', ''],
    ]);
    expect(params('/projects/abc?project=def&overview&view=list')).toEqual([['project', 'abc']]);
    expect(params('/?view=list')).toEqual([['view', 'list']]);
    expect(params('/tasks-dashboard.html?about')).toEqual([['about', '']]);
    expect(params('/projects/abc/list/more')).toEqual([]);
    expect(params('/projects/%E0%A4%A')).toEqual([]);
  });

  it('writes the page as a path, the rest as the query; flags without "=", paths and lists readable', () => {
    const write = (entries: [string, string][]) => formatAddress(new URLSearchParams(entries));
    expect(write([])).toBe('/');
    expect(write([['overview', '']])).toBe('/projects');
    expect(
      write([
        ['overview', ''],
        ['view', 'agents'],
      ]),
    ).toBe('/agents');
    expect(
      write([
        ['project', 'a/b c'],
        ['view', 'graph'],
        ['about', ''],
      ]),
    ).toBe('/projects/a%2Fb%20c/graph?about');
    expect(
      write([
        ['view', 'list'],
        ['sprint', 'Ada Lovelace,backlog'],
        ['doc', 'docs/x.md:L3#a&b'],
        ['project', 'p1'],
      ]),
    ).toBe('/projects/p1/list?sprint=Ada%20Lovelace,backlog&doc=docs/x.md:L3%23a%26b');
    expect(write([['view', 'list']])).toBe('/?view=list');
    const address = '/projects/p1/list?sprint=active&task=T-1&doc=docs/a%20b.md#:~:text=x';
    expect(formatAddress(addressParams(formatAddress(addressParams(address))))).toBe(
      formatAddress(addressParams(address)),
    );
  });

  it('an old #… link is read as its parameters, and becomes its new address', () => {
    expect(legacyParams('#project=abc&view=list&about')).not.toBeNull();
    expect(legacyParams('#overview')).not.toBeNull();
    expect(legacyParams('#routes')).toBeNull();
    expect(legacyParams('')).toBeNull();
    expect(addressOf(at('/#project=abc&view=list&doc=docs/x.md:L3&about'))).toBe(
      '/projects/abc/list?doc=docs/x.md:L3&about',
    );
    expect(addressOf(at('/#overview&view=board'))).toBe('/board');
    expect(addressOf(at('/#overview'))).toBe('/projects');
    expect(addressOf(at('/#view=list&sprint=all'))).toBe('/?view=list&sprint=all');
    expect(addressOf(at('/#help'))).toBe('/help');
    expect(addressOf(at('/projects/abc?about#routes'))).toBe('/projects/abc?about');
    expect(addressOf(at('/projects/abc/'))).toBe('/projects/abc');
  });

  it("knows the dashboard's page paths, which src/routes/ has a page for", () => {
    for (const path of [
      '/',
      '/projects',
      '/projects/abc',
      '/projects/abc/list',
      '/board',
      '/progress',
      '/agents',
      '/timeline',
      '/w/work/timeline/',
      '/projects/abc/timeline',
      '/settings',
      '/settings/features',
      '/settings/tabs',
      '/w/work/settings/about/',
      '/help',
      '/w/work/help',
    ])
      expect(isPagePath(path), path).toBe(true);
    for (const path of [
      '/settings/colors',
      '/settings/notifications',
      '/settings/cards',
      '/settings/about/x',
      '/help/views',
      '/api/projects',
      '/p/abc/claims.json',
      '/assets/x.js',
      '/projects/a/b/c',
      '/boards',
      '/timeline/x',
      '/api/timeline',
    ])
      expect(isPagePath(path), path).toBe(false);
    expect(PROJECT_TABS).toEqual([...VIEWS]);
    expect(OVERVIEW_PATHS).toEqual(ADDRESS_OVERVIEW_PATHS.filter((tab) => tab !== 'projects'));
  });
});

describe('the sidebar’s items in the address', () => {
  it.each([
    ['/projects/abc', 'overview'],
    ['/projects/abc/project', 'overview'],
    ['/projects/abc/kanban', 'tasks'],
    ['/projects/abc/list?sprint=a', 'tasks'],
    ['/projects/abc/graph', 'tasks'],
    ['/projects/abc/reviews', 'reviews'],
    ['/projects/abc/reviews/CR-7/diffs?file=a.md', 'reviews'],
    ['/projects/abc/inbox', 'inbox'],
    ['/projects/abc/documents?doc=docs/x.md', 'documents'],
    ['/projects/abc/progress', 'analysis'],
    ['/projects/abc/agents', 'analysis'],
    ['/projects/abc/timeline', 'timeline'],
    ['/timeline', 'timeline'],
    ['/projects', 'overview'],
    ['/board', 'tasks'],
    ['/list', 'tasks'],
    ['/reviews', 'reviews'],
    ['/progress', 'analysis'],
    ['/w/work/agents', 'analysis'],
    ['/w/work/projects/abc/kanban', 'tasks'],
  ])('%s is the %s item’s', (address, item) => {
    expect(itemOf(address)).toBe(item);
  });

  it('the landing page and the new tab are no item’s; what is open over a page doesn’t change its item', () => {
    expect(itemOf('/')).toBeNull();
    expect(itemOf('/w/work')).toBeNull();
    expect(itemOf('/new')).toBeNull();
    expect(itemOf('/projects/abc/nope')).toBeNull();
    expect(itemOf('/projects/abc/kanban?task=ATM-1&doc=docs/x.md')).toBe('tasks');
  });

  it('seven items for a project, five for All projects (no Inbox or Documents, CR-135)', () => {
    expect(ITEMS).toEqual(['overview', 'inbox', 'tasks', 'timeline', 'reviews', 'documents', 'analysis']);
    expect(ALL_ITEMS).toEqual(['overview', 'tasks', 'timeline', 'reviews', 'analysis']);
  });

  it('reads and writes All’s List, a project’s Inbox and Documents, and the new tab', () => {
    expect(params('/list?sprint=a')).toEqual([
      ['overview', ''],
      ['view', 'list'],
      ['sprint', 'a'],
    ]);
    expect(formatAddress(addressParams('/w/work/list'))).toBe('/w/work/list');
    expect(params('/projects/abc/inbox')).toEqual([
      ['project', 'abc'],
      ['view', 'inbox'],
    ]);
    expect(formatAddress(addressParams('/projects/abc/documents?doc=docs/x.md'))).toBe(
      '/projects/abc/documents?doc=docs/x.md',
    );
    expect(params('/new')).toEqual([['new', '']]);
    expect(formatAddress(addressParams('/new'))).toBe('/new');
    expect(formatAddress(addressParams('/w/work/new'))).toBe('/w/work/new');
    expect(namesNewTab('/new')).toBe(true);
    expect(namesNewTab('/w/work/new/')).toBe(true);
    expect(namesNewTab('/projects')).toBe(false);
    expect(namesNewTab('/?new')).toBe(false);
    expect(params('/new/x')).toEqual([]);
    for (const path of ['/list', '/new', '/w/work/new', '/projects/abc/inbox', '/projects/abc/documents'])
      expect(isPagePath(path), path).toBe(true);
    for (const path of ['/new/x', '/news', '/list/x']) expect(isPagePath(path), path).toBe(false);
  });
});

describe('the workspace in the address (ADR-003 §5)', () => {
  it('reads /w/<w> as the workspace, `default` as none, and keeps it through every page', () => {
    expect(params('/w/work')).toEqual([['workspace', 'work']]);
    expect(params('/w/work/projects/abc/list?task=T-1')).toEqual([
      ['workspace', 'work'],
      ['project', 'abc'],
      ['view', 'list'],
      ['task', 'T-1'],
    ]);
    expect(params('/w/default/board')).toEqual([
      ['overview', ''],
      ['view', 'board'],
    ]);
    expect(params('/projects?workspace=x')).toEqual([
      ['overview', ''],
      ['view', 'projects'],
    ]);
    for (const address of ['/w/work', '/w/work/projects', '/w/work/board', '/w/work/projects/abc/list?about'])
      expect(formatAddress(addressParams(address)), address).toBe(address);
    expect(formatAddress(addressParams('/w/default/projects/abc'))).toBe('/projects/abc');
    expect(addressOf(at('/w/a%20b/projects'))).toBe('/w/a%20b/projects');
  });

  it('knows which workspace an address is in, and moves to another without the first one’s project', () => {
    expect(workspaceOf('/')).toBe('default');
    expect(workspaceOf('/w/work/board')).toBe('work');
    expect(withWorkspace('/projects/abc/list?task=T-1&about', 'work')).toBe('/w/work?about');
    expect(withWorkspace('/w/work/board?sprint=a', 'default')).toBe('/board');
    expect(withWorkspace('/w/work/projects/abc', 'work')).toBe('/w/work/projects/abc');
  });

  it('moving to another workspace keeps an overview tab and an old dialog flag, and drops the document and Sprint filter', () => {
    expect(withWorkspace('/board?sprint=a&doc=x.md&about', 'work')).toBe('/w/work/board?about');
    expect(withWorkspace('/settings/features', 'work')).toBe('/w/work/settings/features');
    expect(withWorkspace('/w/work/help?topic=views', 'default')).toBe('/help?topic=views');
    expect(withWorkspace('/w/a/agents', 'b')).toBe('/w/b/agents');
    expect(withWorkspace('/?view=list&about', 'work')).toBe('/w/work?about');
    expect(withWorkspace('/', 'default')).toBe('/');
  });

  it('a /w/ without a name is no workspace, and names no page', () => {
    expect(params('/w/')).toEqual([]);
    expect(params('/w')).toEqual([]);
    expect(workspaceOf('/w/')).toBe('default');
  });

  it('an overview tab it doesn’t know is the project cards', () => {
    const write = (entries: [string, string][]) => formatAddress(new URLSearchParams(entries));
    expect(
      write([
        ['overview', ''],
        ['view', 'graph'],
      ]),
    ).toBe('/projects');
    expect(params('/kanban')).toEqual([]);
  });

  it("has a page under /w/<w> for each of the dashboard's pages", () => {
    for (const path of ['/w/work', '/w/work/', '/w/work/projects', '/w/work/projects/abc/list', '/w/work/agents'])
      expect(isPagePath(path), path).toBe(true);
    for (const path of ['/w', '/w/', '/w/work/x', '/w/work/projects/a/b/c']) expect(isPagePath(path), path).toBe(false);
  });
});

describe('a task’s page in the address', () => {
  it('reads the task from the path, the query kept', () => {
    expect(params('/projects/abc/tasks/ATM-7?sprint=S1')).toEqual([
      ['project', 'abc'],
      ['view', 'tasks'],
      ['taskpage', 'ATM-7'],
      ['sprint', 'S1'],
    ]);
    expect(params('/w/work/projects/abc/tasks/T-001')).toEqual([
      ['workspace', 'work'],
      ['project', 'abc'],
      ['view', 'tasks'],
      ['taskpage', 'T-001'],
    ]);
    expect(params('/projects/abc/tasks/ATM-7/x')).toEqual([]);
    expect(params('/projects/abc/list/ATM-7')).toEqual([]);
    expect(params('/projects/abc/kanban?taskpage=ATM-7')).toEqual([
      ['project', 'abc'],
      ['view', 'kanban'],
    ]);
  });

  it('writes it in the path, on its own view only', () => {
    const write = (entries: [string, string][]) => formatAddress(new URLSearchParams(entries));
    expect(
      write([
        ['project', 'abc'],
        ['view', 'tasks'],
        ['taskpage', 'ATM 7/x'],
      ]),
    ).toBe('/projects/abc/tasks/ATM%207%2Fx');
    expect(
      write([
        ['project', 'abc'],
        ['view', 'list'],
        ['taskpage', 'ATM-7'],
      ]),
    ).toBe('/projects/abc/list');
    const address = '/w/work/projects/abc/tasks/ATM-7?doc=docs/x.md';
    expect(formatAddress(addressParams(address))).toBe(address);
  });

  it('taskPageOf and taskPageAddress: the key, and the page in the address’s workspace with nothing over it', () => {
    expect(taskPageOf('/projects/abc/tasks/ATM-7')).toBe('ATM-7');
    expect(taskPageOf('/w/work/projects/abc/tasks/0193c0de-77aa')).toBe('0193c0de-77aa');
    for (const other of ['/projects/abc', '/projects/abc/kanban?task=ATM-7', '/projects/abc/tasks', '/board'])
      expect(taskPageOf(other)).toBeNull();
    expect(taskPageAddress('/projects/abc/kanban?task=ATM-7&sprint=S1', 'abc', 'ATM-7')).toBe(
      '/projects/abc/tasks/ATM-7',
    );
    expect(taskPageAddress('/w/work/board', 'xyz', 'XY-2')).toBe('/w/work/projects/xyz/tasks/XY-2');
  });

  it('is one of the dashboard’s pages, its key letters, digits, - and . (at most 64)', () => {
    for (const path of ['/projects/abc/tasks/ATM-7', '/projects/abc/tasks/T-001/', '/w/work/projects/abc/tasks/a.b-1'])
      expect(isPagePath(path), path).toBe(true);
    for (const path of [
      '/projects/abc/tasks/ATM 7',
      '/projects/abc/tasks/ATM_7',
      '/projects/abc/tasks/ATM-7/notes',
      '/projects/abc/tasks/' + 'a'.repeat(65),
    ])
      expect(isPagePath(path), path).toBe(false);
  });

  it('belongs to the Tasks item', () => {
    expect(itemOf('/projects/abc/tasks/ATM-7')).toBe('tasks');
  });
});

describe('a document’s page in the address', () => {
  it('reads the path’s segments after documents, the query kept; the Documents list is still a tab', () => {
    expect(params('/projects/abc/documents/docs/x.md:L40?task=T-1')).toEqual([
      ['project', 'abc'],
      ['view', 'documents'],
      ['docpage', 'docs/x.md:L40'],
      ['task', 'T-1'],
    ]);
    expect(params('/projects/abc/documents')).toEqual([
      ['project', 'abc'],
      ['view', 'documents'],
    ]);
    expect(params('/projects/abc/kanban?docpage=x.md')).toEqual([
      ['project', 'abc'],
      ['view', 'kanban'],
    ]);
  });

  it('writes it in the path, on its own tab only, round trip whole', () => {
    const write = (entries: [string, string][]) => formatAddress(new URLSearchParams(entries));
    expect(
      write([
        ['project', 'abc'],
        ['view', 'documents'],
        ['docpage', 'docs/a b.md#h'],
      ]),
    ).toBe('/projects/abc/documents/docs/a%20b.md%23h');
    expect(
      write([
        ['project', 'abc'],
        ['view', 'list'],
        ['docpage', 'docs/x.md'],
      ]),
    ).toBe('/projects/abc/list');
    const address = '/w/work/projects/abc/documents/src/app.ts:L40-L45?task=T-1';
    expect(formatAddress(addressParams(address))).toBe(address);
  });

  it('is one of the dashboard’s pages; a segment . or .. or an empty one is not', () => {
    for (const path of [
      '/projects/abc/documents/README.md',
      '/projects/abc/documents/docs/guides/svelte.md',
      '/w/work/projects/abc/documents/src/app.ts:L40',
    ])
      expect(isPagePath(path), path).toBe(true);
    for (const path of [
      '/projects/abc/documents/../x.md',
      '/projects/abc/documents/docs/./x.md',
      '/projects/abc/documents/docs//x.md',
    ])
      expect(isPagePath(path), path).toBe(false);
  });
});

describe('a review in the address (ATM-574)', () => {
  it('reads a review’s page from the path, and its view from the query', () => {
    expect(params('/projects/abc/reviews/CR-7?round=3&against=1&file=src/a.rs')).toEqual([
      ['project', 'abc'],
      ['view', 'reviews'],
      ['review', 'CR-7'],
      ['round', '3'],
      ['against', '1'],
      ['file', 'src/a.rs'],
    ]);
    expect(params('/w/work/projects/abc/reviews/CR-8.2')).toEqual([
      ['workspace', 'work'],
      ['project', 'abc'],
      ['view', 'reviews'],
      ['review', 'CR-8.2'],
    ]);
    expect(params('/projects/abc/reviews')).toEqual([
      ['project', 'abc'],
      ['view', 'reviews'],
    ]);
    expect(params('/projects/abc/list/CR-7')).toEqual([]);
    expect(params('/projects/abc/reviews/CR-7/files')).toEqual([]);
    expect(params('/projects/abc/reviews/CR-7/overview')).toEqual([]);
    expect(params('/projects/abc/reviews/CR-7/diffs/x')).toEqual([]);
    expect(params('/projects/abc/reviews?review=CR-1')).toEqual([
      ['project', 'abc'],
      ['view', 'reviews'],
    ]);
  });

  it('writes a review in the path, on the reviews tab only', () => {
    const write = (entries: [string, string][]) => formatAddress(new URLSearchParams(entries));
    expect(
      write([
        ['project', 'abc'],
        ['view', 'reviews'],
        ['review', 'CR 7/x'],
        ['file', 'a b.md'],
      ]),
    ).toBe('/projects/abc/reviews/CR%207%2Fx?file=a%20b.md');
    expect(
      write([
        ['project', 'abc'],
        ['view', 'list'],
        ['review', 'CR-7'],
      ]),
    ).toBe('/projects/abc/list');
    const address = '/w/work/projects/abc/reviews/CR-7?round=2&file=x.rs';
    expect(formatAddress(addressParams(address))).toBe(address);
  });

  it('a review’s page is one of the dashboard’s pages, its reference letters, digits, - and .', () => {
    for (const path of [
      '/projects/abc/reviews',
      '/projects/abc/reviews/CR-7',
      '/projects/abc/reviews/CR-8.2/',
      '/w/work/projects/abc/reviews/0193c0de-77aa',
      '/projects/abc/reviews/CR-7/diffs',
      '/w/work/projects/abc/reviews/CR-7/comments/',
    ])
      expect(isPagePath(path), path).toBe(true);
    for (const path of [
      '/projects/abc/reviews/CR-7/x',
      '/projects/abc/reviews/CR-7/overview',
      '/projects/abc/reviews/CR-7/diffs/x',
      '/projects/abc/reviews/CR_7',
      '/projects/abc/reviews/CR%207',
      `/projects/abc/reviews/${'x'.repeat(65)}`,
      '/projects/abc/list/CR-7',
    ])
      expect(isPagePath(path), path).toBe(false);
  });

  it('reads the review, round, round against and file a page shows', () => {
    expect(reviewOf('/projects/abc/reviews/CR-7?round=3&against=1&file=a.md')).toEqual({
      review: 'CR-7',
      section: 'overview',
      round: 3,
      against: 1,
      file: 'a.md',
      comment: null,
      base: null,
    });
    expect(reviewOf('/projects/abc/reviews/CR-7')).toEqual({
      review: 'CR-7',
      section: 'overview',
      round: null,
      against: null,
      file: null,
      comment: null,
      base: null,
    });
    for (const round of ['0', '-1', 'x', '1.5', ''])
      expect(reviewOf(`/projects/abc/reviews/CR-7?round=${round}`).round, round).toBeNull();
    expect(reviewOf('/projects/abc/reviews?round=3&file=a.md&comment=c1')).toEqual({
      review: null,
      section: 'overview',
      round: null,
      against: null,
      file: null,
      comment: null,
      base: null,
    });
    expect(reviewOf('/projects/abc/list').review).toBeNull();
  });

  it('moves to a review, a round, a file, or back to the list, keeping the rest', () => {
    const from = '/projects/abc/list?sprint=s1&task=T-1';
    expect(withReview(from, { review: 'CR-7' })).toBe('/projects/abc/reviews/CR-7?sprint=s1&task=T-1');
    expect(withReview('/projects/abc/reviews/CR-7?file=a.md', { review: 'CR-7', round: 2, against: 1 })).toBe(
      '/projects/abc/reviews/CR-7?round=2&against=1',
    );
    expect(withReview('/projects/abc/reviews/CR-7?round=2', { review: 'CR-7', round: 2, file: 'x/y.rs' })).toBe(
      '/projects/abc/reviews/CR-7?round=2&file=x/y.rs',
    );
    expect(withReview('/w/work/projects/abc/reviews/CR-7?round=2&against=1&file=a.md', { review: null })).toBe(
      '/w/work/projects/abc/reviews',
    );
  });
});

describe('a review’s sub-tab, a comment in view, the Reviews list’s filter (ATM-697)', () => {
  it('reads and writes the sub-tab in the path, the Overview at the review’s own', () => {
    expect(params('/projects/abc/reviews/CR-7/diffs?file=a.md')).toEqual([
      ['project', 'abc'],
      ['view', 'reviews'],
      ['review', 'CR-7'],
      ['section', 'diffs'],
      ['file', 'a.md'],
    ]);
    expect(reviewOf('/w/work/projects/abc/reviews/CR-7/comments').section).toBe('comments');
    expect(reviewOf('/projects/abc/reviews/CR-7?section=diffs').section).toBe('overview');
    for (const address of ['/projects/abc/reviews/CR-7/diffs?file=a.md', '/w/w/projects/abc/reviews/CR-7/comments'])
      expect(formatAddress(addressParams(address))).toBe(address);
    expect(withReview('/projects/abc/reviews/CR-7', { review: 'CR-7', section: 'diffs', file: 'a.md' })).toBe(
      '/projects/abc/reviews/CR-7/diffs?file=a.md',
    );
    expect(withReview('/projects/abc/reviews/CR-7/diffs', { review: 'CR-7', section: 'overview' })).toBe(
      '/projects/abc/reviews/CR-7',
    );
  });

  it('an unsaved live view keeps its base in the query; any other review or the list has none (ATM-628)', () => {
    const address = '/projects/abc/reviews/live?base=main';
    expect(reviewOf(address)).toMatchObject({ review: UNSAVED_LIVE, base: 'main' });
    expect(withReview('/projects/abc/reviews', { review: UNSAVED_LIVE, base: 'main' })).toBe(address);
    expect(withReview('/projects/abc/reviews', { review: UNSAVED_LIVE })).toBe('/projects/abc/reviews/live');
    expect(reviewOf('/projects/abc/reviews/CR-7?base=main').base).toBeNull();
    expect(withReview(address, { review: 'CR-8', base: 'main' })).toBe('/projects/abc/reviews/CR-8');
    expect(withReview(address, { review: null })).toBe('/projects/abc/reviews');
  });

  it('reads and writes the comment in view in the query, never as an anchor', () => {
    const address = '/projects/abc/reviews/CR-7/diffs?file=docs/x.md&comment=c12';
    expect(reviewOf(address)).toMatchObject({ section: 'diffs', file: 'docs/x.md', comment: 'c12' });
    expect(withReview(address, { review: 'CR-7', section: 'diffs', file: 'docs/x.md', comment: 'c12' })).toBe(address);
    expect(reviewOf('/projects/abc/reviews/CR-7?comment=').comment).toBeNull();
    expect(withReview(address, { review: 'CR-8' })).toBe('/projects/abc/reviews/CR-8');
    expect(withReview(address, { review: null })).toBe('/projects/abc/reviews');
  });

  it('reads and writes the list’s filter and search, each field it names', () => {
    const query = {
      q: 'tabs nav',
      status: ['waiting', 'live'],
      author: 'ana',
      reviewer: '',
      task: 'ATM-7',
      branch: '',
    };
    const address = withReviewList('/projects/abc/reviews', query);
    expect(address).toBe('/projects/abc/reviews?q=tabs%20nav&status=waiting,live&author=ana&tasks=ATM-7');
    expect(reviewListOf(address)).toEqual(query);
    expect(reviewListOf('/projects/abc/reviews')).toBeNull();
    expect(reviewListOf('/projects/abc/reviews?sprint=s1')).toBeNull();
    expect(reviewListOf('/projects/abc/reviews/CR-7?q=x')).toBeNull();
    expect(reviewListOf('/projects/abc/list?q=x')).toBeNull();
    expect(withReviewList(`${address}&sprint=s1`, { ...query, q: '', status: [], author: '', task: '' })).toBe(
      '/projects/abc/reviews?sprint=s1',
    );
    expect(withReview(`${address}&task=T-1`, { review: 'CR-7' })).toBe('/projects/abc/reviews/CR-7?task=T-1');
  });

  it('the sub-tab route’s values are the address’s', () => {
    expect(REVIEW_SECTION_PATHS).toEqual(REVIEW_SECTIONS.filter((s) => s !== 'overview'));
  });
});

describe('a remote project in the address', () => {
  it.each([
    ['/projects/1f3a9c2e@build-box/kanban', '1f3a9c2e@build-box', 'kanban'],
    ['/projects/atm%40box/list', 'atm@box', 'list'],
    ['/w/work/projects/atm@box', 'atm@box', null],
  ])('%s is project %s', (address, project, view) => {
    const params = addressParams(address);
    expect([params.get('project'), params.get('view')]).toEqual([project, view]);
  });

  it('is written with its @ readable, on each of its pages; an ID that isn’t the form is encoded', () => {
    const at = (entries: Record<string, string>) => formatAddress(new URLSearchParams(entries));
    expect(at({ project: 'atm@build-box', view: 'kanban' })).toBe('/projects/atm@build-box/kanban');
    expect(at({ workspace: 'work', project: 'atm@box', view: 'tasks', taskpage: 'ATM-7' })).toBe(
      '/w/work/projects/atm@box/tasks/ATM-7',
    );
    expect(at({ project: 'atm@box', view: 'reviews', review: 'CR-7', section: 'diffs' })).toBe(
      '/projects/atm@box/reviews/CR-7/diffs',
    );
    expect(taskPageAddress('/projects/atm@box/kanban', 'atm@box', 'ATM-7')).toBe('/projects/atm@box/tasks/ATM-7');
    expect(at({ project: 'a@b@c' })).toBe('/projects/a%40b%40c');
    expect(at({ project: 'atm@-box' })).toBe('/projects/atm%40-box');
  });

  it('is a page as atm serve answers one: @ only as the form, after the project’s ID', () => {
    for (const page of [
      '/projects/atm@box',
      '/projects/1f3a9c2e@build-box/kanban',
      '/w/work/projects/atm@box/reviews/CR-7/comments',
      '/projects/atm@box/documents/docs/x.md',
      '/projects/atm%40box/list',
    ])
      expect(isPagePath(page), page).toBe(true);
    for (const other of [
      '/projects/@box',
      '/projects/atm@',
      '/projects/atm@-box',
      '/projects/atm@box@other',
      '/projects/atm@b_x',
      `/projects/atm@${'m'.repeat(33)}`,
    ])
      expect(isPagePath(other), other).toBe(false);
  });
});
