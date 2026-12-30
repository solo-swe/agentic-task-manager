import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { WorkspaceMember } from '../../src/lib/api/workspace-changes';
import { defaultCustomization, everything } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import { rememberTab } from '../../src/lib/project-tabs';
import ProjectLevel from '../../src/lib/shell/zoom/ProjectLevel.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import { summary } from './summary.helpers';

const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', async (actual) => ({ ...(await actual()), navigate }));
const api = vi.hoisted(() => ({
  members: [] as WorkspaceMember[],
  loadMembers: vi.fn(async () => api.members),
  loadRemoteMembers: vi.fn(async () => []),
  editWorkspace: vi.fn(async () => ({ ok: true as const, body: {} })),
  deleteWorkspace: vi.fn(async () => ({ ok: true as const, body: {} })),
  addKnownProject: vi.fn(async () => ({ ok: true as const, body: {} })),
  removeProject: vi.fn(async () => ({ ok: true as const, body: {} })),
  removeRemoteEntry: vi.fn(async () => ({ ok: true as const, body: { removed: true } })),
  pruneWorkspace: vi.fn(async () => ({ ok: false as const, message: 'the app’s' })),
  addFolder: vi.fn(async () => ({ ok: false as const, message: 'in the app' })),
  setUpFolder: vi.fn(async () => ({ ok: false as const, message: 'in the app' })),
  chooseFolder: vi.fn(async () => ({ ok: false as const, message: 'in the app' })),
}));
vi.mock('../../src/lib/api/workspace-changes', () => api);

const tiles = (container: HTMLElement) =>
  [...container.querySelectorAll<HTMLAnchorElement>('#project-level .level-tile')].map((t) => t.dataset.view);

describe('ProjectLevel (ATM-1393)', () => {
  beforeEach(() => {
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
      api.members = [{ id: 'atm', name: 'atm', path: '/a', missing: false }];
    });

    it('Add another project last, which opens Add project in place; Done brings the tiles back', async () => {
      const { container } = render(ProjectLevel, { workspace: 'default', scope: { kind: 'project', id: 'atm' } });
      const grid = container.querySelector('#project-level')!;
      expect(grid.lastElementChild?.id).toBe('project-level-add');
      await fireEvent.click(grid.lastElementChild!);
      expect(container.querySelector('#project-level')).toBeNull();
      expect(container.querySelector('#project-level-adding')).not.toBeNull();
      await waitFor(() => expect(api.loadMembers).toHaveBeenCalled());
      await fireEvent.click(container.querySelector('#project-level-add-done')!);
      expect(container.querySelector('#project-level')).not.toBeNull();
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

  it('with several projects, no Add another project: the workspace’s page adds them', () => {
    const { container } = render(ProjectLevel, { workspace: 'default', scope: { kind: 'project', id: 'atm' } });
    expect(container.querySelector('#project-level-add')).toBeNull();
  });
});
