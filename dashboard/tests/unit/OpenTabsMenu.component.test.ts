import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { appTabs } from '../../src/lib/app-tabs.svelte';
import OpenTabsMenu from '../../src/lib/shell/zoom/OpenTabsMenu.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

const actions = vi.hoisted(() => ({ select: vi.fn(), close: vi.fn() }));
vi.mock('../../src/lib/tab-actions', async (actual) => ({
  ...(await actual()),
  tabActions: () => actions,
}));

const ADDRESSES = ['/projects/fixture/kanban', '/projects/fixture/tasks/T-001', '/settings/keys'];

const menu = () =>
  waitFor(() => {
    const shown = document.querySelector<HTMLElement>('#open-tabs-menu');
    if (!shown) throw new Error('The menu is not open');
    return shown;
  });
const rows = (shown: HTMLElement) => [...shown.querySelectorAll<HTMLElement>('.open-tab')];

describe('OpenTabsMenu (ATM-1423)', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
    actions.select.mockClear();
    actions.close.mockClear();
    appTabs.start(ADDRESSES[1], { addresses: ADDRESSES, active: 1 }, {});
  });
  afterEach(() => {
    dashboard.openTabsOpen = false;
  });

  it('the open tabs, as the sidebar’s Open section names them, the one shown marked; the pinned left out', async () => {
    appTabs.pin('/projects/fixture/reviews/CR-2');
    const { container } = render(OpenTabsMenu);
    const button = container.querySelector<HTMLElement>('#open-tabs')!;
    expect(button).toHaveTextContent('3');
    await fireEvent.keyDown(button, { key: 'Enter' });
    const shown = await menu();
    expect(rows(shown).map((r) => r.querySelector('.open-tab-title')?.textContent)).toEqual([
      'fixture - Tasks',
      'T-001',
      'Settings',
    ]);
    expect(rows(shown).map((r) => r.classList.contains('current'))).toEqual([false, true, false]);
  });

  it('a click shows its tab; × closes it, showing nothing else', async () => {
    const ids = appTabs.shown.map((t) => t.id);
    render(OpenTabsMenu);
    dashboard.openTabsOpen = true;
    const shown = await menu();
    await fireEvent.click(rows(shown)[2]);
    expect(actions.select).toHaveBeenCalledWith(ids[2]);
    dashboard.openTabsOpen = true;
    const again = await menu();
    await fireEvent.click(rows(again)[0].querySelector('.open-tab-close')!);
    expect(actions.close).toHaveBeenCalledWith(ids[0]);
    expect(actions.select).toHaveBeenCalledTimes(1);
  });

  it('opened from outside, as View ▸ Show Sidebar does under the zoom shell; no button with every tab pinned', async () => {
    render(OpenTabsMenu);
    dashboard.openTabsOpen = true;
    expect(await menu()).not.toBeNull();
    appTabs.start(ADDRESSES[0], { addresses: [ADDRESSES[0]], active: 0 }, {});
    appTabs.place(appTabs.tabs[0].id, true);
    const { container } = render(OpenTabsMenu);
    expect(container.querySelector('#open-tabs')).toBeNull();
  });
});
