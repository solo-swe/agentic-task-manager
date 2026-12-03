import { describe, expect, it, vi } from 'vitest';
import { workspaceItems, type WorkspaceMenuDeps } from '../../src/lib/workspaces/workspace-menu';

// A workspace's right-click items (lib/workspaces/workspace-menu.ts, ATM-884), on stand-ins that record what they did

function deps(ids = ['default', 'work', 'home']) {
  const calls: string[] = [];
  const d: WorkspaceMenuDeps = {
    ids: () => ids,
    screen: vi.fn((id: string, deleting: boolean) => void calls.push(`screen ${id}${deleting ? ' deleting' : ''}`)),
    move: vi.fn((id: string, order: { before: string | null }) => void calls.push(`move ${id} before ${order.before}`)),
  };
  return { d, calls };
}
const labels = (items: ReturnType<typeof workspaceItems>) =>
  items.map((i) => `${i.separated ? '— ' : ''}${i.label}${i.disabled ? ' (off)' : ''}`);

describe('workspaceItems', () => {
  it('Edit, Move left / right (off at the ends), then Delete apart; default has no Delete', () => {
    const { d } = deps();
    expect(labels(workspaceItems('work', d))).toEqual([
      'Edit workspace…',
      'Move left',
      'Move right',
      '— Delete workspace…',
    ]);
    expect(labels(workspaceItems('home', d))).toEqual([
      'Edit workspace…',
      'Move left',
      'Move right (off)',
      '— Delete workspace…',
    ]);
    expect(labels(workspaceItems('default', d))).toEqual(['Edit workspace…', 'Move left (off)', 'Move right']);
    // The only one: neither move
    expect(labels(workspaceItems('default', deps(['default']).d))).toEqual([
      'Edit workspace…',
      'Move left (off)',
      'Move right (off)',
    ]);
  });

  it('each does what it says: the screen on it, a move a place along, the screen asking to delete it', () => {
    const { d, calls } = deps();
    const run = (id: string, item: string) =>
      workspaceItems(id, d)
        .find((i) => i.id === item)!
        .run();
    run('home', 'edit');
    run('home', 'left');
    run('default', 'right');
    run('work', 'delete');
    expect(calls).toEqual(['screen home', 'move home before work', 'move default before home', 'screen work deleting']);
    // A move off the end does nothing
    run('home', 'right');
    expect(calls).toHaveLength(4);
  });

  it('a workspace the order doesn’t have (deleted meanwhile): no items', () => {
    expect(workspaceItems('gone', deps().d)).toEqual([]);
  });
});
