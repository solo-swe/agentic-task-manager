import { describe, expect, it, onTestFinished, vi } from 'vitest';
import type { EntryState } from '../../src/lib/navigation';

async function fresh() {
  vi.resetModules();
  return import('../../src/lib/navigation');
}

const scrolled = (id: string, top = 0, left = 0) => ({ id, scrollTop: top, scrollLeft: left });
type ScrollElement = ReturnType<typeof scrolled>;

function page(...elements: ScrollElement[]) {
  vi.stubGlobal('document', {
    querySelectorAll: (selector: string) => (selector === '[id]' ? elements : []),
    getElementById: (id: string) => elements.find((el) => el.id === id) ?? null,
  });
}

describe('a tab’s own history (the app)', () => {
  async function app(start = '/projects/abc/kanban') {
    const nav = await fresh();
    const { AppTabs } = await import('../../src/lib/app-tabs.svelte');
    const { tabActions } = await import('../../src/lib/tab-actions');
    const tabs = new AppTabs();
    tabs.start(start);
    let state: EntryState = {};
    let shown = start;
    const went: [string, boolean][] = [];
    nav.useRouter({
      go: (address, { replace, state: next }) => {
        went.push([address, replace]);
        shown = address;
        state = next;
        history.replaceState(null, '', address);
        nav.arrived();
      },
      state: () => state,
      back: () => {
        throw new Error('the page’s own history is never walked in the app');
      },
    });
    history.replaceState(null, '', start);
    nav.useTabHistory(tabs);
    const actions = tabActions(tabs, {
      go: () => nav.showTab(),
      leave: nav.rememberScroll,
      closeWindow: () => {},
      openWindow: async () => true,
    });
    return { nav, tabs, actions, went, shown: () => shown };
  }

  const addresses = (tabs: { current?: { history: { entries: { address: string }[]; at: number } } }) => {
    const h = tabs.current!.history;
    return [h.entries.map((e) => e.address), h.at];
  };

  it('a step a taker takes (a frozen tab) goes elsewhere; a replace and a fresh step are never offered', async () => {
    const { nav, tabs, actions, shown } = await app();
    const offered: [string, string][] = [];
    const { leavesFrozen } = await import('../../src/lib/frozen');
    nav.useElsewhere((address, from) => {
      offered.push([address, from]);
      if (!tabs.current?.frozen || !leavesFrozen(from, address)) return false;
      actions.open(address);
      return true;
    });
    tabs.freeze(tabs.active, true);
    const board = tabs.active;
    nav.navigate('/projects/abc/kanban?sprint=Next');
    expect(tabs.tabs).toHaveLength(1);
    nav.navigate('/projects/abc/reviews/CR-7');
    expect(tabs.tabs).toHaveLength(2);
    expect(tabs.active).not.toBe(board);
    expect(shown()).toBe('/projects/abc/reviews/CR-7');
    expect(tabs.tabs.find((t) => t.id === board)!.address).toBe('/projects/abc/kanban?sprint=Next');
    offered.length = 0;
    nav.navigate('/projects/abc/reviews/CR-7/diffs', { replace: true });
    nav.navigate('/projects/abc/list', { fresh: true });
    expect(offered).toEqual([]);
    nav.useElsewhere(null);
  });

  it('a step adds to the active tab’s history; Back and Forward walk it; the page’s own entry is always replaced', async () => {
    const { nav, tabs, went, shown } = await app();
    expect(nav.canGo(-1)).toBe(false);
    nav.navigate('/projects/abc/kanban?task=T-1');
    nav.navigate('/projects/abc/reviews/CR-7');
    expect(addresses(tabs)).toEqual([
      ['/projects/abc/kanban', '/projects/abc/kanban?task=T-1', '/projects/abc/reviews/CR-7'],
      2,
    ]);
    expect(went.every(([, replace]) => replace)).toBe(true);
    expect(nav.backEntry()).toEqual({ address: '/projects/abc/kanban?task=T-1', steps: 1 });
    expect(nav.back()).toBe(true);
    expect(shown()).toBe('/projects/abc/kanban?task=T-1');
    expect(nav.back()).toBe(true);
    expect(shown()).toBe('/projects/abc/kanban');
    expect([nav.canGo(-1), nav.back()]).toEqual([false, false]);
    expect(nav.forward()).toBe(true);
    expect(shown()).toBe('/projects/abc/kanban?task=T-1');
    nav.navigate('/projects/abc/list');
    expect(addresses(tabs)).toEqual([
      ['/projects/abc/kanban', '/projects/abc/kanban?task=T-1', '/projects/abc/list'],
      2,
    ]);
    expect(nav.canGo(1)).toBe(false);
  });

  it('closing what was opened over the page under it goes Back to it; another task’s details in place too', async () => {
    const { nav, tabs, shown } = await app('/projects/abc/list');
    nav.navigate('/projects/abc/kanban');
    nav.navigate('/projects/abc/kanban?task=T-1');
    nav.navigate('/projects/abc/kanban?task=T-2', { replace: true });
    nav.closeTo('/projects/abc/kanban');
    expect(shown()).toBe('/projects/abc/kanban');
    expect(addresses(tabs)).toEqual([
      ['/projects/abc/list', '/projects/abc/kanban', '/projects/abc/kanban?task=T-2'],
      1,
    ]);
    nav.back();
    expect(shown()).toBe('/projects/abc/list');
  });

  it('closing what was opened on its own (a link, a new tab) replaces its entry with the page', async () => {
    const { nav, tabs, shown } = await app('/projects/abc/kanban?task=T-1');
    nav.closeTo('/projects/abc/kanban');
    expect(shown()).toBe('/projects/abc/kanban');
    expect(addresses(tabs)).toEqual([['/projects/abc/kanban'], 0]);
    nav.navigate('/projects/abc/list?task=T-2');
    nav.closeTo('/projects/abc/list');
    expect(addresses(tabs)).toEqual([['/projects/abc/kanban', '/projects/abc/list'], 1]);
  });

  it('a replace changes the current entry only', async () => {
    const { nav, tabs } = await app();
    nav.navigate('/projects/abc/list');
    nav.navigate('/projects/abc/list?sprint=S1', { replace: true });
    expect(addresses(tabs)).toEqual([['/projects/abc/kanban', '/projects/abc/list?sprint=S1'], 1]);
  });

  it('switching tabs adds nothing to either history; each shows as it was left', async () => {
    const { nav, tabs, actions, shown } = await app();
    nav.navigate('/projects/abc/reviews/CR-7');
    const first = tabs.active;
    actions.open('/board');
    expect(shown()).toBe('/board');
    expect(nav.canGo(-1)).toBe(false);
    nav.navigate('/board?task=T-2');
    actions.select(first);
    expect(shown()).toBe('/projects/abc/reviews/CR-7');
    expect(addresses(tabs)).toEqual([['/projects/abc/kanban', '/projects/abc/reviews/CR-7'], 1]);
    nav.back();
    expect(shown()).toBe('/projects/abc/kanban');
    actions.step(1);
    expect(shown()).toBe('/board?task=T-2');
    expect(addresses(tabs)).toEqual([['/board', '/board?task=T-2'], 1]);
  });

  it('each entry keeps the scroll of its page, restored on Back and on a switch back to its tab', async () => {
    const { nav, actions } = await app();
    onTestFinished(() => void vi.unstubAllGlobals());
    const board = scrolled('kanban-board');
    page(board, scrolled('header'));
    board.scrollTop = 120;
    board.scrollLeft = 30;
    expect(nav.scrollOf()).toEqual({ 'kanban-board': { top: 120, left: 30 } });
    nav.navigate('/projects/abc/list');
    board.scrollTop = 0;
    board.scrollLeft = 0;
    nav.back();
    expect([board.scrollTop, board.scrollLeft]).toEqual([120, 30]);
    board.scrollTop = 64;
    actions.open('/board');
    board.scrollTop = 0;
    actions.step(-1);
    expect(board.scrollTop).toBe(64);
  });
});
