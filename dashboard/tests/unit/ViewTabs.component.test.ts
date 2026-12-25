import { fireEvent, render } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import ViewTabs from '../../src/lib/shell/ViewTabs.svelte';
import {
  ALL_TABS,
  OVERVIEW_ICONS,
  OVERVIEW_LABELS,
  PROJECT_TABS,
  VIEW_ICONS,
  VIEW_LABELS,
  type ViewId,
} from '../../src/lib/tabs';

const projectTabs = PROJECT_TABS.map((id) => ({ id, label: VIEW_LABELS[id], icon: VIEW_ICONS[id] }));
const names = (container: HTMLElement) =>
  [...container.querySelectorAll('[role=tab]')].map((b) => b.textContent?.trim());
const show = (props: Partial<{ views: typeof projectTabs; current: ViewId; onselect: (v: ViewId) => void }> = {}) =>
  render(ViewTabs<ViewId>, {
    views: projectTabs,
    current: 'kanban',
    onselect: () => {},
    idPrefix: 'tab-',
    panel: (id: ViewId) => `panel-${id}`,
    label: 'Project',
    ...props,
  });

describe('ViewTabs', () => {
  it('a project’s ten views in one row, Kanban first; the current one selected and the only one in the tab order', () => {
    const { container } = show({ current: 'list' });
    expect(names(container)).toEqual([
      'Kanban',
      'Task List',
      'Dependencies',
      'Overview',
      'Inbox',
      'Code Reviews',
      'Documents',
      'Timeline',
      'Progress',
      'Agents',
    ]);
    const selected = container.querySelector('[aria-selected=true]')!;
    expect(selected.id).toBe('tab-list');
    expect(selected).toHaveAttribute('aria-controls', 'panel-list');
    expect([...container.querySelectorAll('[role=tab]')].filter((b) => b.getAttribute('tabindex') === '0')).toEqual([
      selected,
    ]);
    expect(container.querySelectorAll('[role=tablist]')).toHaveLength(1);
  });

  it('All projects’: Overview first, then the Omniboard and Task List', () => {
    const views = ALL_TABS.map((id) => ({ id, label: OVERVIEW_LABELS[id], icon: OVERVIEW_ICONS[id] }));
    const { container } = render(ViewTabs<(typeof ALL_TABS)[number]>, {
      views,
      current: 'projects',
      onselect: () => {},
      idPrefix: 'overview-tab-',
      panel: () => 'overview-panel',
      label: 'All projects',
    });
    expect(names(container)).toEqual([
      'Overview',
      'Omniboard',
      'Task List',
      'Code Reviews',
      'Timeline',
      'Progress',
      'Agents',
    ]);
    expect(container.querySelector('#overview-tab-board')).toHaveTextContent('Omniboard');
  });

  it('a click selects a tab; the arrow keys move to the next and the previous, wrapping', async () => {
    const onselect = vi.fn();
    const { container } = show({ onselect });
    await fireEvent.click(container.querySelector('#tab-graph')!);
    expect(onselect).toHaveBeenLastCalledWith('graph');
    await fireEvent.keyDown(container.querySelector('#tab-kanban')!, { key: 'ArrowRight' });
    expect(onselect).toHaveBeenLastCalledWith('list');
    await fireEvent.keyDown(container.querySelector('#tab-kanban')!, { key: 'ArrowLeft' });
    expect(onselect).toHaveBeenLastCalledWith('agents');
  });

  it('a badge counts on its tab, in its accessible name; none with a count of 0', () => {
    const { container } = render(ViewTabs<ViewId>, {
      views: projectTabs,
      current: 'kanban',
      onselect: () => {},
      idPrefix: 'tab-',
      panel: (id: ViewId) => `panel-${id}`,
      label: 'Project',
      badges: {
        reviews: { count: 2, says: 'waiting for you', id: 'reviews-waiting' },
        inbox: { count: 0, says: 'new' },
      },
    });
    expect(container.querySelector('#reviews-waiting')).toHaveTextContent('');
    expect(container.querySelector('#reviews-waiting')).toHaveAttribute('title', '2 waiting for you');
    expect(container.querySelector('#tab-reviews')).toHaveAttribute('aria-label', 'Code Reviews, 2 waiting for you');
    expect(container.querySelector('#tab-inbox .view-tab-badge')).toBeNull();
  });

  it('a tab’s key in its accessible name; its number shown only while the keys are held, in its badge’s place', async () => {
    const props = {
      views: projectTabs,
      current: 'kanban' as ViewId,
      onselect: () => {},
      idPrefix: 'tab-',
      panel: (id: ViewId) => `panel-${id}`,
      label: 'Project',
      badges: { reviews: { count: 2, says: 'waiting for you', id: 'reviews-waiting' } },
      keys: { kanban: { number: 1, label: '⌥⌘1' }, reviews: { number: 2, label: '⌥⌘2' } },
    };
    const { container, rerender } = render(ViewTabs<ViewId>, props);
    expect(container.querySelector('#tab-kanban')).toHaveAttribute('aria-label', 'Kanban, ⌥⌘1');
    expect(container.querySelector('#tab-reviews')).toHaveAttribute(
      'aria-label',
      'Code Reviews, 2 waiting for you, ⌥⌘2',
    );
    expect(container.querySelector('#tab-list')).not.toHaveAttribute('aria-label');
    expect(container.querySelector('.view-tab-key')).toBeNull();
    expect(container.querySelector('#reviews-waiting')).not.toBeNull();

    await rerender({ ...props, keysShown: true });
    const shown = [...container.querySelectorAll('.view-tab-key')];
    expect(shown.map((k) => [k.closest('[role=tab]')?.id, k.textContent])).toEqual([
      ['tab-kanban', '1'],
      ['tab-reviews', '2'],
    ]);
    expect(shown.every((k) => k.getAttribute('aria-hidden') === 'true')).toBe(true);
    expect(container.querySelector('#reviews-waiting')).toBeNull();
  });

  it('one tab: no row at all, its page alone (§2.2)', () => {
    const { container } = show({ views: projectTabs.slice(0, 1) });
    expect(container.querySelector('[role=tablist]')).toBeNull();
    expect(container.querySelector('.view-tabs-row')).toBeNull();
  });

  it('a visiting tab (ATM-903, §2.3): marked, with Add to my tabs beside the row, which adds it', async () => {
    const onadd = vi.fn();
    const { container } = render(ViewTabs<ViewId>, {
      views: [projectTabs[0], projectTabs[4]],
      current: 'inbox',
      onselect: () => {},
      idPrefix: 'tab-',
      panel: (id: ViewId) => `panel-${id}`,
      label: 'Project',
      visiting: 'inbox',
      onadd,
    });
    expect(names(container)).toEqual(['Kanban', 'Inbox']);
    expect(container.querySelector('#tab-inbox')).toHaveClass('visiting');
    expect(container.querySelector('#tab-kanban')).not.toHaveClass('visiting');
    const add = container.querySelector('#tab-add')!;
    expect(add.closest('[role=tablist]')).toBeNull();
    await fireEvent.click(add);
    expect(onadd).toHaveBeenCalledWith('inbox');
  });

  it('no visiting tab, or no way to add it: no Add to my tabs', () => {
    expect(show().container.querySelector('#tab-add')).toBeNull();
    const { container } = render(ViewTabs<ViewId>, {
      views: projectTabs,
      current: 'kanban',
      onselect: () => {},
      idPrefix: 'tab-',
      panel: (id: ViewId) => `panel-${id}`,
      label: 'Project',
      visiting: 'kanban',
    });
    expect(container.querySelector('#tab-add')).toBeNull();
  });
});
