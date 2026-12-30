import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization, withFeature } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import ProjectSwitcher from '../../src/lib/shell/zoom/ProjectSwitcher.svelte';
import { SwitcherPlacement, switcherPlaceOf, switcherPlacement } from '../../src/lib/shell/zoom/switcher.svelte';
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

  it('All projects and each project, numbered, no count even where something needs you (Needs you’s, ATM-1411); the current one marked; no … menu for three', () => {
    const { container } = render(ProjectSwitcher);
    expect(entries(container)).toEqual([
      ['0', 'All projects', null],
      ['1', 'Project 1', null],
      ['2', 'Project 2', null],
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

  describe('its place (ATM-1420)', () => {
    beforeEach(() => switcherPlacement.set({ dock: 'bottom', x: 0.5 }));
    afterEach(() => switcherPlacement.set({ dock: 'bottom', x: 0.5 }));

    it('docked into the bar: there and not over the page, kept for the window; undocked, back at the bottom’s center', async () => {
      const bottom = render(ProjectSwitcher);
      const bar = render(ProjectSwitcher, { docked: true });
      expect(bar.container.querySelector('#project-switcher')).toBeNull();
      await fireEvent.click(bottom.container.querySelector('#project-switcher-dock')!);
      expect(bottom.container.querySelector('#project-switcher')).toBeNull();
      expect(bar.container.querySelector('#project-switcher.docked')).not.toBeNull();
      expect(bar.container.querySelector('#project-switcher-grip')).toBeNull();
      expect(entries(bar.container).map(([n]) => n)).toEqual(['0', '1', '2', '3']);
      expect(JSON.parse(sessionStorage.getItem('atm-switcher-place')!)).toEqual({ dock: 'bar' });
      expect(new SwitcherPlacement().place).toEqual({ dock: 'bar' });
      await fireEvent.click(bar.container.querySelector('#project-switcher-dock')!);
      expect(bar.container.querySelector('#project-switcher')).toBeNull();
      expect(bottom.container.querySelector('#project-switcher')).toHaveStyle({ left: '50%' });
    });

    it('dragged by its grip along the bottom, kept at the side it was dropped, within the window', async () => {
      const { container } = render(ProjectSwitcher);
      const grip = container.querySelector<HTMLElement>('#project-switcher-grip')!;
      const bar = container.querySelector<HTMLElement>('#project-switcher')!;
      const center = window.innerWidth / 2;
      bar.getBoundingClientRect = () => ({ left: center - 100, width: 200 }) as DOMRect;
      const pressed = center - 80;
      await fireEvent.pointerDown(grip, { pointerId: 1, button: 0, clientX: pressed });
      await fireEvent.pointerMove(grip, { pointerId: 1, clientX: pressed + 2 });
      await fireEvent.pointerUp(grip, { pointerId: 1 });
      expect(switcherPlacement.place).toEqual({ dock: 'bottom', x: 0.5 });
      await fireEvent.pointerDown(grip, { pointerId: 1, button: 0, clientX: pressed });
      await fireEvent.pointerMove(grip, { pointerId: 1, clientX: window.innerWidth / 4 - 80 });
      await fireEvent.pointerUp(grip, { pointerId: 1 });
      await fireEvent.pointerMove(grip, { pointerId: 1, clientX: window.innerWidth });
      expect(switcherPlacement.place).toEqual({ dock: 'bottom', x: 0.25 });
      expect(container.querySelector('#project-switcher')).toHaveStyle({ left: '25%' });
      expect(new SwitcherPlacement().place).toEqual({ dock: 'bottom', x: 0.25 });
    });

    it.each([
      [{}, { dock: 'bottom', x: 0.5 }],
      [{ dock: 'bar' }, { dock: 'bar' }],
      [
        { dock: 'bottom', x: 0.8 },
        { dock: 'bottom', x: 0.8 },
      ],
      [
        { dock: 'bottom', x: 3 },
        { dock: 'bottom', x: 0.5 },
      ],
      [
        { dock: 'bottom', x: '0.2' },
        { dock: 'bottom', x: 0.5 },
      ],
      [{ dock: 'side' }, { dock: 'bottom', x: 0.5 }],
    ])('a kept place %j reads as %j', (stored, place) => {
      expect(switcherPlaceOf(stored)).toEqual(place);
    });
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
