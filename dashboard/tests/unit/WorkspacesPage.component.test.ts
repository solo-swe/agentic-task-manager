import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { WorkspaceMember } from '../../src/lib/api/workspace-changes';
import { dashboard } from '../../src/lib/state.svelte';
import WorkspacesPage from '../../src/lib/workspaces/WorkspacesPage.svelte';

// The Workspaces screen (ATM-844, docs/workspaces-sidebar-design.md §5.1): its address the page's, its changes and its
// members' reads a fake's, recording what it was asked
const navigate = vi.hoisted(() => vi.fn((to: string) => history.pushState(null, '', to)));
vi.mock('../../src/lib/navigation', async (actual) => ({ ...(await actual()), navigate }));
const api = vi.hoisted(() => ({
  members: {} as Record<string, WorkspaceMember[]>,
  loadMembers: vi.fn(async (id: string) => api.members[id] ?? []),
  createWorkspace: vi.fn(async () => ({ ok: true as const, body: {} })),
  editWorkspace: vi.fn(async () => ({ ok: true as const, body: {} })),
  deleteWorkspace: vi.fn(async () => ({ ok: true as const, body: {} })),
  addKnownProject: vi.fn(async () => ({ ok: true as const, body: {} })),
  removeProject: vi.fn(async () => ({ ok: true as const, body: {} })),
  pruneWorkspace: vi.fn(async () => ({ ok: false as const, message: 'the app’s' })),
}));
vi.mock('../../src/lib/api/workspace-changes', () => api);

const member = (id: string, name: string, missing = false): WorkspaceMember => ({
  id,
  name,
  path: `/p/${id}`,
  missing,
});
/** The screen at the page's address */
const show = () => render(WorkspacesPage, { address: location.pathname + location.search });

describe('WorkspacesPage', () => {
  beforeEach(() => {
    dashboard.workspaces = [
      { id: 'default', projects: 2 },
      { id: 'work', projects: 2, name: 'Work', icon: '💼', color: 'blue' },
    ];
    dashboard.workspace = 'default';
    api.members = {
      default: [member('a', 'Alpha'), member('b', 'Beta')],
      work: [member('a', 'Alpha'), member('g', 'Gone', true)],
    };
    vi.spyOn(dashboard, 'reloadWorkspaces').mockResolvedValue();
    for (const fn of Object.values(api)) if (typeof fn === 'function') (fn as ReturnType<typeof vi.fn>).mockClear();
    navigate.mockClear();
    history.replaceState(null, '', '/workspaces?w=work');
  });
  afterEach(() => {
    vi.restoreAllMocks();
    history.replaceState(null, '', '/');
    dashboard.workspaces = [{ id: 'default', projects: 0 }];
    dashboard.workspace = 'default';
  });

  const rows = (c: HTMLElement) => [...c.querySelectorAll<HTMLElement>('#workspaces-list .workspace-row')];

  it('lists every workspace by its mark and name, the shown one marked active, the selected one open', async () => {
    const { container } = show();
    expect(rows(container).map((r) => r.querySelector('.workspace-row-name')?.textContent)).toEqual([
      'default',
      'Work',
    ]);
    expect(rows(container)[0]).toHaveTextContent('active');
    expect(rows(container)[1]).toHaveAttribute('aria-current', 'true');
    expect(container.querySelector('#workspace-editor')).toHaveAttribute('data-id', 'work');
    expect(container.querySelector('#workspace-make-active')).toBeEnabled();
    // Its projects, a missing one marked; the webapp has no folder to add from, and prunes through the app
    await waitFor(() => expect(container.querySelectorAll('#workspace-projects li')).toHaveLength(2));
    expect(container.querySelector('#workspace-projects li.missing')).toHaveTextContent('missing');
    expect(container.querySelector('#workspace-prune')).toBeDisabled();
    expect(container.textContent).not.toMatch(/folder…/i);
    await fireEvent.click(rows(container)[0]);
    expect(navigate).toHaveBeenLastCalledWith('/workspaces?w=default', { replace: true });
  });

  it('the shown workspace can’t be made active again, nor default deleted', async () => {
    history.replaceState(null, '', '/workspaces');
    const { container } = show();
    expect(container.querySelector('#workspace-editor')).toHaveAttribute('data-id', 'default');
    expect(container.querySelector('#workspace-make-active')).toBeDisabled();
    expect(container.querySelector('#workspace-delete')).toBeNull();
  });

  it('Make active shows it in this window, the screen staying on it', async () => {
    const { container } = show();
    await fireEvent.click(container.querySelector('#workspace-make-active')!);
    expect(navigate).toHaveBeenLastCalledWith('/w/work/workspaces?w=work');
  });

  it('changes its look as each field changes', async () => {
    const { container } = show();
    const nameBox = container.querySelector<HTMLInputElement>('#workspace-name')!;
    await fireEvent.input(nameBox, { target: { value: ' Office ' } });
    await fireEvent.change(nameBox);
    const color = container.querySelector<HTMLSelectElement>('#workspace-color')!;
    color.value = '';
    await fireEvent.change(color);
    expect(api.editWorkspace.mock.calls).toEqual([
      ['work', { name: 'Office' }],
      ['work', { color: '' }],
    ]);
  });

  it('removes a project after asking, saying its folder and tasks stay', async () => {
    const { container } = show();
    await waitFor(() => expect(container.querySelectorAll('#workspace-projects li')).toHaveLength(2));
    await fireEvent.click(screen.getByRole('button', { name: 'Remove Alpha from Work' }));
    expect(api.removeProject).not.toHaveBeenCalled();
    expect(document.querySelector('#workspace-remove-panel')).toHaveTextContent(
      'Alpha leaves Work only. Its folder and its tasks stay',
    );
    await fireEvent.click(document.querySelector('#workspace-remove-confirm')!);
    expect(api.removeProject).toHaveBeenCalledWith('work', 'a');
  });

  it('deletes the workspace after asking, saying how many projects it lists', async () => {
    const { container } = show();
    await waitFor(() => expect(container.querySelectorAll('#workspace-projects li')).toHaveLength(2));
    await fireEvent.click(container.querySelector('#workspace-delete')!);
    expect(document.querySelector('#workspace-delete-panel')).toHaveTextContent('It lists 2 projects. They stay');
    await fireEvent.click(document.querySelector('#workspace-delete-confirm')!);
    await waitFor(() => expect(api.deleteWorkspace).toHaveBeenCalledWith('work'));
    // Not the one shown: the screen goes on, on the one shown
    await waitFor(() => expect(navigate).toHaveBeenLastCalledWith('/workspaces?w=default', { replace: true }));
  });

  it('adds a project atm knows from another workspace; not one it has, nor a missing one', async () => {
    history.replaceState(null, '', '/workspaces?w=work&add');
    const { container } = show();
    await waitFor(() => expect(container.querySelectorAll('.workspace-known-project')).toHaveLength(1));
    const offered = container.querySelector<HTMLElement>('.workspace-known-project')!;
    expect(offered).toHaveTextContent('Beta');
    await fireEvent.click(offered);
    expect(api.addKnownProject).toHaveBeenCalledWith('work', 'default', 'b');
  });

  it('moves a workspace with Alt and the arrows', async () => {
    const { container } = show();
    await fireEvent.keyDown(rows(container)[1], { key: 'ArrowUp', altKey: true });
    expect(api.editWorkspace).toHaveBeenCalledWith('work', { order: { before: 'default' } });
    await fireEvent.keyDown(rows(container)[0], { key: 'ArrowUp', altKey: true });
    expect(api.editWorkspace).toHaveBeenCalledTimes(1);
  });

  it('a workspace that isn’t there says so', () => {
    history.replaceState(null, '', '/workspaces?w=nope');
    const { container } = show();
    expect(container.querySelector('#workspaces-none')).toHaveTextContent('There is no workspace nope.');
  });
});

describe('WorkspacesPage: a new workspace', () => {
  beforeEach(() => {
    dashboard.workspaces = [
      { id: 'default', projects: 1 },
      { id: 'work', projects: 0, name: 'Work', color: 'green' },
    ];
    dashboard.workspace = 'default';
    api.members = { default: [member('a', 'Alpha')], work: [] };
    vi.spyOn(dashboard, 'reloadWorkspaces').mockResolvedValue();
    api.createWorkspace.mockClear();
    api.addKnownProject.mockClear();
    navigate.mockClear();
    history.replaceState(null, '', '/workspaces?draft');
  });
  afterEach(() => {
    vi.restoreAllMocks();
    history.replaceState(null, '', '/');
  });

  it('is unsaved, its name focused and required, its color the first unused', async () => {
    const { container } = show();
    expect(container.querySelector('#workspace-draft-row')).toHaveTextContent('New workspace');
    expect(document.activeElement).toBe(container.querySelector('#workspace-draft-name'));
    expect(container.querySelector('#workspace-draft-create')).toBeDisabled();
    expect(container.querySelector<HTMLSelectElement>('#workspace-draft-color')!.value).toBe('blue');
    expect(container.querySelector('#workspaces-new')).toBeDisabled();
  });

  it('a name taken already is refused, saying so', async () => {
    const { container } = show();
    await fireEvent.input(container.querySelector('#workspace-draft-name')!, { target: { value: 'work' } });
    expect(container.querySelector('#workspace-draft-problem')).toHaveTextContent(
      'There is a workspace called work already.',
    );
    expect(container.querySelector('#workspace-draft-create')).toBeDisabled();
  });

  it('Create makes it with its look and the projects picked, then shows it in this window', async () => {
    const { container } = show();
    await fireEvent.input(container.querySelector('#workspace-draft-name')!, { target: { value: 'Side projects' } });
    await fireEvent.input(container.querySelector('#workspace-draft-icon')!, { target: { value: '🧪' } });
    await waitFor(() => expect(container.querySelectorAll('.workspace-pick input')).toHaveLength(1));
    await fireEvent.click(container.querySelector('.workspace-pick input')!);
    await fireEvent.click(container.querySelector('#workspace-draft-create')!);
    await waitFor(() => expect(navigate).toHaveBeenLastCalledWith('/w/side-projects/workspaces?w=side-projects'));
    expect(api.createWorkspace).toHaveBeenCalledWith('side-projects', {
      name: 'Side projects',
      color: 'blue',
      icon: '🧪',
    });
    expect(api.addKnownProject).toHaveBeenCalledWith('side-projects', 'default', 'a');
  });

  it('Cancel drops it, nothing written', async () => {
    const { container } = show();
    await fireEvent.input(container.querySelector('#workspace-draft-name')!, { target: { value: 'Home' } });
    await fireEvent.click(container.querySelector('#workspace-draft-cancel')!);
    expect(navigate).toHaveBeenLastCalledWith('/workspaces?w=default', { replace: true });
    expect(api.createWorkspace).not.toHaveBeenCalled();
  });
});
