import { describe, expect, it, vi } from 'vitest';
import type { AppTab } from '../../src/lib/app-tabs.svelte';
import { namesSettings, namesWorkspaces } from '../../src/lib/address';
import { openPage, type PageOpener } from '../../src/lib/page-tabs';

// Settings' and Help's one tab (lib/page-tabs.ts, ATM-964, docs/settings-page-design.md §3): the app's tabs, its tab
// actions and the navigation stand-ins, recording what they were asked
vi.mock('../../src/lib/api/http', () => ({ inApp: false }));
vi.mock('../../src/lib/app-tabs.svelte', () => ({
  appTabs: { shown: [], active: '' },
  isRow: (t: AppTab) => !!t.home,
}));
vi.mock('../../src/lib/navigation', () => ({ navigate: vi.fn() }));
vi.mock('../../src/lib/tab-actions', () => ({ tabActions: () => ({ open: vi.fn(), select: vi.fn() }) }));

const tab = (id: string, address: string, home?: string): AppTab =>
  ({ id, address, home, history: { entries: [], at: 0 } }) as AppTab;

function opener(app: boolean, shown: AppTab[], active = 't1') {
  const did: string[] = [];
  const via: PageOpener = {
    app,
    tabs: { shown, active },
    actions: { open: (a) => void did.push(`open ${a}`), select: (id) => void did.push(`select ${id}`) },
    go: (a) => void did.push(`go ${a}`),
  };
  return { via, did };
}

describe('openPage', () => {
  it('in the browser, goes to the page', () => {
    const { via, did } = opener(false, [tab('t1', '/settings')]);
    openPage('/settings/view', namesSettings, via);
    expect(did).toEqual(['go /settings/view']);
  });

  it('in the app, with no such tab, opens one', () => {
    const { via, did } = opener(true, [tab('t1', '/projects/a'), tab('t2', '/help')]);
    openPage('/settings', namesSettings, via);
    expect(did).toEqual(['open /settings']);
  });

  it('in the app, shows the tab already on the page, and moves it to the section asked for', () => {
    const { via, did } = opener(true, [tab('t1', '/projects/a'), tab('t2', '/settings/tabs')]);
    openPage('/settings/tabs', namesSettings, via);
    expect(did).toEqual(['select t2']);
    const again = opener(true, [tab('t1', '/projects/a'), tab('t2', '/settings/tabs')], 't2');
    openPage('/settings/about', namesSettings, again.via);
    expect(again.did).toEqual(['go /settings/about']);
  });

  it('the Workspaces screen too: its tab shown, at the place asked for, never a second one (ATM-964)', () => {
    const { via, did } = opener(true, [tab('t1', '/projects/a'), tab('t2', '/workspaces?w=default')]);
    openPage('/workspaces?draft', namesWorkspaces, via);
    expect(did).toEqual(['select t2', 'go /workspaces?draft']);
    const none = opener(true, [tab('t1', '/projects/a')]);
    openPage('/workspaces?w=default', namesWorkspaces, none.via);
    expect(none.did).toEqual(['open /workspaces?w=default']);
  });

  it('a Projects row is never the page’s tab', () => {
    const { via, did } = opener(true, [tab('r1', '/settings', 'p1')]);
    openPage('/settings', namesSettings, via);
    expect(did).toEqual(['open /settings']);
  });

  it('by default, the app’s own tabs and the page’s navigation', () => {
    expect(() => openPage('/settings', namesSettings)).not.toThrow();
  });
});
