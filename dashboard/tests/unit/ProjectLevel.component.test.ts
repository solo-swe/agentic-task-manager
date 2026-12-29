import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization, everything } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import { rememberTab } from '../../src/lib/project-tabs';
import ProjectLevel from '../../src/lib/shell/zoom/ProjectLevel.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import { summary } from './summary.helpers';

const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', async (actual) => ({ ...(await actual()), navigate }));

const tiles = (container: HTMLElement) =>
  [...container.querySelectorAll<HTMLAnchorElement>('#project-level .level-tile')].map((t) => t.dataset.view);

describe('ProjectLevel (ATM-1393)', () => {
  beforeEach(() => {
    navigate.mockClear();
    customization.value = everything();
    dashboard.projects = [
      { id: 'atm', name: 'atm', path: '/a', missing: false, summary: summary({ total: 4, done: 1 }) },
      { id: 'sdb', name: 'sidedb', path: '/b', missing: false, summary: summary({ total: 4, done: 3 }) },
    ] as unknown as typeof dashboard.projects;
  });
  afterEach(() => {
    customization.value = defaultCustomization();
    dashboard.projects = [];
  });

  it('a project’s views as tiles, each saying what is in it from its own summary; the one last shown outlined', () => {
    rememberTab('atm', 'list');
    const { container } = render(ProjectLevel, { workspace: 'default', scope: { kind: 'project', id: 'atm' } });
    expect(tiles(container)).toContain('kanban');
    expect(container.querySelector('[data-view="project"] .level-tile-line')).toHaveTextContent('25% done');
    expect(container.querySelector('.level-tile.last')?.getAttribute('data-view')).toBe('list');
  });

  it('All projects’: every project’s summaries together', () => {
    const { container } = render(ProjectLevel, { workspace: 'default', scope: { kind: 'all' } });
    expect(container.querySelector('[data-view="projects"] .level-tile-line')).toHaveTextContent('50% done');
  });

  it('a click opens the view in this tab', async () => {
    const { container } = render(ProjectLevel, { workspace: 'default', scope: { kind: 'project', id: 'atm' } });
    await fireEvent.click(container.querySelector('[data-view="kanban"]')!);
    expect(navigate).toHaveBeenCalledWith('/projects/atm/kanban');
  });
});
