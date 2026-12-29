import { describe, expect, it, vi } from 'vitest';
import type { SearchFound } from '../../src/lib/load';
import { TaskSearch, type FindFn, type SearchScope } from '../../src/lib/task-search.svelte';
import type { Task } from '../../src/lib/types';

vi.mock('../../src/lib/load', () => ({ findTasks: vi.fn() }));

const task = (id: string, key?: string): Task => ({
  id,
  key,
  name: id,
  description: '',
  phase: 0,
  type: 'feature',
  status: 'todo',
});
const TASKS = [task('u-1', 'APP-1'), task('u-2', 'APP-2'), task('u-3', 'APP-3')];
const SCOPE: SearchScope = { project: 'p1', collection: 'tasks', archive: false };
const ids = (tasks: Task[]) => tasks.map((t) => t.id);
const found = (...ids: string[]): SearchFound => ({ ids: new Set(ids) });

function searchAnswering(answer: (archived: boolean) => SearchFound | Promise<SearchFound>) {
  const find = vi.fn<FindFn>(async (_project, _text, options) => answer(options?.archived ?? false));
  return { search: new TaskSearch(find), find };
}

describe('TaskSearch', () => {
  it('a blank text keeps every task and asks nothing', async () => {
    const { search, find } = searchAnswering(() => found());
    for (const text of ['', '   ']) {
      await search.ask(SCOPE, text);
      expect(search.matches(TASKS, text)).toBe(TASKS);
    }
    expect(find).not.toHaveBeenCalled();
  });

  it('keeps the tasks atm found, asking with the trimmed text and the collection', async () => {
    const { search, find } = searchAnswering(() => found('u-1', 'u-3'));
    await search.ask({ ...SCOPE, collection: 'inbox' }, ' config ');
    expect(find).toHaveBeenCalledExactlyOnceWith('p1', 'config', { collection: 'inbox' });
    expect(ids(search.matches(TASKS, 'config'))).toEqual(['u-1', 'u-3']);
    expect(search.refused).toBeNull();
  });

  it('with the archive loaded, keeps what atm found in either', async () => {
    const { search, find } = searchAnswering((archived) => (archived ? found('u-3') : found('u-1')));
    await search.ask({ ...SCOPE, archive: true }, 'config');
    expect(find).toHaveBeenCalledWith('p1', 'config', { collection: 'tasks', archived: true });
    expect(ids(search.matches(TASKS, 'config'))).toEqual(['u-1', 'u-3']);
  });

  it('a key or ID typed whole finds its task, whatever atm found', async () => {
    const { search } = searchAnswering(() => ({ refused: '"APP-2" searches for it as a phrase' }));
    await search.ask(SCOPE, 'app-2');
    expect(ids(search.matches(TASKS, 'app-2'))).toEqual(['u-2']);
    expect(ids(search.matches(TASKS, 'U-3'))).toEqual(['u-3']);
  });

  it('a text that isn’t a search keeps none and says why, the archive’s refusal too', async () => {
    for (const refusedBy of [false, true]) {
      const { search } = searchAnswering((archived) =>
        archived === refusedBy ? { refused: 'has ":"' } : found('u-1'),
      );
      await search.ask({ ...SCOPE, archive: true }, 'name:x');
      expect(search.matches(TASKS, 'name:x')).toEqual([]);
      expect(search.refused).toBe('has ":"');
    }
  });

  it('for a tab whose pages atm searches, only whether atm takes the text: no task asked, all kept (ATM-1359)', async () => {
    const { search, find } = searchAnswering(() => found());
    await search.ask({ ...SCOPE, archive: true }, ' config ', false);
    expect(find).toHaveBeenCalledExactlyOnceWith('p1', 'config', { collection: 'tasks', limit: 0 });
    expect([search.matches(TASKS, 'config'), search.refused]).toEqual([TASKS, null]);
    const refusing = searchAnswering(() => ({ refused: 'has ":"' }));
    await refusing.search.ask(SCOPE, 'name:x', false);
    expect([refusing.search.matches(TASKS, 'name:x'), refusing.search.refused]).toEqual([[], 'has ":"']);
    const later = searchAnswering(() => found('u-1'));
    await later.search.ask(SCOPE, 'config', false);
    await later.search.ask(SCOPE, 'config');
    expect(ids(later.search.matches(TASKS, 'config'))).toEqual(['u-1']);
    expect(later.find).toHaveBeenCalledTimes(2);
  });

  it('until its answer comes, what the last search found is kept; an earlier answer coming late is dropped', async () => {
    let answerFirst: (found: SearchFound) => void = () => {};
    const answers = [new Promise<SearchFound>((resolve) => (answerFirst = resolve)), Promise.resolve(found('u-2'))];
    const { search } = searchAnswering(() => answers.shift()!);
    expect(search.matches(TASKS, 'one')).toBe(TASKS);
    const first = search.ask(SCOPE, 'one');
    await search.ask(SCOPE, 'two');
    expect(ids(search.matches(TASKS, 'one'))).toEqual(['u-2']);
    answerFirst(found('u-1'));
    await first;
    expect(ids(search.matches(TASKS, 'two'))).toEqual(['u-2']);
  });

  it('a request that fails keeps what was found, and says so in the log', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const answers: (() => Promise<SearchFound>)[] = [
      async () => found('u-1'),
      async () => {
        throw new Error('HTTP 500');
      },
    ];
    const { search } = searchAnswering(() => answers.shift()!());
    await search.ask(SCOPE, 'one');
    await search.ask(SCOPE, 'two');
    expect(ids(search.matches(TASKS, 'two'))).toEqual(['u-1']);
    expect(error).toHaveBeenCalledWith('The search failed:', expect.any(Error));
    error.mockRestore();
  });

  it('cleared, the last answer is forgotten', async () => {
    const { search } = searchAnswering(() => ({ refused: 'has ":"' }));
    await search.ask(SCOPE, 'name:x');
    await search.ask(SCOPE, '');
    expect(search.refused).toBeNull();
    expect(search.matches(TASKS, 'other')).toBe(TASKS);
  });
});
