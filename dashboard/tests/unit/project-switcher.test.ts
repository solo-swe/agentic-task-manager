import { describe, expect, it } from 'vitest';
import { placeOf } from '../../src/lib/address';
import { BAR_PROJECTS, switcherEntries, type ShownViews, type SwitcherProject } from '../../src/lib/project-switcher';

const VIEWS: ShownViews = {
  project: ['kanban', 'list', 'graph', 'project', 'inbox', 'reviews', 'documents'],
  all: ['projects', 'board', 'list', 'reviews'],
};
const projects = (n: number): SwitcherProject[] =>
  Array.from({ length: n }, (_, i) => ({
    id: `p${i + 1}`,
    name: `Project ${i + 1}`,
    needs: Array.from({ length: i }, (_, j) => `T-${j + 1} Task: a question for you`),
  }));

const at = (address: string, list = projects(3), views = VIEWS) =>
  switcherEntries(placeOf(address), 'default', list, views, 'pages');
const addresses = (address: string, list = projects(3), views = VIEWS) =>
  [...at(address, list, views)!.bar, ...at(address, list, views)!.more].map((e) => e.address);

describe('the project switcher’s entries (ATM-1412)', () => {
  it('none under two projects', () => {
    expect(at('/projects/p1/kanban', [])).toBeNull();
    expect(at('/projects/p1/kanban', projects(1))).toBeNull();
  });

  it('two projects: All projects numbered 0, then each project from 1, with what needs you; All lists them all', () => {
    const entries = at('/projects/p2/kanban', projects(2))!;
    expect(entries.bar.map((e) => [e.number, e.label, e.needs, e.current])).toEqual([
      [0, 'All projects', ['Project 2: T-1 Task: a question for you'], false],
      [1, 'Project 1', [], false],
      [2, 'Project 2', ['T-1 Task: a question for you'], true],
    ]);
    expect(entries.more).toEqual([]);
  });

  it.each([
    [5, 5, 0],
    [6, 5, 1],
    [9, 5, 4],
  ])('%i projects: %i in the bar, %i in the … menu, numbered on in their order', (n, bar, more) => {
    const entries = at('/projects/p1/kanban', projects(n))!;
    expect(entries.bar).toHaveLength(bar + 1);
    expect(entries.more).toHaveLength(more);
    expect([...entries.bar, ...entries.more].map((e) => e.number)).toEqual(Array.from({ length: n + 1 }, (_, i) => i));
    expect(BAR_PROJECTS).toBe(5);
  });

  it.each([
    ['the workspace’s page', '/projects'],
    ['the workspace’s page in another workspace', '/w/home/projects'],
    ['the landing page', '/'],
    ['the Workspaces page', '/workspaces'],
  ])('hidden on %s', (_, address) => {
    expect(at(address)).toBeNull();
  });

  it('hidden in queue mode', () => {
    expect(switcherEntries(placeOf('/projects/p1/kanban'), 'default', projects(3), VIEWS, 'queue')).toBeNull();
  });

  it('a project’s view kept in another project: Kanban to Kanban, and All projects’ counterpart', () => {
    expect(addresses('/projects/p1/list')).toEqual([
      '/list',
      '/projects/p1/list',
      '/projects/p2/list',
      '/projects/p3/list',
    ]);
    expect(addresses('/projects/p1/kanban')[0]).toBe('/board');
    expect(addresses('/projects/p1/project')[0]).toBe('/all/projects');
  });

  it('All projects’ view to each project’s of the same kind, the Omniboard to its Kanban', () => {
    expect(addresses('/board')).toEqual([
      '/board',
      '/projects/p1/kanban',
      '/projects/p2/kanban',
      '/projects/p3/kanban',
    ]);
    expect(at('/board')!.bar[0].current).toBe(true);
  });

  it('a view the other side hasn’t: its first view', () => {
    expect(addresses('/projects/p1/graph')[0]).toBe('/all/projects');
    expect(addresses('/projects/p1/inbox')[0]).toBe('/all/projects');
    const noKanban = { ...VIEWS, project: ['list', 'kanban'].filter((v) => v !== 'kanban') };
    expect(addresses('/board', projects(2), noKanban)[1]).toBe('/projects/p1/list');
  });

  it('an item’s page keeps its view: a review to each project’s Code Reviews, a task to its Kanban', () => {
    expect(addresses('/projects/p1/reviews/CR-4')).toEqual([
      '/reviews',
      '/projects/p1/reviews',
      '/projects/p2/reviews',
      '/projects/p3/reviews',
    ]);
    expect(addresses('/projects/p2/tasks/ATM-1')[1]).toBe('/projects/p1/kanban');
    expect(at('/projects/p2/tasks/ATM-1')!.bar[2].current).toBe(true);
  });

  it('a level to the other levels', () => {
    expect(addresses('/projects/p1')).toEqual(['/all', '/projects/p1', '/projects/p2', '/projects/p3']);
    const home = switcherEntries(placeOf('/w/home/all'), 'home', projects(2), VIEWS, 'pages')!;
    expect(home.bar.map((e) => e.address)).toEqual(['/w/home/all', '/w/home/projects/p1', '/w/home/projects/p2']);
  });

  it('a page outside the levels (Settings): each one’s first view, none current', () => {
    expect(addresses('/settings')).toEqual([
      '/all/projects',
      '/projects/p1/kanban',
      '/projects/p2/kanban',
      '/projects/p3/kanban',
    ]);
    expect(at('/settings')!.bar.some((e) => e.current)).toBe(false);
  });

  it('a scope that shows no view: its level', () => {
    expect(addresses('/settings', projects(2), { project: [], all: [] })).toEqual([
      '/all',
      '/projects/p1',
      '/projects/p2',
    ]);
  });
});
