import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from 'vitest';
import {
  backEntry,
  currentAddress,
  entryState,
  navigate,
  originOf,
  restoreScroll,
  scrollOf,
  type EntryState,
  type HistoryEntry,
  type Router,
  type TabHistory,
} from '../../src/lib/navigation';

// Moving between addresses (lib/navigation.ts, T-429): through the router the layout hands in, else the browser's
// history (the fake page of node-browser.ts); the address written last is the current one until the router arrives.
// In the app, through a tab's own history it is handed (a fake here; the app's tabs with it:
// navigation.integration.test.ts)

/** A router that records where it was sent and keeps its own entry state */
function fakeRouter(state: EntryState = {}) {
  const went: [string, { replace: boolean; state: EntryState }][] = [];
  const backs: number[] = [];
  const router: Router = {
    go: (address, options) => void went.push([address, options]),
    state: () => state,
    back: (steps) => void backs.push(steps),
  };
  return { router, went, backs };
}

/** Navigation's module state is its own: a fresh copy per test */
async function fresh() {
  vi.resetModules();
  return import('../../src/lib/navigation');
}

beforeEach(() => history.replaceState(null, '', '/'));
afterEach(() => history.replaceState(null, '', '/'));

describe('without a router (the browser’s history)', () => {
  it('pushes a new entry with its state, or replaces this one; the address is the location’s at once', () => {
    const before = history.length;
    navigate('/projects/abc/list?task=T-1', { state: { atmDocument: true } });
    expect([location.pathname + location.search, history.length]).toEqual(['/projects/abc/list?task=T-1', before + 1]);
    expect(history.state).toEqual({ atmFrom: '/', atmPrev: '/', atmDocument: true });
    expect(currentAddress()).toBe('/projects/abc/list?task=T-1');
    navigate('/board', { replace: true });
    expect([location.pathname, history.length]).toEqual(['/board', before + 1]);
    // Replaced, the entry keeps where it was reached from and the entry before it, and nothing else of its state
    expect(entryState()).toEqual({ atmFrom: '/', atmPrev: '/' });
  });

  it('going to the address shown adds no entry; replacing it still writes it', () => {
    navigate('/board');
    const before = history.length;
    navigate('/board');
    expect(history.length).toBe(before);
    navigate('/board', { replace: true, state: { atmDocumentDepth: 2 } });
    expect(entryState()).toEqual({ atmFrom: '/', atmPrev: '/', atmDocumentDepth: 2 });
  });

  it('the current address is the location as the dashboard writes it (an old #… link’s new one)', () => {
    history.replaceState(null, '', '/#project=abc&view=list');
    expect(currentAddress()).toBe('/projects/abc/list');
    history.replaceState(null, '', '/projects/abc/');
    expect(currentAddress()).toBe('/projects/abc');
  });

  it('an entry without state has none', () => {
    history.replaceState(null, '', '/');
    expect(entryState()).toEqual({});
  });

  it('Back goes back in the browser’s history; Forward forward; both can always go', async () => {
    const nav = await fresh();
    const go = vi.spyOn(history, 'go').mockImplementation(() => {});
    expect(nav.back(2)).toBe(true);
    expect(nav.forward()).toBe(true);
    expect(go.mock.calls).toEqual([[-2], [1]]);
    expect([nav.canGo(-1), nav.canGo(1)]).toEqual([true, true]);
    expect(nav.currentTab()).toBe('');
    go.mockRestore();
  });
});

describe('with the layout’s router', () => {
  it('hands it each address, with replace and state; the address is the one written until it arrives', async () => {
    const nav = await fresh();
    const { router, went } = fakeRouter({ atmDocumentDepth: 1 });
    nav.useRouter(router);
    nav.navigate('/projects/abc');
    nav.navigate('/projects/abc/graph', { replace: true, state: { atmDocument: true } });
    expect(went).toEqual([
      ['/projects/abc', { replace: false, state: { atmFrom: '/', atmPrev: '/' } }],
      ['/projects/abc/graph', { replace: true, state: { atmDocument: true } }],
    ]);
    // The router hasn't moved the location yet: the address is the one written
    expect(nav.currentAddress()).toBe('/projects/abc/graph');
    expect(nav.entryState()).toEqual({ atmDocumentDepth: 1 });
    nav.arrived();
    expect(nav.currentAddress()).toBe('/');
  });

  it('going again to the address just written, not yet arrived, sends nothing', async () => {
    const nav = await fresh();
    const { router, went } = fakeRouter();
    nav.useRouter(router);
    nav.navigate('/board');
    nav.navigate('/board');
    expect(went).toHaveLength(1);
    nav.navigate('/board', { replace: true });
    expect(went).toHaveLength(2);
  });

  it('a fresh entry has no way back; a replace keeps the steps it had', async () => {
    const nav = await fresh();
    const { router, went } = fakeRouter({ atmFrom: '/a', atmSteps: 2, atmPrev: '/b', atmDocument: true });
    nav.useRouter(router);
    nav.navigate('/c', { fresh: true });
    nav.navigate('/d', { replace: true });
    expect(went.map(([, o]) => o.state)).toEqual([{}, { atmFrom: '/a', atmSteps: 2, atmPrev: '/b' }]);
  });

  it('the back button goes as many entries back as the page was reached from', async () => {
    const nav = await fresh();
    const { router, backs } = fakeRouter({ atmFrom: '/projects/abc', atmSteps: 3 });
    nav.useRouter(router);
    expect(nav.backEntry()).toEqual({ address: '/projects/abc', steps: 3 });
    nav.goBack();
    expect(backs).toEqual([3]);
  });

  it('with no page it was reached from, the back button goes nowhere', async () => {
    const nav = await fresh();
    const { router, backs } = fakeRouter();
    nav.useRouter(router);
    expect(nav.backEntry()).toBeNull();
    nav.goBack();
    expect(backs).toEqual([]);
  });
});

// Where an entry was reached from (ATM-686): what a review's back button goes back to and names
describe('where an entry was reached from', () => {
  it('a push remembers the page before, one step back', () => {
    navigate('/projects/abc/kanban');
    navigate('/projects/abc/reviews/CR-1');
    expect(backEntry()).toEqual({ address: '/projects/abc/kanban', steps: 1 });
  });

  it('a task’s details opened from the board are a place to come back to', () => {
    navigate('/projects/abc/kanban?task=ATM-12');
    navigate('/projects/abc/reviews/CR-1');
    expect(backEntry()).toEqual({ address: '/projects/abc/kanban?task=ATM-12', steps: 1 });
  });

  it('on the same page (details over it, another file or round), the page’s own way back, a step further', () => {
    navigate('/projects/abc/kanban');
    navigate('/projects/abc/reviews/CR-1');
    navigate('/projects/abc/reviews/CR-1?task=ATM-12');
    expect(backEntry()).toEqual({ address: '/projects/abc/kanban', steps: 2 });
    // The details closed (replacing the entry) and another round chosen: still the board, three back
    navigate('/projects/abc/reviews/CR-1', { replace: true });
    navigate('/projects/abc/reviews/CR-1?round=2');
    expect(backEntry()).toEqual({ address: '/projects/abc/kanban', steps: 3 });
  });

  it('a page opened on its own has no way back, also after something opened over it', () => {
    history.replaceState(null, '', '/projects/abc/reviews/CR-1');
    navigate('/projects/abc/reviews/CR-1?task=ATM-12');
    expect(backEntry()).toBeNull();
  });

  it('another of the app’s tabs shown (fresh) has no way back in its tab', () => {
    navigate('/projects/abc/kanban');
    navigate('/projects/abc/reviews/CR-1', { fresh: true });
    expect(backEntry()).toBeNull();
  });

  it('originOf: another page is reached from the one shown; the same page from where it was', () => {
    expect(originOf('/b', '/a?x=1', {})).toEqual({ atmFrom: '/a?x=1' });
    expect(originOf('/a?y=2', '/a?x=1', { atmFrom: '/z' })).toEqual({ atmFrom: '/z', atmSteps: 2 });
    expect(originOf('/a?y=2', '/a?x=1', { atmFrom: '/z', atmSteps: 2 })).toEqual({ atmFrom: '/z', atmSteps: 3 });
    expect(originOf('/a?y=2', '/a', {})).toEqual({});
    // A review's sub-tabs are its one page
    expect(originOf('/p/reviews/CR-1/diffs', '/p/reviews/CR-1', {})).toEqual({});
  });
});

/** A tab's history, faked: its entries and the one shown, as the app's tabs keep them, and what it was asked */
class FakeTabHistory implements TabHistory {
  entries: HistoryEntry[];
  at = 0;
  asked: string[] = [];
  constructor(
    start: string,
    readonly active = 't1',
  ) {
    this.entries = [{ address: start, state: {} }];
  }
  push(entry: HistoryEntry) {
    this.asked.push(`push ${entry.address}`);
    this.entries = [...this.entries.slice(0, this.at + 1), entry];
    this.at = this.entries.length - 1;
  }
  replace(entry: HistoryEntry) {
    this.asked.push(`replace ${entry.address}`);
    this.entries[this.at] = entry;
  }
  go(delta: number) {
    if (!this.canGo(delta)) return null;
    this.at += delta;
    return this.entries[this.at];
  }
  canGo(delta: number) {
    return this.at + delta >= 0 && this.at + delta < this.entries.length;
  }
  entry() {
    return this.entries[this.at] ?? null;
  }
}

/** An element with an ID, faked: where it is scrolled */
const scrolled = (id: string, top = 0, left = 0) => ({ id, scrollTop: top, scrollLeft: left });
type ScrollElement = ReturnType<typeof scrolled>;

/** The page, faked: the elements with an ID it holds, as the scroll memo asks for them */
function page(...elements: ScrollElement[]) {
  const doc = {
    querySelectorAll: (selector: string) => (selector === '[id]' ? elements : []),
    getElementById: (id: string) => elements.find((el) => el.id === id) ?? null,
  };
  vi.stubGlobal('document', doc);
  return doc;
}

// ATM-694: in the app, a step goes into the active tab's own history; the page's own entry is always replaced
describe('a tab’s own history (the app)', () => {
  /** A fresh navigation module on `tabs`, with a router whose entry is the last one sent, arriving at once */
  async function app(tabs: FakeTabHistory) {
    const nav = await fresh();
    const { router, went } = fakeRouter();
    let state: EntryState = {};
    nav.useRouter({
      ...router,
      go: (address, options) => {
        router.go(address, options);
        state = options.state;
      },
      state: () => state,
    });
    history.replaceState(null, '', tabs.entry()!.address);
    nav.useTabHistory(tabs);
    return { nav, went, arrive: () => nav.arrived() };
  }

  it('a step is pushed onto the tab’s history, with where it came from; the page’s entry replaced', async () => {
    const tabs = new FakeTabHistory('/projects/abc/kanban', 't7');
    const { nav, went } = await app(tabs);
    expect(nav.currentTab()).toBe('t7');
    nav.navigate('/projects/abc/reviews/CR-7', { state: { atmDocument: true } });
    const state = { atmFrom: '/projects/abc/kanban', atmPrev: '/projects/abc/kanban', atmDocument: true };
    expect(tabs.entries.at(-1)).toEqual({ address: '/projects/abc/reviews/CR-7', state });
    expect(went).toEqual([['/projects/abc/reviews/CR-7', { replace: true, state }]]);
    // Written, until the router has arrived
    expect(nav.currentAddress()).toBe('/projects/abc/reviews/CR-7');
  });

  it('a replace changes the entry shown, keeping its scroll', async () => {
    const tabs = new FakeTabHistory('/projects/abc/list');
    tabs.entries[0].scroll = { list: { top: 5, left: 0 } };
    const { nav } = await app(tabs);
    nav.navigate('/projects/abc/list?sprint=S1', { replace: true });
    expect(tabs.entries).toEqual([
      { address: '/projects/abc/list?sprint=S1', state: {}, scroll: { list: { top: 5, left: 0 } } },
    ]);
  });

  it('before a step, the entry left keeps where its page is scrolled', async () => {
    onTestFinished(() => void vi.unstubAllGlobals());
    const tabs = new FakeTabHistory('/projects/abc/kanban');
    const { nav } = await app(tabs);
    page(scrolled('kanban-board', 120, 30), scrolled('header'));
    nav.navigate('/projects/abc/list');
    expect(tabs.entries[0].scroll).toEqual({ 'kanban-board': { top: 120, left: 30 } });
    expect(tabs.asked).toEqual(['replace /projects/abc/kanban', 'push /projects/abc/list']);
  });

  it('Back and Forward walk the tab’s history, showing each entry in the page’s; none past its ends', async () => {
    const tabs = new FakeTabHistory('/a');
    const { nav, went, arrive } = await app(tabs);
    nav.navigate('/b');
    arrive();
    went.length = 0;
    expect([nav.canGo(-1), nav.canGo(1)]).toEqual([true, false]);
    expect(nav.back()).toBe(true);
    expect(went.at(-1)).toEqual(['/a', { replace: true, state: {} }]);
    expect([nav.canGo(-1), nav.back()]).toEqual([false, false]);
    expect(nav.forward()).toBe(true);
    expect(went.at(-1)?.[0]).toBe('/b');
    expect(went).toHaveLength(2);
  });

  it('an entry gone back to has its scroll put back once the page has arrived there', async () => {
    onTestFinished(() => void vi.unstubAllGlobals());
    vi.stubGlobal('requestAnimationFrame', undefined);
    const board = scrolled('board');
    page(board);
    const tabs = new FakeTabHistory('/a');
    tabs.entries[0].scroll = { board: { top: 40, left: 0 } };
    tabs.entries.push({ address: '/b', state: {} });
    tabs.at = 1;
    const { nav, arrive } = await app(tabs);
    nav.back();
    expect(board.scrollTop).toBe(0);
    arrive();
    expect(board.scrollTop).toBe(40);
  });

  it('a switch of tab shows the active tab’s entry as it was left; with none, nothing', async () => {
    const tabs = new FakeTabHistory('/a');
    const { nav, went } = await app(tabs);
    nav.showTab();
    expect(went).toEqual([['/a', { replace: true, state: {} }]]);
    tabs.entries = [];
    nav.showTab();
    expect(went).toHaveLength(1);
  });

  // ATM-696: closing what is open over a page goes Back when the entry before is that page; else it is replaced
  it('closing what is open over the page under it goes Back to it; else its entry is replaced by the page', async () => {
    const tabs = new FakeTabHistory('/projects/p/kanban');
    const { nav } = await app(tabs);
    nav.navigate('/projects/p/kanban?task=T-1');
    nav.closeTo('/projects/p/kanban');
    expect([tabs.at, tabs.entries.length]).toEqual([0, 2]);
    const alone = new FakeTabHistory('/projects/p/kanban?task=T-1');
    const other = await app(alone);
    other.nav.closeTo('/projects/p/kanban');
    expect(alone.entries.map((e) => e.address)).toEqual(['/projects/p/kanban']);
  });

  // ATM-890: what takes a step elsewhere (a frozen tab) is offered each step, never a replace or a fresh one
  it('a step taken elsewhere goes nowhere here; a replace and a fresh step are never offered', async () => {
    const tabs = new FakeTabHistory('/board');
    const { nav, went } = await app(tabs);
    const offered: [string, string][] = [];
    nav.useElsewhere((address, from) => (offered.push([address, from]), address === '/projects/out'));
    nav.navigate('/projects/out');
    expect([tabs.entries.length, went.length]).toEqual([1, 0]);
    nav.navigate('/projects/in');
    nav.navigate('/projects/in?task=T-1', { replace: true });
    nav.navigate('/projects/fresh', { fresh: true });
    expect(offered).toEqual([
      ['/projects/out', '/board'],
      ['/projects/in', '/board'],
    ]);
    nav.useElsewhere(null);
  });
});

describe('the scroll an entry keeps', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('the scrolled elements with an ID, across and down, at most twenty', () => {
    const many = Array.from({ length: 25 }, (_, i) => scrolled(`e${i}`, i + 1));
    const root = page(scrolled('still'), scrolled('across', 0, 5), ...many);
    const memo = scrollOf(root as unknown as ParentNode);
    expect(memo.across).toEqual({ top: 0, left: 5 });
    expect(memo.still).toBeUndefined();
    expect(Object.keys(memo)).toHaveLength(20);
    // The page's document by default
    expect(scrollOf()).toEqual(memo);
  });

  it('restored now, and again after the next two frames (a view drawn late); an element gone is skipped', () => {
    const frames: (() => void)[] = [];
    vi.stubGlobal('requestAnimationFrame', (draw: () => void) => frames.push(draw));
    const late = scrolled('late');
    const doc = page(late);
    restoreScroll({ late: { top: 40, left: 2 }, gone: { top: 9, left: 9 } }, doc as unknown as Document);
    expect([late.scrollTop, late.scrollLeft]).toEqual([40, 2]);
    // Redrawn at the top meanwhile: put back after the second frame
    late.scrollTop = 0;
    frames.shift()!();
    expect(late.scrollTop).toBe(0);
    frames.shift()!();
    expect(late.scrollTop).toBe(40);
  });

  it('with no frames to wait for (no browser), restored once', () => {
    vi.stubGlobal('requestAnimationFrame', undefined);
    const board = scrolled('board');
    restoreScroll({ board: { top: 7, left: 0 } }, page(board) as unknown as Document);
    expect(board.scrollTop).toBe(7);
  });
});
