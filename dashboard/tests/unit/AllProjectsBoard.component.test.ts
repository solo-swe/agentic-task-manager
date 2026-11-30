import { render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import AllProjectsBoard from '../../src/lib/overview/AllProjectsBoard.svelte';
import { BOARD_COLUMNS } from '../../src/lib/allboard';
import type { BoardCard, BoardColumnId, ProjectEntry } from '../../src/lib/load';
import { projectColor, projectColors } from '../../src/lib/project-colors';
import { dashboard } from '../../src/lib/state.svelte';
import { emptyBoard, summary } from './summary.helpers';

const card = (id: string): BoardCard => ({ id, name: id, type: 'feature', sprint: null, priority: 'P2', labels: [] });

function project(id: string, columns: Partial<Record<BoardColumnId, BoardCard[]>>): ProjectEntry {
  const board = emptyBoard();
  for (const { id: c } of BOARD_COLUMNS) board[c] = { count: (columns[c] ?? []).length, cards: columns[c] ?? [] };
  return { id, name: `Project ${id}`, path: `/${id}`, missing: false, summary: summary({ board }) };
}

const projects = [project('alpha', { todo: [card('A-1')] }), project('beta', { active: [card('B-1')] })];
const colorOf = (el: Element) => (el as HTMLElement).style.getPropertyValue('--project-color');

// ATM-795: each project's cards marked with its colour, a legend naming them
describe('the All projects board: a colour per project', () => {
  beforeEach(() => {
    dashboard.boardGroupByProject = false;
    dashboard.boardScope = 'all';
    dashboard.projectColorPicks = {};
  });
  afterEach(() => (dashboard.projectColorPicks = {}));

  it('each card carries its project’s colour, its chip’s monogram too; two projects, two colours', () => {
    const { container } = render(AllProjectsBoard, { projects });
    const expected = projectColors(['alpha', 'beta'], {});
    const a = container.querySelector('.board-card[data-project="alpha"]')!;
    const b = container.querySelector('.board-card[data-project="beta"]')!;
    expect(colorOf(a)).toBe(projectColor(expected.get('alpha')!));
    expect(colorOf(b)).toBe(projectColor(expected.get('beta')!));
    expect(colorOf(a)).not.toBe(colorOf(b));
    const monogram = a.querySelector('.project-logo') as HTMLElement;
    expect(monogram.style.getPropertyValue('--monogram-color')).toBe(colorOf(a));
  });

  it('the legend names each project on the board with its colour; one project alone needs none', () => {
    const { container } = render(AllProjectsBoard, { projects });
    const items = [...container.querySelectorAll('#board-legend .board-legend-item')];
    expect(items.map((i) => i.textContent?.trim())).toEqual(['Project alpha', 'Project beta']);
    const swatch = items[0].querySelector('.board-legend-swatch')!;
    expect(colorOf(swatch)).toBe(colorOf(container.querySelector('.board-card[data-project="alpha"]')!));
    const alone = render(AllProjectsBoard, { projects: [projects[0]] }).container;
    expect(alone.querySelector('#board-legend')).toBeNull();
  });

  it('a colour picked is the project’s, kept for the next time; its own again when that is picked', async () => {
    const { container } = render(AllProjectsBoard, { projects });
    dashboard.pickProjectColor('alpha', 5);
    await tick();
    expect(colorOf(container.querySelector('.board-card[data-project="alpha"]')!)).toBe(projectColor(5));
    expect(JSON.parse(localStorage.getItem('atm-dashboard') ?? '{}').projectColors).toEqual({ alpha: 5 });
    dashboard.pickProjectColor('alpha', null);
    expect(dashboard.projectColorPicks).toEqual({});
  });
});
