import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import WorkspaceSelector from '../../src/lib/shell/WorkspaceSelector.svelte';
import { dashboard } from '../../src/lib/state.svelte';

// The title bar's workspace switcher (ADR-003 §5) shows each workspace by its mark and its name (ATM-846,
// docs/workspaces-sidebar-design.md §7): its icon (a Lucide one, ATM-885), else its name's initial, on its color, else a
// neutral one
describe('WorkspaceSelector', () => {
  beforeEach(() => {
    dashboard.workspaces = [
      { id: 'default', projects: 3 },
      { id: 'work', projects: 1, name: 'Work', icon: 'briefcase', color: 'blue' },
      // An emoji from before ATM-885: shown as the initial
      { id: 'home', projects: 0, name: 'Home', icon: '🏠', color: 'teal' },
    ];
  });
  afterEach(() => {
    history.replaceState(null, '', '/');
    dashboard.workspaces = [{ id: 'default', projects: 0 }];
    dashboard.workspace = 'default';
  });

  const mark = (el: Element | null) => {
    const m = el?.querySelector<HTMLElement>('.workspace-mark');
    return {
      // Its icon drawn (by its name), else its text
      text: m?.querySelector('svg') ? `icon:${m.dataset.icon}` : m?.textContent,
      color: m?.dataset.color ?? null,
      painted: m?.style.getPropertyValue('--mark-color'),
    };
  };

  it('shows the workspace shown by its icon, color and name', () => {
    dashboard.workspace = 'work';
    const { container } = render(WorkspaceSelector);
    const button = container.querySelector('#workspace-selector');
    expect(button).toHaveAttribute('aria-label', 'Workspace Work: switch workspace');
    expect(button?.querySelector('.workspace-name')).toHaveTextContent('Work');
    expect(mark(button)).toEqual({ text: 'icon:briefcase', color: 'blue', painted: 'var(--accent)' });
  });

  it('lists each workspace by its mark and name: without an icon its initial; without a color, or an unknown one, neutral', async () => {
    const { container } = render(WorkspaceSelector);
    await fireEvent.click(container.querySelector('#workspace-selector')!);
    const options = [...container.querySelectorAll('.workspace-option')];
    expect(options.map((o) => o.querySelector('.workspace-option-name')?.textContent)).toEqual([
      'default',
      'Work',
      'Home',
    ]);
    expect(options.map((o) => mark(o))).toEqual([
      { text: 'D', color: null, painted: '' },
      { text: 'icon:briefcase', color: 'blue', painted: 'var(--accent)' },
      { text: 'H', color: 'teal', painted: '' },
    ]);
    // Choosing one opens it
    await fireEvent.click(options[2]);
    expect(location.pathname).toBe('/w/home');
  });

  it('isn’t shown with one workspace', () => {
    dashboard.workspaces = [{ id: 'default', projects: 1 }];
    const { container } = render(WorkspaceSelector);
    expect(container.querySelector('#workspace-selector')).toBeNull();
  });
});
