import { fireEvent, render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization, everything, shownTabs, type Customization } from '../../src/lib/customization';

// Settings ▸ Customization (customize/CustomizationSection.svelte, ATM-903): the project view and the All Projects view
// as lists of checked tabs, the resets asked first. What atm keeps is faked (lib/api/customization): it keeps what it
// is sent
const api = vi.hoisted(() => ({
  saved: [] as unknown[],
  answer: null as null | { ok: false; conflict: boolean; message: string },
}));
vi.mock('../../src/lib/api/customization', () => ({
  loadCustomization: async () => null,
  saveCustomization: async (c: Customization) => {
    api.saved.push(c);
    return api.answer ?? { ok: true, snapshot: { customization: c, revision: `r${api.saved.length}` } };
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
  customization.close();
});

describe('CustomizationSection', () => {
  it('the project view and the All Projects view, every tab in its order, the shown ones checked', () => {
    const { container } = render(CustomizationSection);
    expect(checks(container, 'customize-project')).toEqual([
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
  });

  it('checking a tab shows it at once and sends the change; the strip likewise', async () => {
    const { container } = render(CustomizationSection);
    await fireEvent.click(container.querySelector('#customize-project-inbox')!);
    await settle();
    expect(shownTabs(customization.value.project_view)).toEqual(['kanban', 'inbox']);
    expect(api.saved).toHaveLength(1);
    await fireEvent.click(container.querySelector('#customize-all-board')!);
    await settle();
    expect(shownTabs(customization.value.all_projects_view)).toEqual(['projects', 'board']);
    await fireEvent.click(container.querySelector('#customize-timeline-strip')!);
    await settle();
    expect(customization.value.timeline_strip).toBe(true);
    expect(api.saved).toHaveLength(3);
  });

  it('the last tab shown can’t be unchecked: it says so, and nothing changes', async () => {
    const { container } = render(CustomizationSection);
    const kanban = container.querySelector<HTMLInputElement>('#customize-project-kanban')!;
    expect(kanban).toHaveAttribute('aria-disabled', 'true');
    expect(kanban.closest('label')).toHaveAttribute('title', 'One tab stays shown');
    await fireEvent.click(kanban);
    await settle();
    expect(kanban.checked).toBe(true);
    expect(shownTabs(customization.value.project_view)).toEqual(['kanban']);
    expect(container.querySelector('#customize-project-list')).toHaveAttribute('aria-disabled', 'false');
  });

  it('⌥↓ and ⌥↑ move a tab, the focus staying on it; arrows alone don’t', async () => {
    const { container } = render(CustomizationSection);
    const kanban = () => container.querySelector<HTMLInputElement>('#customize-project-kanban')!;
    kanban().focus();
    await fireEvent.keyDown(kanban(), { key: 'ArrowDown' });
    await fireEvent.keyDown(kanban(), { key: 'ArrowDown', altKey: true });
    await settle();
    expect(checks(container, 'customize-project').slice(0, 2)).toEqual(['☐ Task List', '☑ Kanban']);
    expect(document.activeElement).toBe(kanban());
    await fireEvent.keyDown(kanban(), { key: 'ArrowUp', altKey: true });
    await settle();
    expect(checks(container, 'customize-project')[0]).toBe('☑ Kanban');
    expect(api.saved).toHaveLength(2);
  });

  it('a tab dragged by its handle and dropped on another goes before it; at the list’s end, last', async () => {
    const { container } = render(CustomizationSection);
    const row = (tab: string) => container.querySelector(`#customize-project [data-tab=${tab}]`)!;
    await fireEvent.dragStart(row('agents').querySelector('.customize-handle')!);
    await fireEvent.dragOver(row('kanban'));
    await fireEvent.drop(row('kanban'));
    await settle();
    expect(checks(container, 'customize-project')[0]).toBe('☐ Agents');
    await fireEvent.dragStart(row('agents').querySelector('.customize-handle')!);
    await fireEvent.drop(container.querySelector('#customize-project .customize-end')!);
    await settle();
    expect(checks(container, 'customize-project').at(-1)).toBe('☐ Agents');
    // A drop with nothing carried moves nothing
    await fireEvent.drop(row('kanban'));
    expect(api.saved).toHaveLength(2);
  });

  // ATM-905, §5.2: the cards' chips
  it('Task cards: every chip in its order, the priority alone checked, each with its look', () => {
    const { container } = render(CustomizationSection);
    expect(checks(container, 'customize-chips')).toEqual(['☑ Priority', '☐ Kind', '☐ Labels', '☐ Components']);
    const look = container.querySelector<HTMLSelectElement>('#customize-chips-labels-look')!;
    expect(look).toHaveAccessibleName('How cards show Labels');
    expect(look.value).toBe('text');
  });

  it('Task cards: a chip checked, moved or shown as color at once and sent; the last unchecked too, cards then show none', async () => {
    const { container } = render(CustomizationSection);
    await fireEvent.click(container.querySelector('#customize-chips-labels')!);
    await settle();
    const labels = container.querySelector<HTMLInputElement>('#customize-chips-labels')!;
    await fireEvent.keyDown(labels, { key: 'ArrowUp', altKey: true });
    await fireEvent.keyDown(labels, { key: 'ArrowUp', altKey: true });
    await settle();
    expect(document.activeElement).toBe(labels);
    await fireEvent.change(container.querySelector('#customize-chips-labels-look')!, { target: { value: 'color' } });
    await settle();
    expect(customization.value.card_chips.slice(0, 2)).toEqual([
      { chip: 'labels', shown: true, look: 'color' },
      { chip: 'priority', shown: true, look: 'text' },
    ]);
    // None need stay checked
    const priority = container.querySelector<HTMLInputElement>('#customize-chips-priority')!;
    expect(priority).toHaveAttribute('aria-disabled', 'false');
    await fireEvent.click(priority);
    await fireEvent.click(labels);
    await settle();
    expect(customization.value.card_chips.filter((c) => c.shown)).toEqual([]);
    expect(api.saved).toHaveLength(6);
  });

  it('the pills: one of hidden, basic and advanced, basic for a new user; another chosen at once and sent', async () => {
    const { container } = render(CustomizationSection);
    const chosen = () =>
      [...container.querySelectorAll<HTMLInputElement>('#customize-pills input[type=radio]')]
        .filter((r) => r.checked)
        .map((r) => r.value);
    expect(
      [...container.querySelectorAll('#customize-pills label')].map((l) => l.textContent!.trim().split(':')[0]),
    ).toEqual(['Hidden', 'Basic', 'Advanced']);
    expect(chosen()).toEqual(['basic']);
    await fireEvent.click(container.querySelector('#customize-pills-advanced')!);
    await settle();
    expect(customization.value.pills).toBe('advanced');
    expect(chosen()).toEqual(['advanced']);
    await fireEvent.click(container.querySelector('#customize-pills-hidden')!);
    await settle();
    expect(customization.value.pills).toBe('hidden');
    expect(api.saved).toHaveLength(2);
  });

  it('Show everything asks first: Cancel (or Escape) changes nothing, confirmed it shows every tab', async () => {
    const { container } = render(CustomizationSection);
    await fireEvent.click(container.querySelector('#customize-everything')!);
    expect(container.querySelector('#customize-confirm')).toHaveTextContent('Every tab of both views');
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

  it('Settings’ Customize… closes Settings and opens it as a dialog; Close closes it', async () => {
    dashboard.settingsOpen = true;
    const settings = render(SettingsPanel);
    const dialog = render(CustomizationDialog);
    expect(document.querySelector('#customize-overlay')).not.toHaveClass('open');
    await fireEvent.click(settings.container.querySelector('#customize-open')!);
    await settle();
    expect(dashboard.settingsOpen).toBe(false);
    expect(customization.dialogOpen).toBe(true);
    expect(document.querySelector('#customize-overlay')).toHaveClass('open');
    expect(document.querySelector('#customize-panel #customize-project')).not.toBeNull();
    await fireEvent.click(document.querySelector('#customize-panel .detail-close')!);
    await settle();
    expect(customization.dialogOpen).toBe(false);
    dialog.unmount();
  });

  it('a change atm didn’t keep says why', async () => {
    api.answer = { ok: false, conflict: false, message: 'too large' };
    const { container } = render(CustomizationSection);
    await fireEvent.click(container.querySelector('#customize-project-list')!);
    await settle();
    expect(container.querySelector('#customize-problem')).toHaveTextContent('too large');
  });
});
