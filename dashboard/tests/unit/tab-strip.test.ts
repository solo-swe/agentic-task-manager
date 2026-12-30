import { describe, expect, it } from 'vitest';
import type { CrumbSources } from '../../src/lib/crumbs';
import { stripTab, topAddress } from '../../src/lib/tab-strip';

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

describe('a tab on the zoom shell’s strip', () => {
  it.each([
    ['Workspaces', '/workspaces', WORKSPACES, 'Workspaces', 'layout-grid'],
    ['a workspace, by its name', '/projects', WORKSPACES, 'Solo SWE', 'layers'],
    ['a workspace without a name, by its ID', '/w/home/projects', WORKSPACES, 'home', 'layers'],
    ['a project’s level, by its name', '/projects/sdb', MANY, 'sidedb', 'folder'],
    ['All projects’ level', '/all', MANY, 'All projects', 'layout-grid'],
    ['a view, with its project', '/projects/sdb/kanban', MANY, 'Kanban · sidedb', 'square-kanban'],
    ['All projects’ view, with All projects', '/all/projects', MANY, 'Overview · All projects', 'layout-dashboard'],
    ['the only project’s view, with its project', '/projects/atm/list', ONE, 'Task List · atm', 'list-todo'],
    ['a task, by its key', '/projects/atm/tasks/ATM-7', MANY, 'ATM-7', 'square-kanban'],
    ['a review, by its reference', '/projects/atm/reviews/CR-612', MANY, 'CR-612', 'file-diff'],
    ['Settings', '/settings', MANY, 'Settings', 'settings'],
  ] as const)('%s should be named and drawn as its place', (_, address, sources, title, icon) => {
    const tab = stripTab(address, sources);
    expect([tab.title, tab.icon]).toEqual([title, icon]);
  });

  it('its hover should say its full crumbs', () => {
    expect(stripTab('/projects/sdb/kanban', WORKSPACES).crumbs).toBe('atm › Solo SWE › sidedb › Kanban');
  });
});

describe('where a new tab opens', () => {
  it('with several projects should be Workspaces, the top zoom level', () => {
    expect(topAddress('/projects/sdb/kanban', MANY)).toBe('/workspaces');
    expect(topAddress('/projects/sdb/kanban', WORKSPACES)).toBe('/workspaces');
  });

  it('with one workspace of one project should be that project’s level, as the first run shows it', () => {
    expect(topAddress('/projects/atm/kanban', ONE)).toBe('/projects/atm');
  });
});
