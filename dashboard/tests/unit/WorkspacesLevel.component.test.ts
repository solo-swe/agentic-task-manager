import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import WorkspacesLevel from '../../src/lib/shell/zoom/WorkspacesLevel.svelte';
import { dashboard } from '../../src/lib/state.svelte';

const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', async (actual) => ({ ...(await actual()), navigate }));
vi.mock('../../src/lib/api/workspace-changes', () => ({
  loadMembers: vi.fn(async () => []),
  createWorkspace: vi.fn(),
  addKnownProject: vi.fn(),
}));

describe('WorkspacesLevel (found trying the zoom shell, ATM-1411)', () => {
  beforeEach(() => {
    Element.prototype.scrollIntoView = vi.fn();
    navigate.mockClear();
    dashboard.workspace = 'default';
    dashboard.workspaces = [
      { id: 'default', projects: 2, name: 'Solo SWE' },
      { id: 'home', projects: 1, name: 'Home' },
    ];
  });
  afterEach(() => {
    dashboard.workspaces = [{ id: 'default', projects: 0 }];
  });

  it('a card per workspace, its projects counted and the active one marked; no editor, no projects', () => {
    const { container } = render(WorkspacesLevel, { draft: false });
    const cards = [...container.querySelectorAll('.workspaces-level-card')];
    expect(cards.map((c) => c.getAttribute('data-id'))).toEqual(['default', 'home']);
    expect(cards[0].querySelector('.workspaces-level-card-name')).toHaveTextContent('Solo SWE');
    expect(cards[0].querySelector('.workspaces-level-card-line')).toHaveTextContent('2 projectsactive');
    expect(cards[1].querySelector('.workspaces-level-card-line')).toHaveTextContent('1 project');
    expect(cards[1].querySelector('.workspaces-level-active')).toBeNull();
    expect(container.querySelector('.workspace-editor, #workspaces-page')).toBeNull();
  });

  it('arriving, the active workspace’s card should have the focus (ATM-1429)', () => {
    dashboard.workspace = 'home';
    const { container } = render(WorkspacesLevel, { draft: false });
    expect(document.activeElement).toBe(container.querySelector('.workspaces-level-card[data-id="home"]'));
  });

  it('a card zooms into its workspace’s level, where it is edited', async () => {
    const { container } = render(WorkspacesLevel, { draft: false });
    await fireEvent.click(container.querySelector('.workspaces-level-card[data-id="home"]')!);
    expect(navigate).toHaveBeenLastCalledWith('/w/home/projects');
  });

  it('New workspace opens the new workspace’s form here, in the cards’ place', async () => {
    const { container, rerender } = render(WorkspacesLevel, { draft: false });
    await fireEvent.click(container.querySelector('#workspaces-level-new')!);
    expect(navigate).toHaveBeenLastCalledWith('/workspaces?draft');
    await rerender({ draft: true });
    expect(container.querySelector('#workspaces-level-grid')).toBeNull();
    expect(container.querySelector('#workspaces-level-new')).toBeDisabled();
  });
});
