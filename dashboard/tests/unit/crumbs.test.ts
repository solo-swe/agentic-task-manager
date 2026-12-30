import { describe, expect, it } from 'vitest';
import { crumbsOf, levelUp, type CrumbSources, type Level } from '../../src/lib/crumbs';

const NONE: CrumbSources = { workspaces: [{ id: 'default', name: '' }], projects: [] };
const ONE: CrumbSources = { workspaces: [{ id: 'default', name: '' }], projects: [{ id: 'atm', name: 'atm' }] };
const MANY: CrumbSources = {
  workspaces: [{ id: 'default', name: '' }],
  projects: [
    { id: 'atm', name: 'atm' },
    { id: 'sdb', name: 'sidedb' },
  ],
};
const WORKSPACES: CrumbSources = {
  workspaces: [
    { id: 'default', name: 'Solo SWE' },
    { id: 'home', name: '' },
  ],
  projects: [{ id: 'sdb', name: 'sidedb' }],
};

const shown = (address: string, sources: CrumbSources) =>
  crumbsOf(address, sources).map((c) => [c.level, c.label, c.address] as [Level, string, string | null]);

describe('the crumbs of an address', () => {
  it.each([
    ['no project: the mark alone, opening the workspace’s page', '/', NONE, [['workspace', 'atm', '/projects']]],
    [
      'one project, its Kanban: the mark opens its level, no workspace and no project crumb (ATM-1411)',
      '/projects/atm/kanban',
      ONE,
      [
        ['project', 'atm', '/projects/atm'],
        ['view', 'Kanban', '/projects/atm/kanban'],
      ],
    ],
    [
      'several projects, one workspace: the same, the project by its name',
      '/projects/sdb/list',
      MANY,
      [
        ['workspace', 'atm', '/projects'],
        ['project', 'sidedb', '/projects/sdb'],
        ['view', 'Task List', '/projects/sdb/list'],
      ],
    ],
    [
      'several workspaces: the mark opens Workspaces, the workspace’s crumb by its name',
      '/projects/sdb/kanban',
      WORKSPACES,
      [
        ['workspaces', 'atm', '/workspaces'],
        ['workspace', 'Solo SWE', '/projects'],
        ['project', 'sidedb', '/projects/sdb'],
        ['view', 'Kanban', '/projects/sdb/kanban'],
      ],
    ],
    [
      'another workspace, by its ID without a name, its addresses under it',
      '/w/home/projects/sdb/graph',
      WORKSPACES,
      [
        ['workspaces', 'atm', '/workspaces'],
        ['workspace', 'home', '/w/home/projects'],
        ['project', 'sidedb', '/w/home/projects/sdb'],
        ['view', 'Dependencies', '/w/home/projects/sdb/graph'],
      ],
    ],
    [
      'a project the list doesn’t have, by its ID',
      '/projects/gone/inbox',
      MANY,
      [
        ['workspace', 'atm', '/projects'],
        ['project', 'gone', '/projects/gone'],
        ['view', 'Inbox', '/projects/gone/inbox'],
      ],
    ],
  ] as [string, string, CrumbSources, [Level, string, string | null][]][])('%s', (_, address, sources, crumbs) => {
    expect(shown(address, sources)).toEqual(crumbs);
  });

  it.each([
    ['the Workspaces page: the mark', '/workspaces', WORKSPACES, ['workspaces']],
    ['the workspace’s page, one workspace: the mark', '/projects', MANY, ['workspace']],
    ['the workspace’s page, several: the mark and the workspace', '/projects', WORKSPACES, ['workspaces', 'workspace']],
    ['the landing page is the workspace’s', '/', MANY, ['workspace']],
    ['a project’s level', '/projects/atm', MANY, ['workspace', 'project']],
    ['the only project’s level: the mark alone', '/projects/atm', ONE, ['project']],
    ['a view', '/projects/atm/timeline', MANY, ['workspace', 'project', 'view']],
    ['the only project’s view: the mark and the view', '/projects/atm/timeline', ONE, ['project', 'view']],
    ['All projects’ level', '/all', MANY, ['workspace', 'project']],
    ['an All projects view', '/board', WORKSPACES, ['workspaces', 'workspace', 'project', 'view']],
  ] as [string, string, CrumbSources, Level[]][])('each level: %s', (_, address, sources, levels) => {
    expect(crumbsOf(address, sources).map((c) => c.level)).toEqual(levels);
  });

  it('All projects: its level at /all, its views by their tabs’ names', () => {
    expect(shown('/all', MANY)).toEqual([
      ['workspace', 'atm', '/projects'],
      ['project', 'All projects', '/all'],
    ]);
    expect(shown('/board', MANY).slice(1)).toEqual([
      ['project', 'All projects', '/all'],
      ['view', 'Omniboard', '/board'],
    ]);
    expect(shown('/w/home/reviews', WORKSPACES).slice(2)).toEqual([
      ['project', 'All projects', '/w/home/all'],
      ['view', 'Code Reviews', '/w/home/reviews'],
    ]);
    expect(shown('/all/projects', MANY).slice(1)).toEqual([
      ['project', 'All projects', '/all'],
      ['view', 'Overview', '/all/projects'],
    ]);
  });

  it.each([
    ['a task: its key, under the Kanban', '/projects/atm/tasks/ATM-12', 'Kanban', '/projects/atm/kanban', 'ATM-12'],
    [
      'a review: its ID, under Code Reviews',
      '/projects/atm/reviews/CR-41/diffs',
      'Code Reviews',
      '/projects/atm/reviews',
      'CR-41',
    ],
    [
      'a document: its file’s name',
      '/projects/atm/documents/docs/x.md',
      'Documents',
      '/projects/atm/documents',
      'x.md',
    ],
  ])('each kind of item, %s, with no address of its own', (_, address, view, viewAddress, item) => {
    expect(shown(address, MANY).slice(2)).toEqual([
      ['view', view, viewAddress],
      ['item', item, null],
    ]);
  });

  it('a document by its title once loaded', () => {
    expect(crumbsOf('/projects/atm/documents/docs/x.md', { ...ONE, documentTitle: 'The design' }).at(-1)?.label).toBe(
      'The design',
    );
  });

  it('a view’s query (a sprint, a task open over it) changes nothing', () => {
    expect(shown('/projects/atm/kanban?sprint=a&task=ATM-1', ONE)).toEqual(shown('/projects/atm/kanban', ONE));
  });

  it.each([
    ['Settings', '/settings/keys', '/settings'],
    ['Help', '/help?topic=keys', '/help'],
    ['New tab', '/new', '/new'],
  ])('%s: the mark and the page, no workspace or project', (label, address, own) => {
    expect(shown(address, WORKSPACES)).toEqual([
      ['workspaces', 'atm', '/workspaces'],
      ['page', label, own],
    ]);
  });
});

describe('one level up', () => {
  it.each([
    ['an item: its view', '/projects/atm/reviews/CR-41', ONE, '/projects/atm/reviews'],
    ['a view: its project’s level', '/projects/atm/list', ONE, '/projects/atm'],
    ['an All projects view: All projects’ level', '/board', ONE, '/all'],
    ['All projects’ Overview: All projects’ level', '/all/projects', ONE, '/all'],
    ['a project’s level, one workspace: the workspace’s page', '/projects/atm', MANY, '/projects'],
    ['the only project’s level: the top', '/projects/atm', ONE, null],
    ['All projects’ level: the workspace’s page', '/w/home/all', WORKSPACES, '/w/home/projects'],
    ['the workspace’s page, several workspaces: Workspaces', '/projects', WORKSPACES, '/workspaces'],
    ['the workspace’s page, one workspace: the top', '/projects', ONE, null],
    ['the Workspaces page: the top', '/workspaces', WORKSPACES, null],
    ['no project: the top', '/', NONE, null],
    ['Settings: the mark’s level', '/settings', MANY, '/projects'],
    ['Settings, one project: its level', '/settings', ONE, '/projects/atm'],
  ] as [string, string, CrumbSources, string | null][])('%s', (_, address, sources, up) => {
    expect(levelUp(address, sources)).toBe(up);
  });
});
