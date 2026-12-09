import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { AppTabs } from '../../src/lib/app-tabs.svelte';
import {
  ALL_PROJECTS_ADDRESS,
  NEW_TAB_ADDRESS,
  inBackground,
  newTabAddress,
  tabActions,
  wantsNewTab,
  type TabWindow,
} from '../../src/lib/tab-actions';

// What the app's tabs do (lib/tab-actions.ts, T-514): each action changes the tab list and goes where it answers. The
// tab list (app-tabs.svelte.ts), navigation, the app's window commands, the questions a tab leaves open (tab-parked.ts)
// and the dashboard's layout (state.svelte.ts) are other modules': faked, recording what they were asked
const fakes = vi.hoisted(() => ({ did: [] as string[], layout: 'tab' }));
vi.mock('../../src/lib/app-tabs.svelte', () => ({
  appTabs: { active: 'default-tabs', select: () => (fakes.did.push('default tabs select'), '/x') },
}));
vi.mock('../../src/lib/navigation', () => ({
  showTab: () => fakes.did.push('showTab'),
  rememberScroll: () => fakes.did.push('rememberScroll'),
  navigate: (address: string) => fakes.did.push(`navigate ${address}`),
}));
vi.mock('../../src/lib/api/shell', () => ({
  closeWindow: async () => void fakes.did.push('closeWindow'),
  openWindow: async (address: string) => (fakes.did.push(`openWindow ${address}`), true),
}));
vi.mock('../../src/lib/tab-parked', () => ({ forgetTab: (id: string) => fakes.did.push(`forgetTab ${id}`) }));
vi.mock('../../src/lib/state.svelte', () => ({
  dashboard: {
    get layout() {
      return fakes.layout;
    },
  },
}));

/** The tab list, faked: each change records itself and answers the address it was told to (`null`: the last tab
 * closed; `undefined`: nothing to go to) */
function fakeTabs(answers: Partial<Record<string, string | null | undefined>> = {}) {
  const did: string[] = [];
  const answer = (name: string, ...args: unknown[]) => {
    did.push([name, ...args].join(' '));
    return name in answers ? answers[name] : `/${name}`;
  };
  let home: { id: string } | undefined;
  const tabs = {
    did,
    active: 't1',
    current: { id: 't1', address: '/projects/a' } as { id: string; address: string } | undefined,
    canReopen: true,
    setHome: (h: { id: string } | undefined) => void (home = h),
    append: (address: string) => answer('append', address),
    open: (address: string, background?: boolean) => answer('open', address, ...(background ? ['background'] : [])),
    select: (id: string) => answer('select', id),
    close: (id: string) => answer('close', id),
    reopen: () => answer('reopen'),
    step: (step: number) => answer('step', step),
    visit: (id: string, address: string) => void did.push(`visit ${id} ${address}`),
    projectTab: (address: string) => (did.push(`projectTab ${address}`), home),
    move: (id: string, to: number) => void did.push(`move ${id} ${to}`),
    place: (id: string, pinned: boolean, at?: number) => void did.push(`place ${id} ${pinned} ${at}`),
    freeze: (id: string, frozen: boolean) => void did.push(`freeze ${id} ${frozen}`),
  };
  return tabs;
}

/** The window, faked: where it went, and the rest it was asked */
function fakeWindow(layout?: 'tab' | 'project', opened = true) {
  const did: string[] = [];
  const win: TabWindow = {
    go: (address) => void did.push(`go ${address}`),
    leave: () => void did.push('leave'),
    closeWindow: () => void did.push('closeWindow'),
    openWindow: async (address) => (did.push(`openWindow ${address}`), opened),
    navigate: (address) => void did.push(`navigate ${address}`),
    ...(layout ? { layout: () => layout } : {}),
  };
  return { win, did };
}

const actionsOn = (tabs: ReturnType<typeof fakeTabs>, win: TabWindow) => tabActions(tabs as unknown as AppTabs, win);

beforeEach(() => {
  fakes.did = [];
  fakes.layout = 'tab';
});

describe('where a new tab opens', () => {
  it('tab-focused, the chooser; project-focused, All projects (ATM-755, ATM-804)', () => {
    expect([newTabAddress('tab'), newTabAddress('project')]).toEqual([NEW_TAB_ADDRESS, ALL_PROJECTS_ADDRESS]);
  });

  it.each([
    [{ metaKey: true }, true],
    [{ ctrlKey: true }, true],
    [{ button: 1 }, true],
    [{ button: 0 }, false],
  ])('a click %j asks for a new tab: %s', (click, wanted) => {
    expect(wantsNewTab({ metaKey: false, ctrlKey: false, button: 0, ...click } as MouseEvent)).toBe(wanted);
  });

  it('in the background unless with ⇧', () => {
    expect([inBackground({ shiftKey: false } as MouseEvent), inBackground({ shiftKey: true } as MouseEvent)]).toEqual([
      true,
      false,
    ]);
  });
});

describe('the actions', () => {
  it('a new tab: the tab left first, then one at the end of the strip, at where the layout opens one, shown', () => {
    for (const [layout, address] of [
      ['tab', '/new'],
      ['project', '/projects'],
      [undefined, '/new'],
    ] as const) {
      const tabs = fakeTabs();
      const { win, did } = fakeWindow(layout);
      actionsOn(tabs, win).open();
      expect(tabs.did).toEqual([`append ${address}`]);
      expect(did).toEqual(['leave', 'go /append']);
    }
  });

  it('a tab at an address: right of this one, shown; in the background, opened only', () => {
    const tabs = fakeTabs();
    const { win, did } = fakeWindow('tab');
    const actions = actionsOn(tabs, win);
    actions.open('/projects/b');
    actions.open('/projects/c', true);
    expect(tabs.did).toEqual(['open /projects/b', 'open /projects/c background']);
    expect(did).toEqual(['leave', 'go /open']);
  });

  // ATM-892: project-focused, roughly one tab per project
  describe('project-focused, a project that has a tab opens in it', () => {
    it('this tab’s project: a step in it, in place, background or not', () => {
      const tabs = fakeTabs();
      tabs.setHome({ id: 't1' });
      const { win, did } = fakeWindow('project');
      actionsOn(tabs, win).open('/projects/a/list', true);
      expect(tabs.did).toEqual(['projectTab /projects/a/list']);
      expect(did).toEqual(['navigate /projects/a/list']);
    });

    it('another tab’s project: a step in that tab’s history, brought forward unless in the background', () => {
      const tabs = fakeTabs();
      tabs.setHome({ id: 't2' });
      const { win, did } = fakeWindow('project');
      const actions = actionsOn(tabs, win);
      actions.open('/projects/b/list', true);
      expect(tabs.did).toEqual(['projectTab /projects/b/list', 'visit t2 /projects/b/list']);
      expect(did).toEqual([]);
      actions.open('/projects/b/inbox');
      expect(tabs.did.slice(2)).toEqual(['projectTab /projects/b/inbox', 'visit t2 /projects/b/inbox', 'select t2']);
      expect(did).toEqual(['leave', 'go /select']);
    });

    it('a project with no tab: a new tab; tab-focused, no tab is looked for', () => {
      const tabs = fakeTabs();
      const project = fakeWindow('project');
      actionsOn(tabs, project.win).open('/projects/c');
      expect(tabs.did).toEqual(['projectTab /projects/c', 'open /projects/c']);
      const other = fakeTabs();
      other.setHome({ id: 't1' });
      actionsOn(other, fakeWindow('tab').win).open('/projects/a/list');
      expect(other.did).toEqual(['open /projects/a/list']);
    });
  });

  it('select: another tab is left for it and shown; the one shown, nothing', () => {
    const tabs = fakeTabs();
    const { win, did } = fakeWindow();
    const actions = actionsOn(tabs, win);
    actions.select('t1');
    expect([tabs.did, did]).toEqual([[], []]);
    actions.select('t2');
    expect(tabs.did).toEqual(['select t2']);
    expect(did).toEqual(['leave', 'go /select']);
    // A select that answers nothing: nothing shown
    const quiet = fakeTabs({ select: null });
    const q = fakeWindow();
    actionsOn(quiet, q.win).select('t2');
    expect(q.did).toEqual(['leave']);
  });

  it('close: its questions forgotten, then closed, the active one by default; the last one closes the window', () => {
    const tabs = fakeTabs();
    const { win, did } = fakeWindow();
    const actions = actionsOn(tabs, win);
    actions.close('t2');
    actions.close();
    expect(fakes.did).toEqual(['forgetTab t2', 'forgetTab t1']);
    expect(tabs.did).toEqual(['close t2', 'close t1']);
    expect(did).toEqual(['go /close', 'go /close']);
    const last = fakeTabs({ close: null });
    const l = fakeWindow();
    actionsOn(last, l.win).close();
    expect(l.did).toEqual(['closeWindow']);
    // Nothing to go to: nothing
    const none = fakeTabs({ close: undefined });
    const n = fakeWindow();
    actionsOn(none, n.win).close();
    expect(n.did).toEqual([]);
  });

  it('reopen: the last closed, shown; with none to reopen, nothing (ATM-889)', () => {
    const tabs = fakeTabs();
    const { win, did } = fakeWindow();
    const actions = actionsOn(tabs, win);
    actions.reopen();
    expect([tabs.did, did]).toEqual([['reopen'], ['leave', 'go /reopen']]);
    tabs.canReopen = false;
    actions.reopen();
    expect(tabs.did).toEqual(['reopen']);
  });

  it('step: the tab left, the next or previous shown', () => {
    const tabs = fakeTabs();
    const { win, did } = fakeWindow();
    actionsOn(tabs, win).step(-1);
    expect([tabs.did, did]).toEqual([['step -1'], ['leave', 'go /step']]);
  });

  it('move, place and freeze change the tab list only', () => {
    const tabs = fakeTabs();
    const { win, did } = fakeWindow();
    const actions = actionsOn(tabs, win);
    actions.move('t2', 0);
    actions.place('t2', true, 1);
    actions.freeze('t2', true);
    expect(tabs.did).toEqual(['move t2 0', 'place t2 true 1', 'freeze t2 true']);
    expect(did).toEqual([]);
  });

  it('to a new window: one opened at the tab’s address, then the tab closed; not opened, it stays', async () => {
    const tabs = fakeTabs();
    const { win, did } = fakeWindow();
    actionsOn(tabs, win).toWindow();
    await Promise.resolve();
    expect(did).toEqual(['openWindow /projects/a', 'go /close']);
    expect(tabs.did).toEqual(['close t1']);
    const kept = fakeTabs();
    const refused = fakeWindow(undefined, false);
    actionsOn(kept, refused.win).toWindow();
    await Promise.resolve();
    expect(kept.did).toEqual([]);
    // No tab shown: nothing
    const empty = fakeTabs();
    empty.current = undefined;
    const e = fakeWindow();
    actionsOn(empty, e.win).toWindow();
    expect(e.did).toEqual([]);
  });
});

describe('by default, the app’s tabs in this window', () => {
  it('a switch shows the tab as it was left, its scroll kept first; a step in place is navigation’s', async () => {
    const actions = tabActions();
    actions.select('t9');
    expect(fakes.did).toEqual(['rememberScroll', 'default tabs select', 'showTab']);
    fakes.did = [];
    fakes.layout = 'project';
    const tabs = fakeTabs();
    tabs.setHome({ id: 't1' });
    tabActions(tabs as unknown as AppTabs).open('/projects/a/list');
    expect(fakes.did).toEqual(['navigate /projects/a/list']);
  });

  it('the window’s commands: closing the last tab closes it; a tab moved out opens one', async () => {
    tabActions(fakeTabs({ close: null }) as unknown as AppTabs).close();
    tabActions(fakeTabs() as unknown as AppTabs).toWindow();
    await Promise.resolve();
    // The tab moved out leaves: the one left shown
    expect(fakes.did).toEqual(['forgetTab t1', 'closeWindow', 'openWindow /projects/a', 'showTab']);
  });
});
