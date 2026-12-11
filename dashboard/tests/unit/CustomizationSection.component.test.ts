import { fireEvent, render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization, everything, shownTabs, type Customization } from '../../src/lib/customization';

// Settings ▸ Customization (customize/CustomizationSection.svelte, ATM-903): the views as lists of checked tabs, a
// project's own view, the resets asked first. What atm keeps is faked (lib/api/customization): it keeps what it is sent
const api = vi.hoisted(() => ({
  saved: [] as unknown[],
  answer: null as null | { ok: false; conflict: boolean; message: string },
}));
vi.mock('../../src/lib/api/customization', () => ({
  loadCustomization: async () => null,
  saveCustomization: async (c: Customization) => {
    api.saved.push(c);
    return api.answer ?? { ok: true, kept: { customization: c, revision: `r${api.saved.length}` } };
  },
}));

const { customization } = await import('../../src/lib/customization.svelte');
const { dashboard } = await import('../../src/lib/state.svelte');
const CustomizationSection = (await import('../../src/lib/customize/CustomizationSection.svelte')).default;
const CustomizationDialog = (await import('../../src/lib/customize/CustomizationDialog.svelte')).default;
const SettingsPanel = (await import('../../src/lib/shell/SettingsPanel.svelte')).default;

const settle = async () => {
  for (let i = 0; i < 5; i++) await tick();
};
const checks = (container: HTMLElement, list: string) =>
  [...container.querySelectorAll<HTMLInputElement>(`#${list} input[type=checkbox]`)].map(
    (b) => `${b.checked ? '☑' : '☐'} ${b.closest('label')!.textContent!.trim()}`,
  );

beforeEach(() => {
  api.saved = [];
  api.answer = null;
  customization.value = defaultCustomization();
  customization.problem = null;
  customization.editing = null;
  Object.assign(dashboard, {
    route: { page: 'overview' },
    workspace: 'default',
    projects: [{ id: 'p1', name: 'Agentic', path: '/p1', missing: false, summary: { key: 'ATM' } }],
  });
});

describe('CustomizationSection', () => {
  it('the default project view and the All Projects view, every tab in its order, the shown ones checked', () => {
    const { container } = render(CustomizationSection);
    expect(checks(container, 'customize-default')).toEqual([
      '☑ Kanban',
      '☐ Task List',
      '☐ Dependencies',
      '☐ Overview',
      '☐ Inbox',
      '☐ Code Reviews',
      '☐ Documents',
      '☐ Timeline',
      '☐ Progress',
      '☐ Agents',
    ]);
    expect(checks(container, 'customize-all')).toEqual([
      '☑ Overview',
      '☐ Show the timeline strip on Overview',
      '☐ Kanban',
      '☐ Task List',
      '☐ Code Reviews',
      '☐ Timeline',
      '☐ Progress',
      '☐ Agents',
    ]);
    // Not on a project's page, nor opened at one: no project's view
    expect(container.querySelector('#customize-project-default')).toBeNull();
  });

  it('checking a tab shows it at once and sends the change; the strip likewise', async () => {
    const { container } = render(CustomizationSection);
    await fireEvent.click(container.querySelector('#customize-default-inbox')!);
    await settle();
    expect(shownTabs(customization.value.project_view)).toEqual(['kanban', 'inbox']);
    expect(api.saved).toHaveLength(1);
    await fireEvent.click(container.querySelector('#customize-timeline-strip')!);
    await settle();
    expect(customization.value.timeline_strip).toBe(true);
    expect(api.saved).toHaveLength(2);
  });

  it('the last tab shown can’t be unchecked: it says so, and nothing changes', async () => {
    const { container } = render(CustomizationSection);
    const kanban = container.querySelector<HTMLInputElement>('#customize-default-kanban')!;
    expect(kanban).toHaveAttribute('aria-disabled', 'true');
    expect(kanban.closest('label')).toHaveAttribute('title', 'One tab stays shown');
    await fireEvent.click(kanban);
    await settle();
    expect(kanban.checked).toBe(true);
    expect(shownTabs(customization.value.project_view)).toEqual(['kanban']);
    expect(container.querySelector('#customize-default-list')).toHaveAttribute('aria-disabled', 'false');
  });

  it('⌥↓ and ⌥↑ move a tab, the focus staying on it; arrows alone don’t', async () => {
    const { container } = render(CustomizationSection);
    const kanban = () => container.querySelector<HTMLInputElement>('#customize-default-kanban')!;
    kanban().focus();
    await fireEvent.keyDown(kanban(), { key: 'ArrowDown' });
    await fireEvent.keyDown(kanban(), { key: 'ArrowDown', altKey: true });
    await settle();
    expect(checks(container, 'customize-default').slice(0, 2)).toEqual(['☐ Task List', '☑ Kanban']);
    expect(document.activeElement).toBe(kanban());
    await fireEvent.keyDown(kanban(), { key: 'ArrowUp', altKey: true });
    await settle();
    expect(checks(container, 'customize-default')[0]).toBe('☑ Kanban');
    expect(api.saved).toHaveLength(2);
  });

  it('a tab dragged by its handle and dropped on another goes before it; at the list’s end, last', async () => {
    const { container } = render(CustomizationSection);
    const row = (tab: string) => container.querySelector(`#customize-default [data-tab=${tab}]`)!;
    await fireEvent.dragStart(row('agents').querySelector('.customize-handle')!);
    await fireEvent.dragOver(row('kanban'));
    await fireEvent.drop(row('kanban'));
    await settle();
    expect(checks(container, 'customize-default')[0]).toBe('☐ Agents');
    await fireEvent.dragStart(row('agents').querySelector('.customize-handle')!);
    await fireEvent.drop(container.querySelector('#customize-default .customize-end')!);
    await settle();
    expect(checks(container, 'customize-default').at(-1)).toBe('☐ Agents');
    // A drop with nothing dragged moves nothing
    await fireEvent.drop(row('kanban'));
    expect(api.saved).toHaveLength(2);
  });

  it('on a project’s page, its view: the default one’s until unchecked, then its own, a copy of it', async () => {
    Object.assign(dashboard, { route: { page: 'project', id: 'p1' } });
    const { container } = render(CustomizationSection);
    expect(container.querySelector('#customize-project-title')).toHaveTextContent('ATM view');
    const useDefault = () => container.querySelector<HTMLInputElement>('#customize-project-default')!;
    expect(useDefault().checked).toBe(true);
    expect(container.querySelector('#customize-project')).toBeNull();
    await fireEvent.click(useDefault());
    await settle();
    expect(customization.value.project_views.default.p1).toEqual(customization.value.project_view);
    expect(checks(container, 'customize-project')[0]).toBe('☑ Kanban');
    await fireEvent.click(container.querySelector('#customize-project-inbox')!);
    await settle();
    expect(shownTabs(customization.value.project_views.default.p1)).toEqual(['kanban', 'inbox']);
    expect(shownTabs(customization.value.project_view)).toEqual(['kanban']);
    await fireEvent.click(useDefault());
    await settle();
    expect(customization.value.project_views).toEqual({});
  });

  it('opened at a project (its row’s Customize… view), that project’s view, named by its id when not listed', () => {
    customization.editing = { kind: 'project', workspace: 'w2', project: 'other' };
    const { container } = render(CustomizationSection);
    expect(container.querySelector('#customize-project-title')).toHaveTextContent('other view');
  });

  it('Show everything asks first: Cancel (or Escape) changes nothing, confirmed it shows every tab', async () => {
    const { container } = render(CustomizationSection);
    await fireEvent.click(container.querySelector('#customize-everything')!);
    expect(container.querySelector('#customize-confirm')).toHaveTextContent('Every tab of every view');
    expect(document.activeElement).toBe(container.querySelector('#customize-confirm-no'));
    await fireEvent.click(container.querySelector('#customize-confirm-no')!);
    expect(container.querySelector('#customize-confirm')).toBeNull();
    await fireEvent.click(container.querySelector('#customize-everything')!);
    await fireEvent.keyDown(container.querySelector('#customize-confirm-yes')!, { key: 'Escape' });
    expect(container.querySelector('#customize-confirm')).toBeNull();
    expect(api.saved).toEqual([]);
    await fireEvent.click(container.querySelector('#customize-everything')!);
    await fireEvent.keyDown(container.querySelector('#customize-confirm-yes')!, { key: 'Enter' });
    await fireEvent.click(container.querySelector('#customize-confirm-yes')!);
    await settle();
    expect(customization.value).toEqual(everything());
  });

  it('Back to the defaults asks too, then returns to them', async () => {
    customization.value = everything();
    const { container } = render(CustomizationSection);
    await fireEvent.click(container.querySelector('#customize-defaults')!);
    expect(container.querySelector('#customize-confirm')).toHaveTextContent('Kanban only in projects');
    await fireEvent.click(container.querySelector('#customize-confirm-yes')!);
    await settle();
    expect(customization.value).toEqual(defaultCustomization());
  });

  it('Settings’ Customize… closes Settings and opens it as a dialog, at the default project view; Close closes it', async () => {
    dashboard.settingsOpen = true;
    const settings = render(SettingsPanel);
    const dialog = render(CustomizationDialog);
    expect(document.querySelector('#customize-overlay')).not.toHaveClass('open');
    await fireEvent.click(settings.container.querySelector('#customize-open')!);
    await settle();
    expect(dashboard.settingsOpen).toBe(false);
    expect(customization.editing).toEqual({ kind: 'default' });
    expect(document.querySelector('#customize-overlay')).toHaveClass('open');
    expect(document.querySelector('#customize-panel #customize-default')).not.toBeNull();
    await fireEvent.click(document.querySelector('#customize-panel .detail-close')!);
    await settle();
    expect(customization.editing).toBeNull();
    dialog.unmount();
  });

  it('a change atm didn’t keep says why', async () => {
    api.answer = { ok: false, conflict: false, message: 'too large' };
    const { container } = render(CustomizationSection);
    await fireEvent.click(container.querySelector('#customize-default-list')!);
    await settle();
    expect(container.querySelector('#customize-problem')).toHaveTextContent('too large');
  });
});
