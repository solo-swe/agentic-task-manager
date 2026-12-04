import { describe, expect, it, vi } from 'vitest';
import type { AppTab } from '../../src/lib/app-tabs.svelte';
import { menuItems, menuTargetAt, TAB_ID_PREFIX, type MenuDeps, type MenuTarget } from '../../src/lib/context-menus';

// The app's right-click menus (ATM-699, docs/tabs-and-navigation-design.md §4.5): what a right-click is on, and the
// items each menu has and what they do, on stand-ins for the tabs and the page

/** A page with `html` in its body; the element `selector` finds */
function on(html: string, selector: string): Element {
  document.body.innerHTML = html;
  return document.querySelector(selector)!;
}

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

describe('what a right-click is on', () => {
  it.each([
    ['an input', '<input id="x">', '#x'],
    ['a text area', '<textarea id="x"></textarea>', '#x'],
    ['something editable', '<div contenteditable="true"><span id="x">t</span></div>', '#x'],
  ])('%s is text: the system’s menu', (_, html, selector) => {
    expect(menuTargetAt(on(html, selector), '/')).toEqual({ kind: 'text' });
  });

  it('selected text is a selection, on a link or a tab too; in a field it stays the field’s; spaces alone are none', () => {
    expect(menuTargetAt(on('<p id="x">hello</p>', '#x'), '/', 'hello')).toEqual({ kind: 'selection', text: 'hello' });
    const card = on('<div class="kanban-card" data-id="ATM-1"><span id="x">t</span></div>', '#x');
    expect(menuTargetAt(card, '/projects/a/kanban', 't')).toEqual({ kind: 'selection', text: 't' });
    expect(menuTargetAt(on('<input id="x">', '#x'), '/', 'typed')).toEqual({ kind: 'text' });
    expect(menuTargetAt(on('<p id="x">hello</p>', '#x'), '/', '  ')).toEqual({ kind: 'page' });
  });

  it('a title-bar tab, from anywhere inside it, by its ID', () => {
    const inside = on(`<div role="tab" id="${TAB_ID_PREFIX}t7"><span id="x">Name</span></div>`, '#x');
    expect(menuTargetAt(inside, '/')).toEqual({ kind: 'tab', id: 't7' });
    // Another strip's tab is not the window's
    expect(menuTargetAt(on('<div role="tab" id="review-tab-diffs"><b id="x">D</b></div>', '#x'), '/').kind).toBe(
      'page',
    );
  });

  it('a link, card or row to one of the dashboard’s pages, by the address it opens', () => {
    const card = on('<div class="kanban-card" data-id="ATM-1"><span id="x">t</span></div>', '#x');
    expect(menuTargetAt(card, '/projects/a/kanban')).toEqual({
      kind: 'link',
      address: '/projects/a/kanban?task=ATM-1',
    });
    const link = on('<a id="x" href="/projects/a/reviews/CR-7">CR-7</a>', '#x');
    expect(menuTargetAt(link, '/projects/a/list')).toEqual({ kind: 'link', address: '/projects/a/reviews/CR-7' });
  });

  it('a project where it is listed, by its ID; a link inside its card stays the link’s (ATM-845)', () => {
    const card = on(
      '<article data-project-menu="atm"><h3 id="name">ATM</h3><a id="link" href="/projects/atm/reviews/CR-1">CR-1</a></article>',
      '#name',
    );
    expect(menuTargetAt(card, '/projects')).toEqual({ kind: 'project', id: 'atm' });
    expect(menuTargetAt(document.querySelector('#link'), '/projects')).toEqual({
      kind: 'link',
      address: '/projects/atm/reviews/CR-1',
    });
    // Its chip on a task's card is the project's, not the card's task
    const chip = on(
      '<div class="task-card" data-id="ATM-1"><button data-project-menu="atm"><span id="x">ATM</span></button></div>',
      '#x',
    );
    expect(menuTargetAt(chip, '/board')).toEqual({ kind: 'project', id: 'atm' });
    // WebKit selects the word a right-click lands on: on a project's button that is no selection of the user's; text
    // selected elsewhere in its card still is
    expect(menuTargetAt(chip, '/board', 'ATM')).toEqual({ kind: 'project', id: 'atm' });
    const text = on('<article data-project-menu="atm"><p id="x">Sprint 4</p></article>', '#x');
    expect(menuTargetAt(text, '/projects', 'Sprint')).toEqual({ kind: 'selection', text: 'Sprint' });
  });

  it('a workspace’s mark or ⋯ entry, by its ID, whatever WebKit selected under the click (ATM-884)', () => {
    const mark = on('<button data-workspace-menu="work"><span id="x">💼</span></button>', '#x');
    expect(menuTargetAt(mark, '/')).toEqual({ kind: 'workspace', id: 'work' });
    expect(menuTargetAt(mark, '/', 'Work')).toEqual({ kind: 'workspace', id: 'work' });
  });

  it('anything else is the page; nothing at all too', () => {
    expect(menuTargetAt(on('<p id="x">hi</p>', '#x'), '/')).toEqual({ kind: 'page' });
    expect(menuTargetAt(null, '/')).toEqual({ kind: 'page' });
  });
});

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

  it('a copy that fails is reported, not thrown', async () => {
    const d = deps();
    d.fake.copy = () => Promise.reject(new Error('denied'));
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    await run({ kind: 'selection', text: 'x' }, 'copy', d);
    await Promise.resolve();
    expect(logged).toHaveBeenCalledWith('Copying the text failed:', expect.any(Error));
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
    expect(await run(link, 'copy-link')).toEqual(['copy atm://projects/a/list?task=ATM-1']);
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
    expect(await run(t1, 'copy-link')).toEqual(['copy atm://projects/a/kanban']);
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
