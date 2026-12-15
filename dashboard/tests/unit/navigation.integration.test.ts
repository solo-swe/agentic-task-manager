import { describe, expect, it, onTestFinished, vi } from 'vitest';
import type { EntryState } from '../../src/lib/navigation';

// ATM-694 (docs/tabs-and-navigation-design.md §4.1, §4.3): in the app each title-bar tab has its own history; the
// page's own stays one entry deep. Navigation (lib/navigation.ts), the app's tabs (app-tabs.svelte.ts), their actions
// (tab-actions.ts) and frozen tabs (frozen.ts) together, on a real page's history. Navigation's own unit tests, on a
// fake tab history: navigation.test.ts

/** Navigation's module state is its own: a fresh copy per test */
async function fresh() {
  vi.resetModules();
  return import('../../src/lib/navigation');
}

/** An element with an ID, faked: where it is scrolled */
const scrolled = (id: string, top = 0, left = 0) => ({ id, scrollTop: top, scrollLeft: left });
type ScrollElement = ReturnType<typeof scrolled>;

/** The page, faked: the elements with an ID it holds, as the scroll memo asks for them */
function page(...elements: ScrollElement[]) {
  vi.stubGlobal('document', {
    querySelectorAll: (selector: string) => (selector === '[id]' ? elements : []),
    getElementById: (id: string) => elements.find((el) => el.id === id) ?? null,
  });
}

describe('a tab’s own history (the app)', () => {
  /** The app: a fresh navigation module, the tabs as its history, a router whose entry is the last one it was sent */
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
        // As the app's router: the location moves there, its one entry replaced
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

  // ATM-890: a frozen tab's steps out of it are another tab's; changes in place, and a replace, stay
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
    // In place: a filter
    nav.navigate('/projects/abc/kanban?sprint=Next');
    expect(tabs.tabs).toHaveLength(1);
    // Out: a review, in a new tab, shown; the frozen tab where it was
    nav.navigate('/projects/abc/reviews/CR-7');
    expect(tabs.tabs).toHaveLength(2);
    expect(tabs.active).not.toBe(board);
    expect(shown()).toBe('/projects/abc/reviews/CR-7');
    expect(tabs.tabs.find((t) => t.id === board)!.address).toBe('/projects/abc/kanban?sprint=Next');
    // Not offered: a replace, a fresh step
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
    // The review page's back button knows where it was reached from
    expect(nav.backEntry()).toEqual({ address: '/projects/abc/kanban?task=T-1', steps: 1 });
    expect(nav.back()).toBe(true);
    expect(shown()).toBe('/projects/abc/kanban?task=T-1');
    expect(nav.back()).toBe(true);
    expect(shown()).toBe('/projects/abc/kanban');
    expect([nav.canGo(-1), nav.back()]).toEqual([false, false]);
    expect(nav.forward()).toBe(true);
    expect(shown()).toBe('/projects/abc/kanban?task=T-1');
    // A step from the middle drops what was ahead, as a browser's does
    nav.navigate('/projects/abc/list');
    expect(addresses(tabs)).toEqual([
      ['/projects/abc/kanban', '/projects/abc/kanban?task=T-1', '/projects/abc/list'],
      2,
    ]);
    expect(nav.canGo(1)).toBe(false);
  });

  // ATM-696: closing what is open over a page never leaves that page twice in the tab's history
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
    // Back from there: the page before, not the board again
    nav.back();
    expect(shown()).toBe('/projects/abc/list');
  });

  it('closing what was opened on its own (a link, a new tab) replaces its entry with the page', async () => {
    const { nav, tabs, shown } = await app('/projects/abc/kanban?task=T-1');
    nav.closeTo('/projects/abc/kanban');
    expect(shown()).toBe('/projects/abc/kanban');
    expect(addresses(tabs)).toEqual([['/projects/abc/kanban'], 0]);
    // Opened from another page: that page isn't the one under it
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
    expect(nav.canGo(-1)).toBe(false); // a new tab's Back is disabled until it moves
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
    // The elements not scrolled aren't kept
    expect(nav.scrollOf()).toEqual({ 'kanban-board': { top: 120, left: 30 } });
    nav.navigate('/projects/abc/list');
    board.scrollTop = 0;
    board.scrollLeft = 0;
    nav.back();
    expect([board.scrollTop, board.scrollLeft]).toEqual([120, 30]);
    // Left for another tab and back
    board.scrollTop = 64;
    actions.open('/board');
    board.scrollTop = 0;
    actions.step(-1);
    expect(board.scrollTop).toBe(64);
  });
});
