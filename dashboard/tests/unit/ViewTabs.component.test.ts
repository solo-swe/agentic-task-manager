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

// A page's views as one flat row of tabs (ATM-902, docs/ui-simplification-design.md §2)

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
    // No items above them, no sub-tabs under them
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
      // Every project's tasks: the Omniboard (ATM-964)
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
    expect(container.querySelector('#reviews-waiting')).toHaveTextContent('2');
    expect(container.querySelector('#tab-reviews')).toHaveAttribute('aria-label', 'Code Reviews, 2 waiting for you');
    expect(container.querySelector('#tab-inbox .view-tab-badge')).toBeNull();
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
    // Beside the tablist, not in it: a tablist holds tabs only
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
