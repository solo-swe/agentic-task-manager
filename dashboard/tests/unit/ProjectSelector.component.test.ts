import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import ProjectSelector from '../../src/lib/shell/ProjectSelector.svelte';
import type { ProjectEntry, ProjectSummary } from '../../src/lib/load';
import { dashboard } from '../../src/lib/state.svelte';
import { summary as fullSummary } from './summary.helpers';

const summary = (percent: number, review = 0, blocked = 0): ProjectSummary =>
  fullSummary({
    total: 10,
    done: percent / 10,
    percent,
    needs_you: { review, blocked_on_user: blocked, together: 0, code_reviews: 0 },
  });
const project = (id: string, name: string, s: ProjectSummary | null, missing = false): ProjectEntry => ({
  id,
  name,
  path: `/work/${id}`,
  missing,
  summary: s,
});

describe('ProjectSelector', () => {
  beforeEach(() => {
    dashboard.projects = [
      project('a', 'Alpha', summary(40, 1)),
      project('b', 'Beta', summary(90, 0, 2)),
      project('c', 'Gone', null, true),
    ];
    dashboard.route = { page: 'project', id: 'a' };
  });
  afterEach(() => history.replaceState(null, '', '/'));

  it('badges what needs you in the other projects only', () => {
    const { container } = render(ProjectSelector);
    expect(container.querySelector('#other-projects-need')).toHaveTextContent('2');
    expect(container.querySelector('#project-selector')).toHaveAttribute(
      'aria-label',
      'Switch project (2 tasks in other projects need you)',
    );
  });

  it('opens a list, the app’s Projects rows (ATM-904): each project in the workspace’s order with its progress, then All Projects; a gone one is listed but disabled', async () => {
    const { container } = render(ProjectSelector);
    await fireEvent.click(container.querySelector('#project-selector')!);
    const options = [...container.querySelectorAll('[role=option]')];
    expect(options.map((o) => o.textContent?.trim().split('\n')[0])).toEqual([
      'Alpha',
      'Beta',
      'Gone not found',
      'All Projects',
    ]);
    expect(container.querySelector('[data-id="overview"]')).toHaveClass('all');
    expect(container.querySelector('[data-id="a"]')).toHaveAttribute('aria-selected', 'true');
    expect(container.querySelector('[data-id="c"]')).toHaveAttribute('aria-disabled', 'true');
    expect(container.querySelector('[data-id="b"] .project-option-fill')).toHaveStyle('width: 90%');
    expect(container.querySelector('[data-id="a"] .project-option-dot')).not.toBeNull();
  });

  it('ends with the projects: the Workspaces screen is the ⋯ menu’s (ATM-964)', async () => {
    const { container } = render(ProjectSelector);
    await fireEvent.click(container.querySelector('#project-selector')!);
    const menu = container.querySelector('#project-menu')!;
    expect(menu.lastElementChild).toHaveAttribute('id', 'project-options');
    expect(menu).not.toHaveTextContent('Workspaces');
  });

  it('typing filters; Enter opens the active project’s address', async () => {
    const { container } = render(ProjectSelector);
    await fireEvent.click(container.querySelector('#project-selector')!);
    const filter = container.querySelector('#project-filter') as HTMLInputElement;
    await fireEvent.input(filter, { target: { value: 'bet' } });
    expect([...container.querySelectorAll('[role=option]')].map((o) => o.getAttribute('data-id'))).toEqual(['b']);
    await fireEvent.keyDown(filter, { key: 'Enter' });
    expect(location.pathname).toBe('/projects/b');
    // Bits UI's popover (T-431) closes once its layer has let go of the page
    await vi.waitFor(() => expect(container.querySelector('#project-menu')).toBeNull());
  });

  it('the highlight starts on the current project and the arrows move it, the filter naming it (Bits UI Combobox, ATM-745)', async () => {
    const { container } = render(ProjectSelector);
    await fireEvent.click(container.querySelector('#project-selector')!);
    const filter = container.querySelector('#project-filter')!;
    const highlighted = () => container.querySelector('[data-highlighted]')?.getAttribute('data-id');
    await vi.waitFor(() => expect(highlighted()).toBe('a'));
    expect(filter).toHaveAttribute('role', 'combobox');
    expect(filter).toHaveAttribute('aria-activedescendant', 'project-option-a');
    await fireEvent.keyDown(filter, { key: 'ArrowDown' });
    expect(highlighted()).toBe('b');
    expect(filter).toHaveAttribute('aria-activedescendant', 'project-option-b');
    // The gone project is passed over: the next is All Projects
    await fireEvent.keyDown(filter, { key: 'ArrowDown' });
    expect(highlighted()).toBe('overview');
    // The current project stays the selected one whatever is highlighted
    expect(container.querySelector('[data-id="a"]')).toHaveAttribute('aria-selected', 'true');
    expect(container.querySelector('[data-id="overview"]')).toHaveAttribute('aria-selected', 'false');
  });

  it('a workspace of one project has no All Projects (CR-279)', async () => {
    dashboard.projects = [project('a', 'Alpha', summary(40))];
    const { container } = render(ProjectSelector);
    await fireEvent.click(container.querySelector('#project-selector')!);
    expect([...container.querySelectorAll('[role=option]')].map((o) => o.getAttribute('data-id'))).toEqual(['a']);
  });

  it('All Projects goes to the overview; typing its name finds it (T-274)', async () => {
    const { container } = render(ProjectSelector);
    await fireEvent.click(container.querySelector('#project-selector')!);
    await fireEvent.input(container.querySelector('#project-filter')!, { target: { value: 'all p' } });
    expect([...container.querySelectorAll('[role=option]')].map((o) => o.getAttribute('data-id'))).toEqual([
      'overview',
    ]);
    // A click as the browser sends it: Bits UI's Combobox selects on the pointer's events (ATM-745)
    const overview = container.querySelector('[data-id="overview"]')!;
    await fireEvent.pointerDown(overview, { pointerType: 'mouse' });
    await fireEvent.pointerUp(overview, { pointerType: 'mouse' });
    await fireEvent.click(overview);
    expect(location.pathname).toBe('/projects');
  });
});
