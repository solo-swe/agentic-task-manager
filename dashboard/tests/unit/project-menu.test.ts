import { describe, expect, it, vi } from 'vitest';
import { workspacesPage } from '../../src/lib/address';
import type { MenuItem } from '../../src/lib/context-menus';
import { projectWorkspaceItems, type ProjectMenuDeps } from '../../src/lib/workspaces/project-menu';

// A project's workspace items (ATM-845, docs/workspaces-sidebar-design.md §5.3): the workspaces' changes and reads a
// fake's, recording what they were asked
function fake(over: Partial<ProjectMenuDeps> = {}) {
  const calls: string[] = [];
  const deps: ProjectMenuDeps = {
    workspaces: () => [
      { id: 'default', projects: 2 },
      { id: 'work', projects: 1, name: 'Work' },
      { id: 'home', projects: 0 },
    ],
    current: () => 'work',
    listed: (id) => (id === 'atm' ? 'Agentic Task Manager' : null),
    add: vi.fn(async (to: string, from: string, project: string) => {
      calls.push(`add ${project} from ${from} to ${to}`);
      return { ok: true as const };
    }),
    remove: vi.fn(async (from: string, project: string) => {
      calls.push(`remove ${project} from ${from}`);
      return { ok: true as const };
    }),
    findListing: vi.fn(async () => 'home'),
    go: vi.fn((address: string) => void calls.push(`go ${address}`)),
    changed: vi.fn(async () => void calls.push('changed')),
    refused: vi.fn((message: string | null) => void calls.push(`refused ${message}`)),
    remote: (id) => (id === 'atm@box' ? { machineName: 'Build box', path: '/home/me/atm' } : null),
    copy: vi.fn((text: string) => void calls.push(`copy ${text}`)),
    ...over,
  };
  return { deps, calls };
}
const items = (deps: ProjectMenuDeps, project = 'atm') => projectWorkspaceItems(project, deps, workspacesPage);
const find = (list: MenuItem[], id: string) => {
  const flat = list.flatMap((i) => [i, ...(i.items ?? [])]);
  return flat.find((i) => i.id === id)!;
};
/** Run an item, and wait for what it started */
async function choose(list: MenuItem[], id: string, deps: ProjectMenuDeps) {
  find(list, id).run();
  await vi.waitFor(() => expect(deps.changed).toHaveBeenCalled());
}

describe('a project’s workspace items (ATM-845)', () => {
  it('a project the workspace lists: Add to ▸ and Move to ▸ the others and New workspace…, then Remove from it…', () => {
    const { deps } = fake();
    const list = items(deps);
    expect(list.map((i) => [i.label, i.separated ?? false])).toEqual([
      ['Add to workspace', false],
      ['Move to workspace', false],
      ['Remove from Work…', true],
    ]);
    for (const sub of ['add-to', 'move-to'])
      expect(find(list, sub).items!.map((i) => [i.label, i.separated ?? false])).toEqual([
        ['default', false],
        ['home', false],
        ['New workspace…', true],
      ]);
  });

  it('Add to: added there, from here; nothing removed', async () => {
    const { deps, calls } = fake();
    await choose(items(deps), 'add-home', deps);
    expect(calls).toEqual(['add atm from work to home', 'refused null', 'changed']);
  });

  it('Move to: added there, then removed from here; a refused add removes nothing and says why', async () => {
    const { deps, calls } = fake();
    await choose(items(deps), 'move-default', deps);
    expect(calls).toEqual(['add atm from work to default', 'remove atm from work', 'refused null', 'changed']);
    const refusing = fake({ add: vi.fn(async () => ({ ok: false as const, message: 'locked' })) });
    await choose(items(refusing.deps), 'move-home', refusing.deps);
    expect(refusing.deps.remove).not.toHaveBeenCalled();
    expect(refusing.calls).toEqual(['refused locked', 'changed']);
  });

  it('New workspace… opens the screen’s new workspace; Remove from… the screen, asking, on this workspace', () => {
    const { deps, calls } = fake();
    const list = items(deps);
    find(list, 'add-new').run();
    find(list, 'move-new').run();
    find(list, 'remove').run();
    expect(calls).toEqual(['go /workspaces?draft', 'go /workspaces?draft', 'go /workspaces?w=work&remove=atm']);
    expect(deps.add).not.toHaveBeenCalled();
  });

  it('with no other workspace, only New workspace…, with no line before it', () => {
    const { deps } = fake({ workspaces: () => [{ id: 'work', projects: 1 }] });
    expect(find(items(deps), 'add-to').items!.map((i) => [i.label, i.separated ?? false])).toEqual([
      ['New workspace…', false],
    ]);
  });

  it('a project the workspace doesn’t list: Add it here, from the workspace that does', async () => {
    const { deps, calls } = fake();
    const list = items(deps, 'lfb');
    expect(list.map((i) => i.label)).toEqual(['Add lfb to Work']);
    await choose(list, 'add-here', deps);
    expect(calls).toEqual(['add lfb from home to work', 'refused null', 'changed']);
  });

  it('none listing it: says so, adds nothing', async () => {
    const { deps, calls } = fake({ findListing: vi.fn(async () => null) });
    await choose(items(deps, 'lfb'), 'add-here', deps);
    expect(deps.add).not.toHaveBeenCalled();
    expect(calls).toEqual(['refused No workspace lists lfb.', 'changed']);
  });

  it('a project on another machine (ATM-1039, ATM-1107): Copy path on it, then Remove from the workspace…', async () => {
    const { deps, calls } = fake();
    const list = items(deps, 'atm@box');
    expect(list.map((i) => [i.label, i.separated ?? false])).toEqual([
      ['Copy path on Build box', false],
      ['Remove from Work…', true],
    ]);
    find(list, 'copy-path').run();
    find(list, 'remove').run();
    expect(calls).toEqual(['copy /home/me/atm', 'go /workspaces?w=work&remove=atm%40box']);
    expect(deps.remove).not.toHaveBeenCalled();
  });

  it('a remote project whose folder there isn’t known yet: only Remove from the workspace…, with no line before it', () => {
    const { deps } = fake({ remote: () => ({ machineName: 'Build box', path: '' }) });
    expect(items(deps, 'atm@box').map((i) => [i.label, i.separated ?? false])).toEqual([['Remove from Work…', false]]);
  });
});
