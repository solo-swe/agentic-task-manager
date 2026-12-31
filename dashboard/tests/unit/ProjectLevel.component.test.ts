import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization, everything } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import { rememberTab } from '../../src/lib/project-tabs';
import ProjectLevel from '../../src/lib/shell/zoom/ProjectLevel.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import { summary } from './summary.helpers';

const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', async (actual) => ({ ...(await actual()), navigate }));

const tiles = (container: HTMLElement) =>
  [...container.querySelectorAll<HTMLAnchorElement>('#project-level .level-tile')].map((t) => t.dataset.view);

describe('ProjectLevel (ATM-1393)', () => {
  beforeEach(() => {
    Element.prototype.scrollIntoView = vi.fn();
    navigate.mockClear();
    customization.value = everything();
    dashboard.workspaces = [{ id: 'default', projects: 2 }];
    dashboard.projects = [
      { id: 'atm', name: 'atm', path: '/a', missing: false, summary: summary({ total: 4, done: 1 }) },
      { id: 'sdb', name: 'sidedb', path: '/b', missing: false, summary: summary({ total: 4, done: 3 }) },
    ] as unknown as typeof dashboard.projects;
  });
  afterEach(() => {
    customization.value = defaultCustomization();
    dashboard.projects = [];
    dashboard.workspaces = [{ id: 'default', projects: 0 }];
  });

  it('a project’s views as tiles, each saying what is in it from its own summary; the one last shown outlined', () => {
    rememberTab('atm', 'list');
    const { container } = render(ProjectLevel, { workspace: 'default', scope: { kind: 'project', id: 'atm' } });
    expect(tiles(container)).toContain('kanban');
    expect(container.querySelector('[data-view="project"] .level-tile-line')).toHaveTextContent('25% done');
    expect(container.querySelector('.level-tile.last')?.getAttribute('data-view')).toBe('list');
  });

  it('arriving, the tile last shown should have the focus, the tiles one Tab stop (ATM-1429)', () => {
    rememberTab('atm', 'list');
    const { container } = render(ProjectLevel, { workspace: 'default', scope: { kind: 'project', id: 'atm' } });
    const list = container.querySelector<HTMLElement>('.level-tile[data-view="list"]')!;
    expect(document.activeElement).toBe(list);
    const stops = [...container.querySelectorAll<HTMLElement>('.level-tile')].filter((t) => t.tabIndex === 0);
    expect(stops).toEqual([list]);
  });

  it('All projects’: every project’s summaries together', () => {
    const { container } = render(ProjectLevel, { workspace: 'default', scope: { kind: 'all' } });
    expect(container.querySelector('[data-view="projects"] .level-tile-line')).toHaveTextContent('50% done');
  });

  it('a click opens the view in this tab', async () => {
    const { container } = render(ProjectLevel, { workspace: 'default', scope: { kind: 'project', id: 'atm' } });
    await fireEvent.click(container.querySelector('[data-view="kanban"]')!);
    expect(navigate).toHaveBeenCalledWith('/projects/atm/kanban');
  });

  describe('the only project’s, the top of the shell (ATM-1411)', () => {
    beforeEach(() => {
      dashboard.workspaces = [{ id: 'default', projects: 1 }];
      dashboard.projects = dashboard.projects.slice(0, 1);
    });

    it('Add another project last, which opens the workspace’s page with Add project open', async () => {
      const { container } = render(ProjectLevel, { workspace: 'default', scope: { kind: 'project', id: 'atm' } });
      const grid = container.querySelector('#project-level')!;
      expect(grid.lastElementChild?.id).toBe('project-level-add');
      expect(grid.lastElementChild?.getAttribute('href')).toBe('/projects?add');
      await fireEvent.click(grid.lastElementChild!);
      expect(navigate).toHaveBeenCalledWith('/projects?add');
    });

    it('not with a second project, nor with a second workspace', () => {
      dashboard.workspaces = [
        { id: 'default', projects: 1 },
        { id: 'home', projects: 0 },
      ];
      const { container } = render(ProjectLevel, { workspace: 'default', scope: { kind: 'project', id: 'atm' } });
      expect(container.querySelector('#project-level-add')).toBeNull();
    });
  });

  it('a store switch the project’s clone cannot follow yet: what to do, above its views; not on another’s (ATM-1440)', () => {
    dashboard.projects[0].summary = {
      ...dashboard.projects[0].summary!,
      store_switch: {
        needs: { kind: 'user_step', step: 'sign in with `cloud login`' },
        line: 'this project moved to cloud: sign in with `cloud login` to follow it',
      },
    };
    const { container } = render(ProjectLevel, { workspace: 'default', scope: { kind: 'project', id: 'atm' } });
    const notice = container.querySelector('#store-switch-notice');
    expect(notice).toHaveTextContent('this project moved to cloud: sign in with `cloud login` to follow it');
    expect(notice?.nextElementSibling?.id).toBe('project-level');
    const other = render(ProjectLevel, { workspace: 'default', scope: { kind: 'project', id: 'sdb' } });
    expect(other.container.querySelector('#store-switch-notice')).toBeNull();
  });

  it('with several projects, no Add another project: the workspace’s page adds them', () => {
    const { container } = render(ProjectLevel, { workspace: 'default', scope: { kind: 'project', id: 'atm' } });
    expect(container.querySelector('#project-level-add')).toBeNull();
  });
});
