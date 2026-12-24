import { describe, expect, it } from 'vitest';
import {
  compareTasks,
  findTask,
  foreignAddress,
  isUuid,
  keyOf,
  movedFrom,
  ownKey,
  parseRef,
  refView,
  shortId,
  taskLabel,
} from '../../src/lib/keys';
import type { Task } from '../../src/lib/types';

const UUID_A = '0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b';
const UUID_B = '0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5c';
const UUID_C = '0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5d';

function task(fields: Partial<Task> & { id: string }): Task {
  return { name: fields.id, type: 'feature', status: 'todo', phase: 1, description: '', ...fields } as Task;
}

const a = task({ id: UUID_A, key: 'ATM-2', number: 2, name: 'Two' });
const b = task({ id: UUID_B, key: 'ATM-10', number: 10, name: 'Ten', aliases: ['ATM-7'] });
const c = task({ id: UUID_C, key: 'ATM-3', number: 3, name: 'Three' });
const META = { key: 'ATM', key_history: ['T'] };
const maps = (...tasks: Task[]) => [new Map(tasks.map((t) => [t.id, t]))];

describe('taskLabel and movedFrom', () => {
  it('shows the key when there is one, else the ID: plain (ADR-009)', () => {
    expect(taskLabel(a)).toBe('ATM-2');
    expect(taskLabel(b)).toBe('ATM-10');
    expect(taskLabel(task({ id: 'T-001' }))).toBe('T-001');
    expect(taskLabel({ id: 'T-1', key: '' })).toBe('T-1');
  });

  it('the keys a task had before a merge moved its number: its aliases under the project’s key, any case', () => {
    expect(movedFrom(b, 'ATM')).toEqual(['ATM-7']);
    expect(movedFrom({ aliases: ['atm-4', 'T-P1-03', 'T-12', 'ATMX-1', 'ATM-'] }, 'ATM')).toEqual(['atm-4']);
    expect(movedFrom(a, 'ATM')).toEqual([]);
    // No project key: no moves
    expect(movedFrom(b, undefined)).toEqual([]);
    // The key is matched as text, not as a pattern
    expect(movedFrom({ aliases: ['A.B-3'] }, 'A.B')).toEqual(['A.B-3']);
    expect(movedFrom({ aliases: ['AxB-3'] }, 'A.B')).toEqual([]);
  });

  it('spreads a key only when there is one', () => {
    expect(keyOf(a)).toEqual({ key: 'ATM-2' });
    expect(keyOf(task({ id: 'T-1' }))).toEqual({});
  });
});

describe('compareTasks', () => {
  it('orders by number with task keys, not by UUID', () => {
    expect([b, c, a].sort(compareTasks).map(taskLabel)).toEqual(['ATM-2', 'ATM-3', 'ATM-10']);
  });

  it('orders IDs naturally before task keys', () => {
    const ids = ['T-10', 'T-2', 'T-1'].map((id) => task({ id }));
    expect(ids.sort(compareTasks).map((t) => t.id)).toEqual(['T-1', 'T-2', 'T-10']);
  });
});

describe('findTask', () => {
  const tasks = maps(a, b, c);

  it('finds a task by its UUID, in any case', () => {
    expect(findTask(UUID_A, tasks, META)).toBe(a);
    expect(findTask(UUID_A.toUpperCase(), tasks, META)).toBe(a);
  });

  it('finds a task by its key, in any case', () => {
    expect(findTask('ATM-10', tasks, META)).toBe(b);
    expect(findTask('atm-3', tasks, META)).toBe(c);
    expect(findTask(' ATM-2 ', tasks, META)).toBe(a);
  });

  it('a key with the ~ an older atm printed finds its task; a ~ alone, nothing', () => {
    expect(findTask('~ATM-10', tasks, META)).toBe(b);
    expect(findTask(' ~atm-3 ', tasks, META)).toBe(c);
    expect(findTask('~', tasks, META)).toBeUndefined();
  });

  it('finds a task by a key with an earlier prefix', () => {
    expect(findTask('T-3', tasks, META)).toBe(c);
    expect(findTask('t-10', tasks, META)).toBe(b);
  });

  it('finds a task by its alias, and a current key wins over it', () => {
    expect(findTask('ATM-7', tasks, META)).toBe(b);
    const seven = task({ id: '0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5e', key: 'ATM-7', number: 7 });
    expect(findTask('ATM-7', maps(a, b, seven), META)).toBe(seven);
  });

  it('finds nothing for another prefix, an unknown number or nothing', () => {
    expect(findTask('LFB-2', tasks, META)).toBeUndefined();
    expect(findTask('ATM-99', tasks, META)).toBeUndefined();
    expect(findTask('', tasks, META)).toBeUndefined();
  });

  it('looks in the archive after the working tasks', () => {
    const old = task({ id: '0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a60', key: 'ATM-1', number: 1 });
    expect(findTask('ATM-1', [new Map([[a.id, a]]), new Map([[old.id, old]])], META)).toBe(old);
  });

  it('matches an ID exactly before task keys', () => {
    const legacy = maps(task({ id: 'T-001' }), task({ id: 'T-002' }));
    expect(findTask('T-001', legacy, undefined)?.id).toBe('T-001');
    expect(findTask('t-001', legacy, undefined)).toBeUndefined();
    expect(findTask('T-1', legacy, {})).toBeUndefined();
  });
});

describe('ownKey', () => {
  it('this project’s key or an earlier one with a number, any case, an old draft mark too', () => {
    const meta = { key: 'ATM', key_history: ['OLD'] };
    for (const key of ['ATM-12', 'atm-12', '~ATM-12', 'OLD-3', ' ATM-1 ']) expect(ownKey(key, meta), key).toBe(true);
    for (const key of ['SDB-12', 'ATM-', 'ATM12', 'ATM-x', '', UUID_A, `3f2a9c1e:${UUID_A}`])
      expect(ownKey(key, meta), key).toBe(false);
  });

  it('before task keys, an ID (T-12) in a project without a key', () => {
    expect(ownKey('T-12', undefined)).toBe(true);
    expect(ownKey('T-12', {})).toBe(true);
    expect(ownKey('ATM-12', {})).toBe(false);
    expect(ownKey('T-12', { key: 'ATM' })).toBe(false);
  });
});

describe('references', () => {
  it('reads another project’s reference, and this project’s as it is', () => {
    expect(parseRef(`3F2A9C1E:${UUID_A}`)).toEqual({ project: '3f2a9c1e', id: UUID_A });
    expect(parseRef(UUID_A)).toEqual({ project: null, id: UUID_A });
    expect(parseRef('T-001')).toEqual({ project: null, id: 'T-001' });
  });

  it('shortens a UUID only', () => {
    expect(isUuid(UUID_A)).toBe(true);
    expect(shortId(UUID_A)).toBe('0190a1b2');
    expect(shortId('T-001')).toBe('T-001');
  });

  const own = (id: string) => [a, b, c].find((t) => t.id === id);

  it('shows this project’s task by its key', () => {
    expect(refView(UUID_A, own)).toEqual({ label: 'ATM-2', task: a });
    expect(refView(UUID_B, own)).toEqual({ label: 'ATM-10', task: b });
    expect(refView('T-009', own)).toEqual({ label: 'T-009' });
    expect(refView('0190a1b2-0000-7000-8000-000000000000', own).label).toBe('0190a1b2');
  });

  it('shows another project’s task by its key once its tasks are loaded', () => {
    const lfb = task({ id: UUID_C, key: 'LFB-5', number: 5, name: 'Library' });
    const view = refView(`3f2a9c1e:${UUID_C}`, own, [{ id: '3f2a9c1e', name: 'Lib', tasks: [lfb] }]);
    expect(view).toEqual({
      label: 'LFB-5',
      task: lfb,
      project: '3f2a9c1e',
      tip: 'Library (a task of Lib)',
    });
  });

  describe('as the server found it there (T-549)', () => {
    const ref = `3f2a9c1e:${UUID_C}`;
    const places = [
      { workspace: 'work', project: 'lib-w' },
      { workspace: 'default', project: '3f2a9c1e' },
    ];
    const found = {
      project: '3f2a9c1e',
      project_name: 'Lib',
      places,
      found: true,
      name: 'Library',
      status: 'in_progress',
      kind: 'active',
      archived: false,
      key: 'LFB-5',
      ambiguous: false,
    };
    const view = (f: object | undefined, workspace?: string) =>
      refView(ref, own, [], (r) => (r === ref ? (f as never) : undefined), workspace);

    it('by its key, status and kind there, with the address that opens it in its project', () => {
      expect(view(found)).toEqual({
        label: 'LFB-5',
        project: '3f2a9c1e',
        tip: 'Library (a task of Lib)',
        found: { name: 'Library', status: 'in_progress', kind: 'active' },
        address: '/projects/3f2a9c1e?task=LFB-5',
      });
      // In another workspace that lists it, there
      expect(view(found, 'work').address).toBe('/w/work/projects/lib-w?task=LFB-5');
    });

    it('by its UUID when its key is ambiguous, or its project has no keys; an unknown kind is none', () => {
      const ambiguous = view({ ...found, ambiguous: true, kind: 'odd' });
      expect(ambiguous).toMatchObject({
        label: '0190a1b2',
        address: `/projects/3f2a9c1e?task=${UUID_C}`,
      });
      expect(ambiguous.found?.kind).toBeUndefined();
      expect(view({ ...found, key: undefined }).label).toBe('Lib:0190a1b2');
      expect(view({ ...found, places: [] }).address).toBeUndefined();
    });

    it('says why it can’t be found: no such task there, or no such project registered; no address', () => {
      const missing = view({ project: '3f2a9c1e', project_name: 'Lib', places, found: false, reason: 'missing' });
      expect(missing).toMatchObject({ label: 'Lib:0190a1b2', missing: 'no such task in Lib' });
      expect(missing.address).toBeUndefined();
      expect(missing.found).toBeUndefined();
      expect(view({ project: '3f2a9c1e', found: false, reason: 'unregistered' })).toMatchObject({
        label: '3f2a9c1e:0190a1b2',
        missing: "its project isn't in your workspaces (or is gone)",
      });
    });
  });

  it('builds another project’s address in the workspace shown, else the first that lists it', () => {
    const found = { project: 'x', found: true, places: [{ workspace: 'w2', project: 'x' }] };
    expect(foreignAddress(found, 'LFB-5', 'default')).toBe('/w/w2/projects/x?task=LFB-5');
    expect(foreignAddress({ ...found, places: [] }, 'LFB-5', 'default')).toBeNull();
  });

  it('shows another project’s task in short when it isn’t loaded, and says so', () => {
    expect(refView(`3f2a9c1e:${UUID_C}`, own, [{ id: '3f2a9c1e', name: 'Lib' }])).toEqual({
      label: 'Lib:0190a1b2',
      project: '3f2a9c1e',
      tip: "A task of another project (Lib) that isn't loaded here",
    });
    expect(refView(`3f2a9c1e:${UUID_C}`, own)).toMatchObject({
      label: '3f2a9c1e:0190a1b2',
      tip: "A task of another project (3f2a9c1e) that isn't loaded here",
    });
  });
});
