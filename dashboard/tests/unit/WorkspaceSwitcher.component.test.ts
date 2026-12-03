import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { WorkspaceEntry } from '../../src/lib/load';
import { dashboard } from '../../src/lib/state.svelte';
import { MARK_STEP } from '../../src/lib/workspaces/switcher';
import WorkspaceSwitcher from '../../src/lib/workspaces/WorkspaceSwitcher.svelte';

// The sidebar's workspace switcher (ATM-843, docs/workspaces-sidebar-design.md §4): the workspaces the dashboard's,
// switching and the changes a fake's, recording what they were asked
const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', async (actual) => ({ ...(await actual()), navigate }));
const api = vi.hoisted(() => ({ editWorkspace: vi.fn(async () => ({ ok: true as const, body: {} })) }));
vi.mock('../../src/lib/api/workspace-changes', () => api);
const waiting = vi.hoisted(() => ({ counts: {} as Record<string, number> }));
vi.mock('../../src/lib/workspaces/switcher', async (actual) => ({
  ...(await actual()),
  waitingIn: vi.fn(async (id: string) => waiting.counts[id] ?? 0),
}));

const WORK: WorkspaceEntry = { id: 'work', projects: 4, name: 'Work', icon: '💼', color: 'blue' };
const HOME: WorkspaceEntry = { id: 'home', projects: 1, name: 'Home', color: 'green' };
/** The switcher, with room for `places` marks */
const show = (places = 8) => render(WorkspaceSwitcher, { width: places * MARK_STEP });
const marks = (c: HTMLElement) =>
  [...c.querySelectorAll<HTMLElement>('.sidebar-workspace[data-id]')].map((m) => m.dataset.id);

describe('WorkspaceSwitcher', () => {
  beforeEach(() => {
    dashboard.workspaces = [{ id: 'default', projects: 2 }, WORK, HOME];
    dashboard.workspace = 'work';
    dashboard.projects = [];
    waiting.counts = {};
    vi.spyOn(dashboard, 'openWorkspace').mockImplementation(() => {});
    vi.spyOn(dashboard, 'reloadWorkspaces').mockResolvedValue();
    navigate.mockClear();
    api.editWorkspace.mockClear();
  });
  afterEach(() => {
    vi.restoreAllMocks();
    dashboard.workspaces = [{ id: 'default', projects: 0 }];
    dashboard.workspace = 'default';
  });

  it('one mark per workspace in order, the current one filled, its name and project count under the row', () => {
    const { container } = show();
    expect(marks(container)).toEqual(['default', 'work', 'home']);
    expect(container.querySelector('.sidebar-workspace.current')).toHaveAttribute('data-id', 'work');
    expect(container.querySelector('.sidebar-workspace.current')).toHaveAttribute('aria-current', 'true');
    expect(container.querySelector('#sidebar-workspace-caption')).toHaveTextContent('Work · 4 projects');
    expect(container.querySelector('#sidebar-workspace-more')).toBeNull();
    expect(container.querySelector('#sidebar-workspace-new')).not.toBeNull();
  });

  it('a mark is its emoji, or its name’s initial on its color', () => {
    const { container } = show();
    const mark = (id: string) => container.querySelector(`.sidebar-workspace[data-id="${id}"] .workspace-mark`)!;
    expect(mark('work')).toHaveTextContent('💼');
    expect(mark('home')).toHaveTextContent('H');
    expect(mark('home')).toHaveAttribute('data-color', 'green');
    expect(mark('default')).toHaveTextContent('D');
  });

  it('with one workspace: it and +', () => {
    dashboard.workspaces = [{ id: 'default', projects: 1 }];
    dashboard.workspace = 'default';
    const { container } = show();
    expect(marks(container)).toEqual(['default']);
    expect(container.querySelector('#sidebar-workspace-caption')).toHaveTextContent('default · 1 project');
    expect(container.querySelector('#sidebar-workspace-new')).not.toBeNull();
  });

  it('those that don’t fit are in ⋯, the current one kept in the row; one chosen there switches', async () => {
    dashboard.workspaces = [...dashboard.workspaces, { id: 'lab', projects: 0 }];
    dashboard.workspace = 'home';
    // Four places: two marks, ⋯ and +
    const { container } = show(4);
    expect(marks(container)).toEqual(['default', 'home']);
    await fireEvent.pointerDown(container.querySelector('#sidebar-workspace-more')!);
    const menu = await waitFor(() => {
      const found = document.querySelector('#sidebar-workspace-more-menu');
      expect(found).not.toBeNull();
      return found!;
    });
    expect([...menu.querySelectorAll<HTMLElement>('.workspace-option')].map((o) => o.dataset.id)).toEqual([
      'work',
      'lab',
    ]);
    await fireEvent.click(menu.querySelector('.workspace-option')!);
    expect(dashboard.openWorkspace).toHaveBeenCalledWith('work');
  });

  it('a click switches to it; the current one does nothing; + opens the screen on a new workspace', async () => {
    const { container } = show();
    await fireEvent.click(container.querySelector('.sidebar-workspace[data-id="home"]')!);
    expect(dashboard.openWorkspace).toHaveBeenCalledWith('home');
    await fireEvent.click(container.querySelector('.sidebar-workspace[data-id="work"]')!);
    expect(dashboard.openWorkspace).toHaveBeenCalledTimes(1);
    // In the workspace shown, so the window stays there
    await fireEvent.click(container.querySelector('#sidebar-workspace-new')!);
    expect(navigate).toHaveBeenCalledWith('/w/work/workspaces?draft');
  });

  it('pointing at the row reads what waits on the user in the others; the current one’s is its projects’', async () => {
    waiting.counts = { home: 3 };
    dashboard.projects = [
      {
        id: 'a',
        name: 'A',
        path: '/a',
        missing: false,
        worktrees: [],
        logo: null,
        summary: { needs_you: { review: 1, blocked_on_user: 1 } },
      } as unknown as (typeof dashboard.projects)[number],
    ];
    const { container } = show();
    const mark = (id: string) => container.querySelector(`.sidebar-workspace[data-id="${id}"]`)!;
    expect(mark('work')).toHaveAttribute('title', 'Work: 2 waiting on you');
    expect(mark('home')).toHaveAttribute('title', 'Home');
    await fireEvent.pointerEnter(container.querySelector('.sidebar-workspace-row')!);
    await waitFor(() => expect(mark('home')).toHaveAttribute('title', 'Home: 3 waiting on you'));
    expect(mark('default')).toHaveAttribute('title', 'default');
    expect(mark('home').querySelector('.sidebar-workspace-dot')).not.toBeNull();
  });

  /** Right-click workspace `id`'s mark: the menu's items */
  async function rightClick(container: HTMLElement, id: string) {
    await fireEvent.contextMenu(container.querySelector(`.sidebar-workspace[data-id="${id}"]`)!);
    return await waitFor(() => {
      const items = [...document.querySelectorAll<HTMLElement>('#sidebar-workspace-menu .workspace-option')];
      expect(items.length).toBeGreaterThan(0);
      return items;
    });
  }
  const labels = (items: HTMLElement[]) =>
    items.map((i) => `${i.textContent}${i.hasAttribute('data-disabled') ? ' (off)' : ''}`);

  it('right-click: Edit, Move left / right (off at the ends), Delete; default has no Delete', async () => {
    const { container } = show();
    expect(labels(await rightClick(container, 'home'))).toEqual([
      'Edit workspace…',
      'Move left',
      'Move right (off)',
      'Delete workspace…',
    ]);
    await fireEvent.keyDown(document.activeElement!, { key: 'Escape' });
    await waitFor(() => expect(document.querySelector('#sidebar-workspace-menu')).toBeNull());
    expect(labels(await rightClick(container, 'default'))).toEqual([
      'Edit workspace…',
      'Move left (off)',
      'Move right',
    ]);
  });

  it('right-click’s items: the screen on it, a move a place along, the screen asking to delete it', async () => {
    const { container } = show();
    const choose = async (id: string, item: string) => {
      const items = await rightClick(container, id);
      await fireEvent.click(items.find((i) => i.dataset.item === item)!);
    };
    await choose('home', 'edit');
    expect(navigate).toHaveBeenLastCalledWith('/w/work/workspaces?w=home');
    await choose('home', 'left');
    await waitFor(() => expect(api.editWorkspace).toHaveBeenCalledWith('home', { order: { before: 'work' } }));
    expect(dashboard.reloadWorkspaces).toHaveBeenCalled();
    await choose('work', 'delete');
    expect(navigate).toHaveBeenLastCalledWith('/w/work/workspaces?w=work&delete');
  });

  it('a move refused says why', async () => {
    api.editWorkspace.mockResolvedValueOnce({ ok: false, message: 'locked' } as never);
    const { container } = show();
    const items = await rightClick(container, 'work');
    await fireEvent.click(items.find((i) => i.dataset.item === 'right')!);
    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('locked'));
  });
});
