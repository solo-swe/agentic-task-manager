import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization, withFeature } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import ProjectSwitcher from '../../src/lib/shell/zoom/ProjectSwitcher.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import { summary } from './summary.helpers';

const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', async (actual) => ({ ...(await actual()), navigate }));
const opened = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/tab-actions', async (actual) => ({
  ...(await actual()),
  tabActions: () => ({ open: opened }),
}));

const waiting = (n: number) => ({ review: n, blocked_on_user: 0, together: 0, code_reviews: 0 });
const project = (i: number) => ({
  id: `p${i}`,
  name: `Project ${i}`,
  path: `/p/${i}`,
  missing: false,
  summary: summary({ needs_you: waiting(i === 2 ? 3 : 0) }),
});
const withProjects = (n: number) =>
  (dashboard.projects = Array.from({ length: n }, (_, i) => project(i + 1)) as unknown as typeof dashboard.projects);

const entries = (container: HTMLElement) =>
  [...container.querySelectorAll<HTMLElement>('#project-switcher > .switcher-entry[data-number]')].map((e) => [
    e.dataset.number,
    e.querySelector('.switcher-name')?.textContent,
    e.querySelector('.switcher-count')?.textContent ?? null,
  ]);

describe('ProjectSwitcher (ATM-1413)', () => {
  beforeEach(() => {
    navigate.mockClear();
    opened.mockClear();
    dashboard.layout = 'tab';
    customization.value = withFeature(defaultCustomization(), 'zoom_shell', true);
    dashboard.workspace = 'default';
    dashboard.address = '/projects/p1/kanban';
    withProjects(3);
  });
  afterEach(() => {
    customization.value = defaultCustomization();
    dashboard.projects = [];
    dashboard.address = '/';
  });

  it('All projects and each project, numbered, with what needs you; the current one marked; no … menu for three', () => {
    const { container } = render(ProjectSwitcher);
    expect(entries(container)).toEqual([
      ['0', 'All projects', '3'],
      ['1', 'Project 1', null],
      ['2', 'Project 2', '3'],
      ['3', 'Project 3', null],
    ]);
    expect(container.querySelector('#project-switcher [aria-current="page"]')).toHaveAttribute('data-number', '1');
    expect(container.querySelector('#project-switcher-more')).toBeNull();
  });

  it('a click goes to the entry’s address, the view kept; ⌘ or a middle click opens a new tab', async () => {
    const { container } = render(ProjectSwitcher);
    const second = container.querySelector<HTMLElement>('#project-switcher [data-number="2"]')!;
    expect(second).toHaveAttribute('href', '/projects/p2/kanban');
    await fireEvent.click(second);
    expect(navigate).toHaveBeenCalledWith('/projects/p2/kanban');
    await fireEvent.click(second, { metaKey: true });
    await fireEvent(second, new MouseEvent('auxclick', { button: 1, bubbles: true, cancelable: true }));
    expect(opened.mock.calls).toEqual([['/projects/p2/kanban'], ['/projects/p2/kanban']]);
    expect(navigate).toHaveBeenCalledTimes(1);
  });

  it('past five projects, the rest in the … menu, numbered on', async () => {
    withProjects(7);
    const { container } = render(ProjectSwitcher);
    expect(entries(container).map(([n]) => n)).toEqual(['0', '1', '2', '3', '4', '5']);
    const more = container.querySelector<HTMLElement>('#project-switcher-more')!;
    await fireEvent.keyDown(more, { key: 'Enter' });
    const menu = await waitFor(() => document.querySelector<HTMLElement>('#project-switcher-menu')!);
    const rows = [...menu.querySelectorAll<HTMLElement>('.switcher-row')];
    expect(rows.map((r) => [r.dataset.number, r.getAttribute('href')])).toEqual([
      ['6', '/projects/p6/kanban'],
      ['7', '/projects/p7/kanban'],
    ]);
  });

  it.each([
    [
      'its switch off (ATM-1415)',
      () => (customization.value = withFeature(customization.value, 'project_switcher', false)),
    ],
    ['one project', () => withProjects(1)],
    ['the workspace’s page', () => (dashboard.address = '/projects')],
    ['the Workspaces page', () => (dashboard.address = '/workspaces')],
  ])('hidden with %s', (_, arrange) => {
    arrange();
    const { container } = render(ProjectSwitcher);
    expect(container.querySelector('#project-switcher')).toBeNull();
  });
});
