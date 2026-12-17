import { describe, expect, it } from 'vitest';
import type { RemoteHome } from '../../src/lib/api/remote';
import type { RemoteProject } from '../../src/lib/load';
import {
  dropsInGroup,
  groupStep,
  machineHeader,
  machineIcon,
  moveGroupOf,
  rowDrop,
  wholeSources,
  withoutMachine,
} from '../../src/lib/row-groups';

// The page's remote projects: `<id>@<machine>`, in the machine's workspace `default` unless named `w:<id>@<machine>`;
// the machine `home` said it runs macOS, `box` hasn't said
const homeOf = (id: string): RemoteHome | undefined => {
  const match = /^(?:(\w+):)?(\w+)@(\w+)$/.exec(id);
  if (!match) return undefined;
  const [, workspace, project, machine] = match;
  const home: RemoteHome = { machine, machineName: machine.toUpperCase(), workspace: workspace ?? 'default', project };
  return machine === 'home' ? { ...home, machineOs: 'macos' } : home;
};
const remote = (machine: string, workspace: string, all: boolean): RemoteProject => ({
  machine,
  machineName: machine,
  workspace,
  all,
  id: null,
  name: null,
});
const local = moveGroupOf(homeOf, new Set());

describe('a header per machine (ATM-1092)', () => {
  const homes = ['a', 'b', 'x@box', 'y@box', 'w:z@box', 'p@home', '*'];

  it.each([
    [0, null, 'a local project: no header'],
    [1, null, 'a local project: no header'],
    [2, { id: 'box', name: 'BOX', icon: 'server' }, 'the first of a machine’s, under its name'],
    [3, null, 'the next of the same machine'],
    [4, null, 'another workspace of the same machine: the same header'],
    [5, { id: 'home', name: 'HOME', icon: 'apple' }, 'the first of another machine, with its system’s icon'],
    [6, null, 'All Projects'],
    [9, null, 'past the end'],
  ] as const)('row %i → %j (%s)', (index, header, why) => {
    expect(machineHeader(homes, index, homeOf), why).toEqual(header);
  });

  it('a remote project first: its header at the top', () => {
    expect(machineHeader(['x@box', 'a'], 0, homeOf)).toEqual({ id: 'box', name: 'BOX', icon: 'server' });
  });

  it.each([
    ['macos', 'apple'],
    ['windows', 'grid-2x2'],
    ['linux', 'square-terminal'],
    [undefined, 'server'],
  ] as const)('a machine running %s has the %s icon', (os, icon) => {
    expect(machineIcon(os)).toBe(icon);
  });

  it('a remote project’s name drops its machine, and only its own', () => {
    expect(withoutMachine('ATM @ build-box', 'build-box')).toBe('ATM');
    expect(withoutMachine('ATM @ home', 'build-box')).toBe('ATM @ home');
    expect(withoutMachine('ATM', 'build-box')).toBe('ATM');
  });
});

describe('the rows a row moves among (ATM-1092)', () => {
  it('local, its machine workspace’s, or none for All Projects and all of a workspace’s', () => {
    const whole = wholeSources([remote('box', 'work', true), remote('box', 'default', false)]);
    expect([...whole]).toEqual(['box work']);
    const groupOf = moveGroupOf(homeOf, whole);
    expect(groupOf('a')).toBe('local');
    expect(groupOf('x@box')).toBe('box default');
    expect(groupOf('w:z@box')).toBe('box w');
    expect(groupOf('work:z@box')).toBeNull();
    expect(groupOf('*')).toBeNull();
  });
});

describe('a row dropped (ATM-1092)', () => {
  // Local a, b; box's x, y; home's p
  const homes = ['a', 'b', 'x@box', 'y@box', 'p@home'];

  it.each([
    ['b', 0, { before: 'a' }, 'a local one up, before the first'],
    ['a', 2, { before: null }, 'a local one at its group’s end: last of the local ones'],
    ['y@box', 2, { before: 'x@box' }, 'a remote one before its machine’s first'],
    ['x@box', 4, { before: null }, 'a remote one at its machine’s end: last there'],
    ['a', 1, null, 'where it is: no move'],
    ['a', 0, null, 'before itself: no move'],
    ['a', 3, null, 'among another machine’s: refused'],
    ['x@box', 1, null, 'among the local ones: refused'],
    ['x@box', 5, null, 'past its machine’s, among another’s: refused'],
    ['gone', 0, null, 'a row not there'],
  ] as const)('%s at %i → %j (%s)', (id, at, to, why) => {
    expect(rowDrop(homes, id, at, local), why).toEqual(to);
    expect(dropsInGroup(homes, id, at, local), why).toBe(to !== null || (id === 'a' && (at === 0 || at === 1)));
  });

  it('a row that doesn’t move drops nowhere', () => {
    const groupOf = moveGroupOf(homeOf, new Set(['box default']));
    expect(rowDrop(homes, 'x@box', 3, groupOf)).toBeNull();
    expect(dropsInGroup(homes, 'x@box', 3, groupOf)).toBe(false);
  });
});

describe('a row moved a place with ⌥↑ or ⌥↓ (ATM-904, within its group: ATM-1092)', () => {
  const homes = ['a', 'b', 'c', '*'];

  it.each([
    ['b', -1, { before: 'a' }, 'up: before the one above'],
    ['c', -1, { before: 'b' }, 'the last one up'],
    ['a', 1, { before: 'c' }, 'down: before the one after the next'],
    ['b', 1, { before: null }, 'down to the last place: last'],
    ['a', -1, null, 'the first one up: nowhere'],
    ['c', 1, null, 'the last one down: nowhere (never past All Projects)'],
    ['*', -1, null, 'All Projects: keeps its place'],
    ['gone', 1, null, 'a row not there'],
  ] as const)('%s %i → %j (%s)', (home, step, to, why) => {
    expect(groupStep(homes, home, step, local), why).toEqual(to);
  });

  it('one project: nowhere to go', () => {
    expect(groupStep(['a'], 'a', 1, local)).toBeNull();
    expect(groupStep(['a'], 'a', -1, local)).toBeNull();
  });

  it.each([
    ['b', 1, null, 'the last local one down: not into a machine’s'],
    ['x@box', -1, null, 'a machine’s first up: not into the local ones'],
    ['x@box', 1, { before: null }, 'down within its machine: last there'],
    ['y@box', -1, { before: 'x@box' }, 'up within its machine'],
    ['y@box', 1, null, 'its machine’s last down: not into another’s'],
  ] as const)('%s %i → %j (%s)', (home, step, to, why) => {
    expect(groupStep(['a', 'b', 'x@box', 'y@box', 'p@home'], home, step, local), why).toEqual(to);
  });
});
