import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { AppTabs } from '../../src/lib/app-tabs.svelte';
import { inBackground, tabActions, wantsNewTab, type TabWindow } from '../../src/lib/tab-actions';

const fakes = vi.hoisted(() => ({ did: [] as string[] }));
vi.mock('../../src/lib/app-tabs.svelte', () => ({
  appTabs: { active: 'default-tabs', select: () => (fakes.did.push('default tabs select'), '/x') },
  isRow: (tab: { home?: string }) => tab.home !== undefined,
}));
vi.mock('../../src/lib/navigation', () => ({
  showTab: () => fakes.did.push('showTab'),
  rememberScroll: () => fakes.did.push('rememberScroll'),
}));
vi.mock('../../src/lib/api/shell', () => ({
  closeWindow: async () => void fakes.did.push('closeWindow'),
  openWindow: async (address: string) => (fakes.did.push(`openWindow ${address}`), true),
}));
vi.mock('../../src/lib/tab-parked', () => ({ forgetTab: (id: string) => fakes.did.push(`forgetTab ${id}`) }));
vi.mock('../../src/lib/held-hints.svelte', () => ({ blinkEntry: (id: string) => fakes.did.push(`blink ${id}`) }));

function fakeTabs(answers: Partial<Record<string, string | null | undefined>> = {}) {
  const did: string[] = [];
  const answer = (name: string, ...args: unknown[]) => {
    did.push([name, ...args].join(' '));
    return name in answers ? answers[name] : `/${name}`;
  };
  const tabs = {
    did,
    active: 't1',
    current: { id: 't1', address: '/projects/a' } as { id: string; address: string } | undefined,
    canReopen: true,
    shown: [{ id: 't1', home: 'a' }, { id: 't5' }, { id: 't2', home: 'b' }, { id: 't3', home: '*' }] as {
      id: string;
      home?: string;
    }[],
    showing: (address: string) =>
      ({ '/projects/a': { id: 't1' }, '/projects/x': { id: 't5' } })[address] as { id: string } | undefined,
    open: (address: string, background?: boolean) => answer('open', address, ...(background ? ['background'] : [])),
    select: (id: string) => answer('select', id),
    close: (id: string) => answer('close', id),
    reopen: () => answer('reopen'),
    openShown: [{ id: 't5' }, { id: 't6' }],
    closeOpen: () => answer('closeOpen'),
    step: (step: number) => answer('step', step),
    selectNumber: (n: number) => answer('selectNumber', n),
    move: (id: string, to: number) => void did.push(`move ${id} ${to}`),
    place: (id: string, pinned: boolean, at?: number) => void did.push(`place ${id} ${pinned} ${at}`),
    freeze: (id: string, frozen: boolean) => void did.push(`freeze ${id} ${frozen}`),
  };
  return tabs;
}

function fakeWindow(opened = true) {
  const did: string[] = [];
  const win: TabWindow = {
    go: (address) => void did.push(`go ${address}`),
    leave: () => void did.push('leave'),
    closeWindow: () => void did.push('closeWindow'),
    openWindow: async (address) => (did.push(`openWindow ${address}`), opened),
  };
  return { win, did };
}

const actionsOn = (tabs: ReturnType<typeof fakeTabs>, win: TabWindow) => tabActions(tabs as unknown as AppTabs, win);

beforeEach(() => {
  fakes.did = [];
});

describe('what asks for a tab', () => {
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
  it('a tab at an address: right of this one, shown; in the background, opened only', () => {
    const tabs = fakeTabs();
    const { win, did } = fakeWindow();
    const actions = actionsOn(tabs, win);
    actions.open('/projects/b');
    actions.open('/projects/c', true);
    expect(tabs.did).toEqual(['open /projects/b', 'open /projects/c background']);
    expect(did).toEqual(['leave', 'go /open']);
  });

  it('a tab at an address a tab shows already: that tab shown instead, background or not; the one shown, nothing', () => {
    for (const background of [false, true]) {
      const tabs = fakeTabs();
      const { win, did } = fakeWindow();
      const actions = actionsOn(tabs, win);
      actions.open('/projects/x', background);
      actions.open('/projects/a', background);
      expect(tabs.did).toEqual(['select t5']);
      expect(did).toEqual(['leave', 'go /select']);
    }
  });

  it('duplicate: a new tab, right of this one, shown, whatever tab shows its address already (ATM-1118)', () => {
    const tabs = fakeTabs();
    const { win, did } = fakeWindow();
    actionsOn(tabs, win).duplicate('/projects/a');
    expect(tabs.did).toEqual(['open /projects/a']);
    expect(did).toEqual(['leave', 'go /open']);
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
    const none = fakeTabs({ close: undefined });
    const n = fakeWindow();
    actionsOn(none, n.win).close();
    expect(n.did).toEqual([]);
  });

  it('close with a project’s row shown (⌘W): the row stays, its number blinks; one named still closes (ATM-1323)', () => {
    const tabs = fakeTabs();
    tabs.current = { id: 't1', address: '/projects/a', home: 'a' } as typeof tabs.current;
    const { win, did } = fakeWindow();
    const actions = actionsOn(tabs, win);
    actions.close();
    expect(fakes.did).toEqual(['blink t1']);
    expect(tabs.did).toEqual([]);
    expect(did).toEqual([]);
    actions.close('t5');
    expect(tabs.did).toEqual(['close t5']);
    tabs.current = undefined;
    actions.close();
    expect(tabs.did).toEqual(['close t5', 'close t1']);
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

  it('closeOpen: each open tab forgotten, all closed, the page they leave for shown; none shown, nothing (ATM-1267)', () => {
    const tabs = fakeTabs();
    const { win, did } = fakeWindow();
    actionsOn(tabs, win).closeOpen();
    expect(fakes.did).toEqual(['forgetTab t5', 'forgetTab t6']);
    expect([tabs.did, did]).toEqual([['closeOpen'], ['leave', 'go /closeOpen']]);
    const stays = fakeTabs({ closeOpen: undefined });
    const s = fakeWindow();
    actionsOn(stays, s.win).closeOpen();
    expect(s.did).toEqual(['leave']);
  });

  it('step: the tab left, the next or previous shown', () => {
    const tabs = fakeTabs();
    const { win, did } = fakeWindow();
    actionsOn(tabs, win).step(-1);
    expect([tabs.did, did]).toEqual([['step -1'], ['leave', 'go /step']]);
  });

  it('a tab by its number should be left for and shown; past the end, nothing shown (ATM-1453)', () => {
    const tabs = fakeTabs();
    const { win, did } = fakeWindow();
    actionsOn(tabs, win).selectNumber(9);
    expect([tabs.did, did]).toEqual([['selectNumber 9'], ['leave', 'go /selectNumber']]);
    const past = fakeTabs({ selectNumber: null });
    const p = fakeWindow();
    actionsOn(past, p.win).selectNumber(7);
    expect(p.did).toEqual(['leave']);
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
    const refused = fakeWindow(false);
    actionsOn(kept, refused.win).toWindow();
    await Promise.resolve();
    expect(kept.did).toEqual([]);
    const empty = fakeTabs();
    empty.current = undefined;
    const e = fakeWindow();
    actionsOn(empty, e.win).toWindow();
    expect(e.did).toEqual([]);
  });
});

describe('by default, the app’s tabs in this window', () => {
  it('a switch shows the tab as it was left, its scroll kept first', () => {
    tabActions().select('t9');
    expect(fakes.did).toEqual(['rememberScroll', 'default tabs select', 'showTab']);
  });

  it('the window’s commands: closing the last tab closes it; a tab moved out opens one', async () => {
    tabActions(fakeTabs({ close: null }) as unknown as AppTabs).close();
    tabActions(fakeTabs() as unknown as AppTabs).toWindow();
    await Promise.resolve();
    expect(fakes.did).toEqual(['forgetTab t1', 'closeWindow', 'openWindow /projects/a', 'showTab']);
  });
});
