import { fireEvent, render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  defaultCustomization,
  everything,
  shownTabs,
  withFeature,
  type Customization,
} from '../../src/lib/customization';

// Settings ▸ Header and tabs (settings/ViewSection.svelte, ATM-964; the Customization dialog before, ATM-903): each
// view's tabs as a list of switches, in their order, those of a feature turned off grayed; the pills; Show all and
// Reset, asked first (the cards' chips are Look's: SettingsPage.component.test.ts). What atm keeps is faked
// (lib/api/customization): it keeps what it is sent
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
const ViewSection = (await import('../../src/lib/settings/ViewSection.svelte')).default;

const settle = async () => {
  for (let i = 0; i < 5; i++) await tick();
};
/** A list's rows, each `☑ Name`, `☐ Name`, or `– Name` for one whose feature is off */
const rows = (container: HTMLElement, list: string) =>
  [...container.querySelectorAll<HTMLElement>(`#${list} > li`)].map((row) => {
    const name = row.querySelector('.customize-name')!.textContent!.trim();
    const box = row.querySelector<HTMLInputElement>('input[type=checkbox]');
    return `${box ? (box.checked ? '☑' : '☐') : '–'} ${name}`;
  });
/** The defaults, with every feature on */
const allOn = (): Customization => ({ ...defaultCustomization(), features: everything().features });
const onfeature = vi.fn();
const show = () => render(ViewSection, { onfeature });

beforeEach(() => {
  api.saved = [];
  api.answer = null;
  customization.value = allOn();
  customization.problem = null;
  onfeature.mockClear();
});

describe('ViewSection: Tabs', () => {
  it('the project view and the All Projects view, every tab in its order by its tab’s name, the shown ones on', () => {
    const { container } = show();
    expect(rows(container, 'customize-project')).toEqual([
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
    // The board of every project's tasks is the Omniboard
    expect(rows(container, 'customize-all')).toEqual([
      '☑ Overview',
      '☐ Omniboard',
      '☐ Task List',
      '☐ Code Reviews',
      '☐ Timeline',
      '☐ Progress',
      '☐ Agents',
    ]);
    // Over each list, the tab row it makes
    expect(container.querySelector('#customize-project-title + .tab-row-preview')).toHaveTextContent(/^Kanban$/);
  });

  it('a project’s Kanban and All Projects’ Overview are always shown: moved, never switched off', async () => {
    customization.value = { ...allOn(), project_view: everything().project_view };
    const { container } = show();
    const kanban = container.querySelector<HTMLInputElement>('#customize-project-kanban')!;
    expect(kanban).toHaveAttribute('aria-disabled', 'true');
    expect(kanban.closest('label')).toHaveAttribute('title', 'Always shown');
    expect(container.querySelector('#customize-project [data-tab=kanban]')).toHaveTextContent('Always shown');
    await fireEvent.click(kanban);
    await settle();
    expect(shownTabs(customization.value.project_view)).toContain('kanban');
    expect(api.saved).toEqual([]);
  });

  it('a tab of a feature turned off is grayed in its place, its link going to its switch; a tab only a tab never is', async () => {
    customization.value = withFeature(withFeature(allOn(), 'timeline', false), 'inbox', false);
    const { container } = show();
    expect(rows(container, 'customize-project')).toContain('– Inbox');
    // The Timeline feature is both views' Timeline tabs
    expect(rows(container, 'customize-project')).toContain('– Timeline');
    expect(rows(container, 'customize-all')).toContain('– Timeline');
    expect(rows(container, 'customize-project')).toContain('☐ Documents');
    expect(container.querySelector('#customize-project-inbox')).toBeNull();
    await fireEvent.click(container.querySelector('#customize-project-inbox-off button')!);
    expect(onfeature).toHaveBeenCalledWith('inbox');
    await fireEvent.click(container.querySelector('#customize-project-timeline-off button')!);
    expect(onfeature).toHaveBeenLastCalledWith('timeline');
    await fireEvent.click(container.querySelector('#customize-all-timeline-off button')!);
    expect(onfeature).toHaveBeenLastCalledWith('timeline');
  });

  it('a new user’s features are all off: the Inbox, Timeline and Progress grayed, every tab only a tab can be shown', () => {
    customization.value = defaultCustomization();
    const { container } = show();
    expect(rows(container, 'customize-project')).toEqual([
      '☑ Kanban',
      '☐ Task List',
      '☐ Dependencies',
      '☐ Overview',
      '– Inbox',
      '☐ Code Reviews',
      '☐ Documents',
      '– Timeline',
      '– Progress',
      '☐ Agents',
    ]);
  });

  it('switching a tab on shows it at once and sends the change', async () => {
    const { container } = show();
    await fireEvent.click(container.querySelector('#customize-project-inbox')!);
    await settle();
    expect(shownTabs(customization.value.project_view)).toEqual(['kanban', 'inbox']);
    await fireEvent.click(container.querySelector('#customize-all-board')!);
    await settle();
    expect(shownTabs(customization.value.all_projects_view)).toEqual(['projects', 'board']);
    expect(api.saved).toHaveLength(2);
    // The timeline strip is Features' now
    expect(container.querySelector('#customize-timeline-strip')).toBeNull();
  });

  it('⌥↓ and ⌥↑ move a tab, the focus staying on it; arrows alone don’t', async () => {
    const { container } = show();
    const list = () => container.querySelector<HTMLInputElement>('#customize-project-list')!;
    list().focus();
    await fireEvent.keyDown(list(), { key: 'ArrowUp' });
    await fireEvent.keyDown(list(), { key: 'ArrowUp', altKey: true });
    await settle();
    expect(rows(container, 'customize-project').slice(0, 2)).toEqual(['☐ Task List', '☑ Kanban']);
    expect(document.activeElement).toBe(list());
    await fireEvent.keyDown(list(), { key: 'ArrowDown', altKey: true });
    await settle();
    expect(rows(container, 'customize-project')[0]).toBe('☑ Kanban');
    expect(api.saved).toHaveLength(2);
  });
});

describe('ViewSection: Header', () => {
  it('the pills: one of hidden, basic and advanced, basic for a new user; another chosen at once and sent', async () => {
    const { container } = show();
    const chosen = () =>
      [...container.querySelectorAll<HTMLInputElement>('#customize-pills input[type=radio]')]
        .filter((r) => r.checked)
        .map((r) => r.value);
    expect([...container.querySelectorAll('#customize-pills .pill-card-label')].map((l) => l.textContent)).toEqual([
      'Hidden',
      'Basic',
      'Advanced',
    ]);
    expect(chosen()).toEqual(['basic']);
    expect(container.querySelector('#customize-pills-off')).toBeNull();
    await fireEvent.click(container.querySelector('#customize-pills-advanced')!);
    await settle();
    expect(customization.value.pills).toBe('advanced');
    expect(chosen()).toEqual(['advanced']);
    expect(api.saved).toHaveLength(1);
  });

  it('says which pills are gone from the header with their features off', async () => {
    customization.value = withFeature(allOn(), 'activity', false);
    const { container } = show();
    expect(container.querySelector('#customize-pills-off')).toHaveTextContent(
      'Activity is off in Features: its pill is gone from the header.',
    );
    customization.value = withFeature(allOn(), 'analysis', false);
    await settle();
    expect(container.querySelector('#customize-pills-off')).toHaveTextContent(
      'Progress and Activity are off in Features: their pills are gone from the header.',
    );
  });
});

describe('ViewSection: Show all and Reset', () => {
  it('Show all asks first: Cancel (or Escape) changes nothing; confirmed, every tab shows, the rest kept', async () => {
    customization.value = defaultCustomization();
    const { container } = show();
    await fireEvent.click(container.querySelector('#customize-everything')!);
    expect(container.querySelector('#customize-confirm')).toHaveTextContent('Show every tab of both views?');
    expect(document.activeElement).toBe(container.querySelector('#customize-confirm-no'));
    await fireEvent.click(container.querySelector('#customize-confirm-no')!);
    expect(container.querySelector('#customize-confirm')).toBeNull();
    await fireEvent.click(container.querySelector('#customize-everything')!);
    await fireEvent.keyDown(container.querySelector('#customize-confirm-yes')!, { key: 'Escape' });
    expect(container.querySelector('#customize-confirm')).toBeNull();
    expect(api.saved).toEqual([]);
    await fireEvent.click(container.querySelector('#customize-everything')!);
    await fireEvent.click(container.querySelector('#customize-confirm-yes')!);
    await settle();
    const all = everything();
    expect(customization.value).toEqual({
      ...defaultCustomization(),
      project_view: all.project_view,
      all_projects_view: all.all_projects_view,
    });
  });

  it('Reset takes the tabs and the pills back to the defaults, and nothing else', async () => {
    customization.value = everything();
    const { container } = show();
    await fireEvent.click(container.querySelector('#customize-defaults')!);
    expect(container.querySelector('#customize-confirm')).toHaveTextContent(
      'Back to Kanban only in a project, Overview only in All Projects, and the basic pills?',
    );
    await fireEvent.click(container.querySelector('#customize-confirm-yes')!);
    await settle();
    const to = defaultCustomization();
    expect(customization.value).toEqual({
      ...everything(),
      project_view: to.project_view,
      all_projects_view: to.all_projects_view,
      pills: to.pills,
    });
  });

  it('the header’s pills come first, then the tabs', () => {
    const { container } = show();
    expect([...container.querySelectorAll('.settings-label')].map((l) => l.textContent)).toEqual(['Header', 'Tabs']);
    expect(container.querySelector('#settings-tabs-title')).toHaveTextContent('Header and tabs');
  });

  it('a change atm didn’t keep says why', async () => {
    api.answer = { ok: false, conflict: false, message: 'too large' };
    const { container } = show();
    await fireEvent.click(container.querySelector('#customize-project-list')!);
    await settle();
    expect(container.querySelector('#customize-problem')).toHaveTextContent('too large');
  });
});
