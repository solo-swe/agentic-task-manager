import { describe, expect, it } from 'vitest';
import { defaultCustomization, everything, withFeature } from '../../src/lib/customization';
import { levelTiles, tileLine } from '../../src/lib/level-tiles';
import { emptyBoard, summary } from './summary.helpers';

const board = (todo: number, active: number, review: number) => {
  const b = emptyBoard();
  b.todo.count = todo;
  b.active.count = active;
  b.review.count = review;
  return b;
};
const A = summary({
  total: 10,
  done: 4,
  board: board(3, 2, 1),
  needs_you: { review: 0, blocked_on_user: 0, together: 0, code_reviews: 2 },
  inbox: { open: 5, questions: 0 },
  agents_working: 1,
  completions_14d: [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2],
});
const B = summary({ total: 10, done: 6, board: board(1, 0, 0), agents_working: 2 });

describe('a tile’s line: what its view holds (ATM-1393)', () => {
  it.each([
    ['kanban', [A], '3 to do · 2 in progress · 1 in review'],
    ['board', [A, B], '4 to do · 2 in progress · 1 in review'],
    ['project', [A], '40% done'],
    ['projects', [A, B], '50% done'],
    ['project', [summary()], 'No tasks yet'],
    ['reviews', [A], '2 waiting for you'],
    ['inbox', [A], '5 open'],
    ['agents', [A], '1 agent working'],
    ['agents', [A, B], '3 agents working'],
    ['progress', [A], '3 done in 14 days'],
    ['timeline', [A], '0 active sprints'],
  ])('%s', (view, summaries, line) => {
    expect(tileLine(view, summaries)).toBe(line);
  });

  it('the tasks’ views count the active sprint’s board when there is one, as the project’s card does', () => {
    const sprint = summary({ board: board(9, 9, 9), board_active_sprint: board(1, 2, 0) });
    expect(tileLine('kanban', [sprint])).toBe('1 to do · 2 in progress · 0 in review');
  });

  it('none for a view the summaries don’t say anything of', () => {
    expect(tileLine('documents', [A])).toBeNull();
  });
});

describe('a level’s tiles', () => {
  it('one per tab the customization shows, in its order, each opening its view', () => {
    const tiles = levelTiles('default', { kind: 'project', id: 'atm' }, defaultCustomization(), [A]);
    expect(tiles.map((t) => [t.view, t.label, t.address])).toEqual([['kanban', 'Kanban', '/projects/atm/kanban']]);
  });

  it('a feature turned off leaves its tab out', () => {
    const c = withFeature(everything(), 'inbox', false);
    const views = levelTiles('default', { kind: 'project', id: 'atm' }, c, [A]).map((t) => t.view);
    expect(views).not.toContain('inbox');
    expect(views).toContain('kanban');
  });

  it('All projects’: its tabs, in a workspace’s addresses, the Overview’s its own under the level (ATM-1409)', () => {
    const tiles = levelTiles('home', { kind: 'all' }, everything(), [A, B]);
    expect(tiles[0]).toMatchObject({ view: 'projects', address: '/w/home/all/projects', line: '50% done' });
    expect(tiles.find((t) => t.view === 'board')?.address).toBe('/w/home/board');
  });
});
