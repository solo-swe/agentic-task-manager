import { describe, expect, it, vi } from 'vitest';
import type { AppTab } from '../../src/lib/app-tabs.svelte';
import { menuItems, type MenuDeps, type MenuTarget } from '../../src/lib/context-menus';

// The app's right-click menus (ATM-699, docs/tabs-and-navigation-design.md §4.5): the items each menu has and what
// they do, on stand-ins for the tabs and the page. What a right-click is on, read from the page:
// context-menus.integration.test.ts. A page's deep link (menu-actions.ts) and a tab's project (app-tabs.svelte.ts) are
// other modules': faked
vi.mock('../../src/lib/menu-actions', () => ({ pageLink: (address: string) => `link:${address}` }));
vi.mock('../../src/lib/app-tabs.svelte', () => ({
  tabProject: (address: string) => /^\/projects\/([^/?]+)/.exec(address)?.[1] ?? null,
}));
vi.mock('../../src/lib/new-tab-clicks', () => ({ newTabAddress: () => null }));

const tab = (id: string, address: string): AppTab => ({ id, address, history: { entries: [], at: 0 } }) as AppTab;

function deps(
  tabs: AppTab[] = [tab('t1', '/projects/a/kanban'), tab('t2', '/')],
  history = { back: true, forward: false },
) {
  const done: string[] = [];
  const said =
    (what: string) =>
    (...args: unknown[]) =>
      void done.push([what, ...args.map(String)].join(' '));
  const fake: MenuDeps = {
    tabs: () => tabs,
    go: said('go'),
    openTab: (address?: string, background?: boolean) =>
      done.push(`open-tab ${address ?? '(overview)'} ${!!background}`),
    closeTab: said('close'),
    openWindow: vi.fn(async (address: string) => (done.push(`window ${address}`), true)),
    copy: vi.fn(async (text: string) => void done.push(`copy ${text}`)),
    canGo: (delta) => (delta < 0 ? history.back : history.forward),
    back: said('back'),
    forward: said('forward'),
    reload: said('reload'),
  };
  return { fake, done };
}

const run = async (target: MenuTarget, id: string, d = deps()) => {
  const item = menuItems(target, d.fake).find((i) => i.id === id)!;
  item.run();
  await Promise.resolve();
  await Promise.resolve();
  return d.done;
};

describe('the menus', () => {
  const link: MenuTarget = { kind: 'link', address: '/projects/a/list?task=ATM-1' };

  it('a field has none: the system’s shows', () => {
    expect(menuItems({ kind: 'text' }, deps().fake)).toEqual([]);
  });

  // ATM-699 (Hakan): WebKit's menu over a selection brought its Reload back; atm's own, Copy first
  it('a selection: Copy, which copies the text as selected, then Back, Forward, Reload', async () => {
    const selection: MenuTarget = { kind: 'selection', text: 'two words ' };
    expect(menuItems(selection, deps().fake).map((i) => [i.label, !!i.disabled, !!i.separated])).toEqual([
      ['Copy', false, false],
      ['Back', false, true],
      ['Forward', true, false],
      ['Reload', false, false],
    ]);
    expect(await run(selection, 'copy')).toEqual(['copy two words ']);
    expect(await run(selection, 'reload')).toEqual(['reload']);
  });

  it('a copy that fails is reported, not thrown: the text’s, a link’s', async () => {
    const d = deps();
    d.fake.copy = () => Promise.reject(new Error('denied'));
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    await run({ kind: 'selection', text: 'x' }, 'copy', d);
    await run(link, 'copy-link', d);
    await Promise.resolve();
    expect(logged.mock.calls).toEqual([
      ['Copying the text failed:', expect.any(Error)],
      ['Copying the link failed:', expect.any(Error)],
    ]);
    logged.mockRestore();
  });

  it('a link: Open, Open in New Tab, Open in New Window, Copy Link (atm://), each doing that', async () => {
    expect(menuItems(link, deps().fake).map((i) => i.label)).toEqual([
      'Open',
      'Open in New Tab',
      'Open in New Window',
      'Copy Link',
    ]);
    expect(await run(link, 'open')).toEqual(['go /projects/a/list?task=ATM-1']);
    expect(await run(link, 'open-tab')).toEqual(['open-tab /projects/a/list?task=ATM-1 true']);
    expect(await run(link, 'open-window')).toEqual(['window /projects/a/list?task=ATM-1']);
    expect(await run(link, 'copy-link')).toEqual(['copy link:/projects/a/list?task=ATM-1']);
  });

  it('a tab: New Tab, Duplicate, Move to New Window, Copy Link, Close, Close Other Tabs', async () => {
    const t1: MenuTarget = { kind: 'tab', id: 't1' };
    expect(menuItems(t1, deps().fake).map((i) => i.label)).toEqual([
      'New Tab',
      'Duplicate',
      'Move to New Window',
      'Copy Link',
      'Close',
      'Close Other Tabs',
    ]);
    expect(await run(t1, 'new-tab')).toEqual(['open-tab (overview) false']);
    expect(await run(t1, 'duplicate')).toEqual(['open-tab /projects/a/kanban false']);
    // Moved: opened in its own window, then closed here
    expect(await run(t1, 'to-window')).toEqual(['window /projects/a/kanban', 'close t1']);
    expect(await run(t1, 'copy-link')).toEqual(['copy link:/projects/a/kanban']);
    expect(await run(t1, 'close')).toEqual(['close t1']);
    expect(await run(t1, 'close-others')).toEqual(['close t2']);
  });

  it('tab-focused, a tab’s menu starts with Pin, or Unpin for a pinned one; each does that (ATM-807)', async () => {
    const pinnedTab = { ...tab('t2', '/'), pinned: true } as AppTab;
    const d = deps([tab('t1', '/projects/a/kanban'), pinnedTab]);
    d.fake.pinTab = (id, pinned) => void d.done.push(`pin ${id} ${pinned}`);
    expect(menuItems({ kind: 'tab', id: 't1' }, d.fake)[0].label).toBe('Pin');
    expect(menuItems({ kind: 'tab', id: 't2' }, d.fake)[0].label).toBe('Unpin');
    expect(await run({ kind: 'tab', id: 't1' }, 'pin', d)).toEqual(['pin t1 true']);
    expect(await run({ kind: 'tab', id: 't2' }, 'unpin', d)).toEqual(['pin t1 true', 'pin t2 false']);
    // Without a way to pin (outside the app's menu): none
    expect(menuItems({ kind: 'tab', id: 't1' }, deps().fake).map((i) => i.id)).not.toContain('pin');
  });

  it('a tab’s menu has Freeze, or Unfreeze for a frozen one, after Pin; each does that (ATM-890)', async () => {
    const frozenTab = { ...tab('t2', '/'), frozen: true } as AppTab;
    const d = deps([tab('t1', '/projects/a/kanban'), frozenTab]);
    d.fake.freezeTab = (id, frozen) => void d.done.push(`freeze ${id} ${frozen}`);
    d.fake.pinTab = () => {};
    expect(
      menuItems({ kind: 'tab', id: 't1' }, d.fake)
        .map((i) => i.label)
        .slice(0, 2),
    ).toEqual(['Pin', 'Freeze']);
    expect(menuItems({ kind: 'tab', id: 't2' }, d.fake)[1].label).toBe('Unfreeze');
    expect(await run({ kind: 'tab', id: 't1' }, 'freeze', d)).toEqual(['freeze t1 true']);
    expect(await run({ kind: 'tab', id: 't2' }, 'unfreeze', d)).toEqual(['freeze t1 true', 'freeze t2 false']);
    // Without a way to freeze: none
    expect(menuItems({ kind: 'tab', id: 't1' }, deps().fake).map((i) => i.id)).not.toContain('freeze');
  });

  it('Close Other Tabs leaves the pinned ones, as browsers do', async () => {
    const d = deps([tab('t1', '/a'), { ...tab('t2', '/b'), pinned: true } as AppTab, tab('t3', '/c')]);
    expect(await run({ kind: 'tab', id: 't1' }, 'close-others', d)).toEqual(['close t3']);
    const alone = deps([tab('t1', '/a'), { ...tab('t2', '/b'), pinned: true } as AppTab]);
    expect(menuItems({ kind: 'tab', id: 't1' }, alone.fake).find((i) => i.id === 'close-others')?.disabled).toBe(true);
  });

  // ATM-892 (docs/tab-focused-layout-design.md §4): project-focused keeps roughly one tab per project
  it('project-focused, a tab’s menu has no Pin, Unpin, Freeze, Unfreeze or Duplicate; Close Other Tabs closes pinned ones too', async () => {
    const d = deps([
      tab('t1', '/projects/a/kanban'),
      { ...tab('t2', '/b'), pinned: true, frozen: true } as AppTab,
      tab('t3', '/c'),
    ]);
    d.fake.pinTab = () => {};
    d.fake.freezeTab = () => {};
    d.fake.tabFocused = () => false;
    for (const id of ['t1', 't2']) {
      expect(menuItems({ kind: 'tab', id }, d.fake).map((i) => i.label)).toEqual([
        'New Tab',
        'Move to New Window',
        'Copy Link',
        'Close',
        'Close Other Tabs',
      ]);
    }
    expect(await run({ kind: 'tab', id: 't1' }, 'close-others', d)).toEqual(['close t2', 'close t3']);
    // Tab-focused: all of them again
    d.fake.tabFocused = () => true;
    expect(
      menuItems({ kind: 'tab', id: 't2' }, d.fake)
        .map((i) => i.id)
        .slice(0, 4),
    ).toEqual(['unpin', 'unfreeze', 'new-tab', 'duplicate']);
  });

  it('a tab that won’t open in a window stays; the only tab has no others to close; a gone tab has no menu', async () => {
    const d = deps();
    d.fake.openWindow = async () => false;
    expect(await run({ kind: 'tab', id: 't1' }, 'to-window', d)).toEqual([]);
    const alone = deps([tab('t1', '/')]);
    expect(menuItems({ kind: 'tab', id: 't1' }, alone.fake).find((i) => i.id === 'close-others')?.disabled).toBe(true);
    expect(menuItems({ kind: 'tab', id: 'gone' }, deps().fake)).toEqual([]);
  });

  // ATM-845: a project's workspace items (workspaces/project-menu.ts makes them)
  const withProjectItems = (d = deps()) => {
    d.fake.projectItems = (id) => [
      { id: 'add-to', label: `Add ${id} to`, run: () => {}, items: [] },
      { id: 'remove', label: `Remove ${id}`, run: () => void d.done.push(`remove ${id}`) },
    ];
    return d;
  };

  it('a project: its workspace items; none to offer, the page’s', async () => {
    const d = withProjectItems();
    const project: MenuTarget = { kind: 'project', id: 'atm' };
    expect(menuItems(project, d.fake).map((i) => i.label)).toEqual(['Add atm to', 'Remove atm']);
    expect(await run(project, 'remove', d)).toEqual(['remove atm']);
    expect(menuItems(project, deps().fake).map((i) => i.label)).toEqual(['Back', 'Forward', 'Reload']);
  });

  it('a workspace: its items (ATM-884); none to offer (gone, or no way to change workspaces), the page’s', async () => {
    const d = deps();
    d.fake.workspaceItems = (id) =>
      id === 'gone' ? [] : [{ id: 'edit', label: `Edit ${id}`, run: () => void d.done.push(`edit ${id}`) }];
    const work: MenuTarget = { kind: 'workspace', id: 'work' };
    expect(menuItems(work, d.fake).map((i) => i.label)).toEqual(['Edit work']);
    expect(await run(work, 'edit', d)).toEqual(['edit work']);
    expect(menuItems({ kind: 'workspace', id: 'gone' }, d.fake).map((i) => i.label)).toEqual([
      'Back',
      'Forward',
      'Reload',
    ]);
    expect(menuItems(work, deps().fake).map((i) => i.label)).toEqual(['Back', 'Forward', 'Reload']);
  });

  it('a project’s tab: its workspace items as a group of their own before Close; another page’s tab, none', () => {
    const d = withProjectItems();
    expect(menuItems({ kind: 'tab', id: 't1' }, d.fake).map((i) => [i.label, !!i.separated])).toEqual([
      ['New Tab', false],
      ['Duplicate', false],
      ['Move to New Window', false],
      ['Copy Link', true],
      ['Add a to', true],
      ['Remove a', false],
      ['Close', true],
      ['Close Other Tabs', false],
    ]);
    expect(menuItems({ kind: 'tab', id: 't2' }, d.fake).some((i) => i.id === 'add-to')).toBe(false);
  });

  // ATM-904 (docs/ui-simplification-design.md §3.1): a row is always there
  it('a Projects row: Open in New Tab, Copy Link, its project’s workspace items; no Close, Pin, Freeze or New Tab', async () => {
    const row = { ...tab('r1', '/projects/a/kanban'), home: 'a' } as AppTab;
    const all = { ...tab('r2', '/projects'), home: '*' } as AppTab;
    const d = withProjectItems(deps([row, all, tab('t1', '/x')]));
    d.fake.pinTab = () => {};
    d.fake.freezeTab = () => {};
    expect(menuItems({ kind: 'tab', id: 'r1' }, d.fake).map((i) => [i.label, !!i.separated])).toEqual([
      ['Open in New Tab', false],
      ['Copy Link', false],
      ['Add a to', true],
      ['Remove a', false],
    ]);
    expect(menuItems({ kind: 'tab', id: 'r2' }, d.fake).map((i) => i.label)).toEqual(['Open in New Tab', 'Copy Link']);
    expect(await run({ kind: 'tab', id: 'r1' }, 'open-tab', d)).toEqual(['open-tab /projects/a/kanban false']);
    expect(await run({ kind: 'tab', id: 'r2' }, 'copy-link', d)).toEqual([
      'open-tab /projects/a/kanban false',
      'copy link:/projects',
    ]);
    // An open tab's Close Other Tabs closes no row: here, nothing
    expect(menuItems({ kind: 'tab', id: 't1' }, d.fake).find((i) => i.id === 'close-others')?.disabled).toBe(true);
  });

  it('elsewhere: Back, Forward, Reload, each disabled at its history’s end', async () => {
    const items = menuItems({ kind: 'page' }, deps().fake);
    expect(items.map((i) => [i.label, !!i.disabled])).toEqual([
      ['Back', false],
      ['Forward', true],
      ['Reload', false],
    ]);
    expect(await run({ kind: 'page' }, 'back')).toEqual(['back']);
    expect(await run({ kind: 'page' }, 'reload')).toEqual(['reload']);
  });
});
