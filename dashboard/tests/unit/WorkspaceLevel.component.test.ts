import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { WorkspaceMember } from '../../src/lib/api/workspace-changes';
import { defaultCustomization, withFeature } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import { machineLinks } from '../../src/lib/machines/links.svelte';
import WorkspaceLevel from '../../src/lib/shell/zoom/WorkspaceLevel.svelte';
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
const openUrl = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/api/shell', async (actual) => ({ ...(await actual()), openUrl }));

const project = (id: string, name: string) => ({ id, name, path: `/p/${id}`, missing: false, summary: summary() });

describe('WorkspaceLevel (ATM-1394)', () => {
  beforeEach(() => {
    Element.prototype.scrollIntoView = vi.fn();
    navigate.mockClear();
    dashboard.layout = 'tab';
    customization.value = withFeature(defaultCustomization(), 'zoom_shell', true);
    dashboard.workspace = 'default';
    dashboard.projectsLoaded = true;
    dashboard.workspaces = [{ id: 'default', projects: 2, name: 'Solo SWE' }];
    dashboard.projects = [project('a', 'Alpha'), project('b', 'Beta')] as unknown as typeof dashboard.projects;
    api.members = [
      { id: 'a', name: 'Alpha', path: '/p/a', missing: false },
      { id: 'b', name: 'Beta', path: '/p/b', missing: false },
    ];
  });
  afterEach(() => {
    customization.value = defaultCustomization();
    dashboard.address = '/';
    dashboard.projects = [];
    dashboard.projectsLoaded = false;
    dashboard.workspaces = [{ id: 'default', projects: 0 }];
  });

  it('a header with the workspace’s name, Edit workspace and, with one workspace, New workspace', async () => {
    const { container } = render(WorkspaceLevel, { workspace: 'default' });
    expect(container.querySelector('.workspace-level-name')).toHaveTextContent('Solo SWE');
    await fireEvent.click(container.querySelector('#workspace-level-new')!);
    expect(navigate).toHaveBeenCalledWith('/workspaces?draft');
  });

  it('with several workspaces, New workspace is the Workspaces page’s, not here', () => {
    dashboard.workspaces = [
      { id: 'default', projects: 2 },
      { id: 'home', projects: 0 },
    ];
    const { container } = render(WorkspaceLevel, { workspace: 'default' });
    expect(container.querySelector('#workspace-level-new')).toBeNull();
  });

  it('All projects first, the projects’ cards, Add a project last; a card opens the project’s level', async () => {
    const { container } = render(WorkspaceLevel, { workspace: 'default' });
    const grid = container.querySelector('#workspace-level-grid')!;
    expect(grid.firstElementChild?.id).toBe('workspace-level-all');
    expect(grid.firstElementChild).toHaveTextContent('2 projects');
    expect(grid.lastElementChild?.id).toBe('workspace-level-add');
    const cards = [...grid.querySelectorAll('.workspace-level-card.project')];
    expect(cards.map((c) => c.getAttribute('data-id'))).toEqual(['a', 'b']);
    expect(grid.querySelector('.project-card')).toBeNull();
    await fireEvent.click(grid.querySelector('#workspace-level-all')!);
    expect(navigate).toHaveBeenLastCalledWith('/all');
    await fireEvent.click(grid.querySelector('.workspace-level-card.project[data-id="b"]')!);
    expect(navigate).toHaveBeenLastCalledWith('/projects/b');
  });

  it('arriving, All projects should have the focus, the cards one Tab stop up to Add a project (ATM-1429)', () => {
    const { container } = render(WorkspaceLevel, { workspace: 'default' });
    const all = container.querySelector('#workspace-level-all');
    expect(document.activeElement).toBe(all);
    const cards = [...container.querySelectorAll<HTMLElement>('#workspace-level-grid .workspace-level-card')];
    expect(cards.map((c) => c.tabIndex)).toEqual([0, -1, -1, -1]);
  });

  it('a project’s card is simple, as All projects’: its logo, its name, and one line', () => {
    dashboard.projects = [
      { ...project('a', 'Alpha'), summary: summary({ active_sprint: { id: 'Launch' } as never }) },
      { ...project('b', 'Beta'), summary: summary({ total: 10, done: 4, skipped: 2 }) },
      { ...project('c', 'Gone'), missing: true, summary: null },
    ] as unknown as typeof dashboard.projects;
    const { container } = render(WorkspaceLevel, { workspace: 'default' });
    const line = (id: string) =>
      container.querySelector(`.workspace-level-card.project[data-id="${id}"] .workspace-level-card-line`);
    expect(container.querySelector('.workspace-level-card.project[data-id="a"]')).toHaveTextContent('Alpha');
    expect(line('a')).toHaveTextContent('Sprint: Launch');
    expect(line('b')).toHaveTextContent('4 of 8 done');
    expect(line('c')).toHaveTextContent('Folder not found');
    expect(
      container.querySelector('.workspace-level-card.project[data-id="a"] .workspace-level-card-mark'),
    ).not.toBeNull();
  });

  describe('the first run (ATM-1396)', () => {
    it('no project: Add your first project, what a project is, and the button that opens Add project', async () => {
      dashboard.projects = [];
      const { container } = render(WorkspaceLevel, { workspace: 'default' });
      expect(container.querySelector('#workspace-level-first')).toHaveTextContent('Add your first project');
      expect(container.querySelector('#workspace-level-grid')).toBeNull();
      await fireEvent.click(container.querySelector('#workspace-level-first-add')!);
      expect(container.querySelector('#workspace-level-first')).toBeNull();
      await waitFor(() => expect(api.loadMembers).toHaveBeenCalled());
    });

    it('the first project added opens its Kanban at once; a second stays here', async () => {
      dashboard.projects = [];
      render(WorkspaceLevel, { workspace: 'default' });
      dashboard.projects = [project('a', 'Alpha')] as unknown as typeof dashboard.projects;
      await waitFor(() => expect(navigate).toHaveBeenCalledWith('/projects/a/kanban'));
      navigate.mockClear();
      dashboard.projects = [project('a', 'Alpha'), project('b', 'Beta')] as unknown as typeof dashboard.projects;
      await new Promise((r) => setTimeout(r));
      expect(navigate).not.toHaveBeenCalled();
    });

    it('one workspace with one project: its page in this one’s place, so a first user never sees a workspace', () => {
      dashboard.projects = [project('a', 'Alpha')] as unknown as typeof dashboard.projects;
      render(WorkspaceLevel, { workspace: 'default' });
      expect(navigate).toHaveBeenCalledWith('/projects/a', { replace: true });
    });

    it('one project of several workspaces: this level stays, the workspaces being there already', () => {
      dashboard.workspaces = [
        { id: 'default', projects: 1 },
        { id: 'home', projects: 0 },
      ];
      dashboard.projects = [project('a', 'Alpha')] as unknown as typeof dashboard.projects;
      render(WorkspaceLevel, { workspace: 'default' });
      expect(navigate).not.toHaveBeenCalled();
    });

    it('asked for with ?add (the atm mark’s menu): Add project open, the address its plain page, the only project kept here while adding, its page once done', async () => {
      dashboard.projects = [project('a', 'Alpha')] as unknown as typeof dashboard.projects;
      dashboard.address = '/projects?add';
      const { container } = render(WorkspaceLevel, { workspace: 'default' });
      expect(navigate).toHaveBeenCalledWith('/projects', { replace: true });
      expect(navigate).not.toHaveBeenCalledWith('/projects/a', { replace: true });
      expect(container.querySelector('#workspace-level-grid')).toBeNull();
      await waitFor(() => expect(api.loadMembers).toHaveBeenCalled());
      dashboard.address = '/projects';
      await fireEvent.click(container.querySelector('#workspace-level-edit')!);
      expect(navigate).toHaveBeenCalledWith('/projects/a', { replace: true });
    });

    it('?add while already on the page opens Add project there too', async () => {
      dashboard.address = '/projects';
      const { container } = render(WorkspaceLevel, { workspace: 'default' });
      expect(container.querySelector('#workspace-level-grid')).not.toBeNull();
      dashboard.address = '/projects?add';
      await waitFor(() => expect(container.querySelector('#workspace-level-grid')).toBeNull());
      expect(container.querySelector('#workspace-level-edit')).toHaveTextContent('Done');
    });

    it('New workspace only once there are two projects; Edit workspace only once there is one', () => {
      dashboard.projects = [];
      const { container, unmount } = render(WorkspaceLevel, { workspace: 'default' });
      expect(container.querySelector('#workspace-level-edit')).toBeNull();
      expect(container.querySelector('#workspace-level-new')).toBeNull();
      unmount();
      dashboard.projects = [project('a', 'Alpha'), project('b', 'Beta')] as unknown as typeof dashboard.projects;
      const two = render(WorkspaceLevel, { workspace: 'default' });
      expect(two.container.querySelector('#workspace-level-edit')).not.toBeNull();
      expect(two.container.querySelector('#workspace-level-new')).not.toBeNull();
    });
  });

  describe('projects on a machine that isn’t connected (found trying it, ATM-1411)', () => {
    const remote = (id: string) => ({
      ...project(`${id}@box`, id),
      home: { machine: 'box', machineName: 'work-box', workspace: 'default', project: id },
    });
    afterEach(() => {
      machineLinks.states = {};
    });

    it('not the first run: the machine’s connection in a banner, a spinner while it connects, its projects dimmed placeholders', () => {
      dashboard.projects = [remote('x'), remote('y'), remote('z')] as unknown as typeof dashboard.projects;
      machineLinks.states = { box: { state: { kind: 'connecting' }, words: null, toldAt: 0 } };
      const { container } = render(WorkspaceLevel, { workspace: 'default' });
      expect(container.querySelector('#workspace-level-first')).toBeNull();
      const banner = container.querySelector('[data-absent="box"] .remote-status')!;
      expect(banner).toHaveTextContent('Connecting to work-box…');
      expect(banner.querySelector('.remote-status-spinner')).not.toBeNull();
      expect(container.querySelectorAll('#workspace-level-grid .workspace-level-card.project')).toHaveLength(0);
      const waiting = [...container.querySelectorAll('#workspace-level-grid .workspace-level-card.waiting')];
      expect(waiting.map((c) => c.getAttribute('data-project'))).toEqual(['x@box', 'y@box', 'z@box']);
      expect(waiting[0]).toHaveTextContent('Not available: connecting');
      expect(waiting[0].getAttribute('aria-disabled')).toBe('true');
      expect(waiting[0].tagName).toBe('DIV');
    });

    it('a placeholder should be no Tab stop and no card the keys move to (ATM-1429)', () => {
      dashboard.projects = [project('a', 'Alpha'), remote('x')] as unknown as typeof dashboard.projects;
      machineLinks.states = { box: { state: { kind: 'offline' }, words: null, toldAt: 0 } };
      const { container } = render(WorkspaceLevel, { workspace: 'default' });
      expect(container.querySelector('.workspace-level-card.waiting')!.hasAttribute('tabindex')).toBe(false);
    });

    it('waiting for approval: the approval page opened from the banner, the placeholders say so', async () => {
      dashboard.projects = [remote('x')] as unknown as typeof dashboard.projects;
      machineLinks.states = {
        box: {
          state: { kind: 'awaiting_approval', url: 'https://login.example/a' },
          words: 'Approve the connection to work-box',
          toldAt: 0,
        },
      };
      const { container } = render(WorkspaceLevel, { workspace: 'default' });
      expect(container.querySelector('.workspace-level-card.waiting')).toHaveTextContent('waiting for your approval');
      await fireEvent.click(container.querySelector('[data-absent="box"] .remote-approve')!);
      expect(openUrl).toHaveBeenCalledWith('https://login.example/a');
    });

    it('away: what happened and Retry now, which connects again', async () => {
      dashboard.projects = [remote('x')] as unknown as typeof dashboard.projects;
      machineLinks.states = { box: { state: { kind: 'offline' }, words: 'work-box offline', toldAt: 0 } };
      const retry = vi.spyOn(machineLinks, 'retry').mockResolvedValue();
      const { container } = render(WorkspaceLevel, { workspace: 'default' });
      const banner = container.querySelector('[data-absent="box"] .remote-status')!;
      expect(banner).toHaveTextContent('work-box offline');
      expect(banner.querySelector('.remote-status-kept')).toBeNull();
      expect(banner.id).toBe('');
      await fireEvent.click(banner.querySelector('.remote-retry')!);
      expect(retry).toHaveBeenCalledWith('box');
      retry.mockRestore();
    });

    it('once the machine connects, its projects’ cards, the line gone', async () => {
      dashboard.projects = [project('a', 'Alpha'), remote('x')] as unknown as typeof dashboard.projects;
      machineLinks.states = { box: { state: { kind: 'offline' }, words: null, toldAt: 0 } };
      const { container } = render(WorkspaceLevel, { workspace: 'default' });
      expect(container.querySelectorAll('#workspace-level-grid .workspace-level-card.project')).toHaveLength(1);
      machineLinks.states = { box: { state: { kind: 'connected' }, words: null, toldAt: 0 } };
      await waitFor(() =>
        expect(container.querySelectorAll('#workspace-level-grid .workspace-level-card.project')).toHaveLength(2),
      );
      expect(container.querySelector('[data-absent]')).toBeNull();
      expect(container.querySelector('.workspace-level-card.waiting')).toBeNull();
    });
  });

  it('Edit workspace opens the editor in place, Done closes it; Add a project opens it on its Add project', async () => {
    const { container } = render(WorkspaceLevel, { workspace: 'default' });
    await fireEvent.click(container.querySelector('#workspace-level-edit')!);
    await waitFor(() => expect(api.loadMembers).toHaveBeenCalled());
    expect(container.querySelector('#workspace-level-grid')).toBeNull();
    expect(container.querySelector('#workspace-level-edit')).toHaveTextContent('Done');
    await fireEvent.click(container.querySelector('#workspace-level-edit')!);
    expect(container.querySelector('#workspace-level-grid')).not.toBeNull();
    await fireEvent.click(container.querySelector('#workspace-level-add')!);
    expect(container.querySelector('#workspace-level-grid')).toBeNull();
  });
});
