import { fireEvent, render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization, everything, withFeature, type Customization } from '../../src/lib/customization';

// The Settings page (settings/SettingsPage.svelte, ATM-964, docs/settings-page-design.md §3): its sections down the
// left under a search, the one its address names on the right; and Look, its first, with the cards' chips. What atm
// keeps is faked (lib/api/customization): it keeps what it is sent
const api = vi.hoisted(() => ({ saved: [] as unknown[] }));
vi.mock('../../src/lib/api/customization', () => ({
  loadCustomization: async () => null,
  saveCustomization: async (c: Customization) => {
    api.saved.push(c);
    return { ok: true, snapshot: { customization: c, revision: `r${api.saved.length}` } };
  },
}));

const { customization } = await import('../../src/lib/customization.svelte');
const { dashboard } = await import('../../src/lib/state.svelte');
const { currentAddress } = await import('../../src/lib/navigation');
const SettingsPage = (await import('../../src/lib/settings/SettingsPage.svelte')).default;

const settle = async () => {
  for (let i = 0; i < 5; i++) await tick();
};
const items = (container: HTMLElement) =>
  [...container.querySelectorAll('#settings-list button')].map((b) => b.textContent!.trim());
const shownSection = (container: HTMLElement) => container.querySelector('#settings-main section')?.id;
/** A list's rows, each `☑ Name`, `☐ Name`, or `– Name` for one whose feature is off */
const rows = (container: HTMLElement, list: string) =>
  [...container.querySelectorAll<HTMLElement>(`#${list} > li`)].map((row) => {
    const name = row.querySelector('.customize-name')!.textContent!.trim();
    const box = row.querySelector<HTMLInputElement>('input[type=checkbox]');
    return `${box ? (box.checked ? '☑' : '☐') : '–'} ${name}`;
  });
const allOn = (): Customization => ({ ...defaultCustomization(), features: everything().features });

beforeEach(() => {
  api.saved = [];
  customization.value = allOn();
  dashboard.workspace = 'default';
});

describe('SettingsPage', () => {
  it('lists the sections, and shows Look at /settings', () => {
    const { container } = render(SettingsPage, { address: '/settings' });
    expect(items(container)).toEqual([
      'Look',
      'Documents',
      'Header and tabs',
      'Sidebar',
      'Features',
      'General',
      'About',
    ]);
    expect(shownSection(container)).toBe('settings-look');
    expect(container.querySelector('#settings-item-look')).toHaveAttribute('aria-current', 'page');
  });

  it.each([
    ['/settings/documents', 'settings-documents'],
    ['/settings/tabs', 'settings-tabs'],
    ['/settings/features', 'settings-features'],
    ['/settings/general', 'settings-general'],
    ['/settings/about', 'settings-about'],
    // Task cards, Header and Notifications, sections before they were parts of others: an address no section has
    ['/settings/cards', 'settings-look'],
    ['/settings/header', 'settings-look'],
    ['/settings/notifications', 'settings-look'],
  ])('%s shows %s', (address, section) => {
    const { container } = render(SettingsPage, { address });
    expect(shownSection(container)).toBe(section);
  });

  it('a click on a section goes to its address, in the workspace shown', async () => {
    dashboard.workspace = 'work';
    const { container } = render(SettingsPage, { address: '/w/work/settings' });
    await fireEvent.click(container.querySelector('#settings-item-features')!);
    expect(currentAddress()).toBe('/w/work/settings/features');
  });

  it('the search keeps the sections it finds, showing the first unless the one shown is among them', async () => {
    const { container } = render(SettingsPage, { address: '/settings/about' });
    const search = container.querySelector<HTMLInputElement>('#settings-search')!;
    await fireEvent.input(search, { target: { value: 'chips' } });
    expect(items(container)).toEqual(['Look']);
    expect(shownSection(container)).toBe('settings-look');
    await fireEvent.input(search, { target: { value: 'version' } });
    expect(shownSection(container)).toBe('settings-about');
    await fireEvent.input(search, { target: { value: 'zzz' } });
    expect(items(container)).toEqual([]);
    expect(container.querySelector('#settings-none')).toHaveTextContent('No setting is called “zzz”.');
  });

  it('“Off in Features” goes to Features, at the feature’s switch: from Tabs, and from Look’s chips', async () => {
    customization.value = withFeature(withFeature(allOn(), 'inbox', false), 'components', false);
    Element.prototype.scrollIntoView = vi.fn();
    const tabs = render(SettingsPage, { address: '/settings/tabs' });
    await fireEvent.click(tabs.container.querySelector('#customize-project-inbox-off button')!);
    expect(currentAddress()).toBe('/settings/features');
    await tabs.rerender({ address: '/settings/features' });
    await settle();
    expect(shownSection(tabs.container)).toBe('settings-features');
    tabs.unmount();
    const look = render(SettingsPage, { address: '/settings' });
    await fireEvent.click(look.container.querySelector('#customize-chips-components-off button')!);
    expect(currentAddress()).toBe('/settings/features');
  });

  it('General: auto-refresh where the page isn’t live, its interval applied on change', async () => {
    dashboard.live = false;
    const { container } = render(SettingsPage, { address: '/settings/general' });
    const check = container.querySelector<HTMLInputElement>('#auto-refresh-check')!;
    const before = dashboard.autoRefresh;
    await fireEvent.click(check);
    expect(dashboard.autoRefresh).toBe(!before);
    await fireEvent.click(check);
    const interval = container.querySelector<HTMLInputElement>('#auto-refresh-interval')!;
    await fireEvent.change(interval, { target: { value: '12' } });
    expect(dashboard.autoRefreshSeconds).toBe(12);
    await fireEvent.change(interval, { target: { value: 'x' } });
    expect(dashboard.autoRefreshSeconds).toBe(5);
    dashboard.live = true;
    await settle();
    expect(container.querySelector('#general-live')).toHaveTextContent('The page updates as tasks change.');
  });

  it('General has Updates, Notifications, whose icon and notification in the browser it says are the app’s, and Quick add', () => {
    const { container } = render(SettingsPage, { address: '/settings/general' });
    expect([...container.querySelectorAll('#settings-general .settings-label')].map((l) => l.textContent)).toEqual([
      'Updates',
      'Notifications',
      'Quick add',
    ]);
    expect(container.querySelector('#quick-add-browser')).not.toBeNull();
    expect(container.querySelector('#notifications-app-only')).toHaveTextContent('The atm app can also show');
    expect(container.querySelector('#needs-you-badge-check')).toBeNull();
    expect(container.querySelector('#needs-you-notify-check')).toBeNull();
  });
});

describe('Settings ▸ Look', () => {
  it('the mode, the board and the color theme, then the cards’ chips, beside the preview', async () => {
    const { container } = render(SettingsPage, { address: '/settings' });
    expect(
      [...container.querySelectorAll('#settings-look .look-choices .settings-label')].map((l) => l.textContent),
    ).toEqual(['Mode', 'Board', 'Color theme', 'Task cards']);
    // The chips' list is headed by that label, as the others are
    expect(container.querySelector('#settings-look .customize-title')).toBeNull();
    expect(container.querySelector('#customize-chips')!.closest('section')).toHaveAttribute(
      'aria-labelledby',
      'customize-chips-title',
    );
    await fireEvent.click(container.querySelector('#settings-mode-light')!);
    expect(dashboard.modePref).toBe('light');
    await fireEvent.click(container.querySelector('#settings-board-hand-drawn')!);
    expect(dashboard.boardStyle).toBe('hand-drawn');
    await fireEvent.click(container.querySelector('#settings-board-cards')!);
    await fireEvent.click(container.querySelector('#settings-mode-system')!);
  });

  it('every chip in its order, the priority alone on, each with its look; the preview’s cards are the board’s', () => {
    const { container } = render(SettingsPage, { address: '/settings' });
    expect(rows(container, 'customize-chips')).toEqual(['☑ Priority', '☐ Kind', '☐ Labels', '☐ Components']);
    expect(container.querySelector('#customize-chips-labels-text')).toHaveAttribute('aria-checked', 'true');
    expect(container.querySelector('#customize-chips-labels-color')).toHaveAttribute('aria-checked', 'false');
    const cards = [...container.querySelectorAll('#settings-look-preview .kanban-card')];
    expect(cards.map((c) => c.getAttribute('data-id'))).toEqual(['T-12', 'T-14', 'T-9']);
    expect(cards[0]).toHaveTextContent('P1');
    expect(cards[0].querySelector('.kind-chip')).toBeNull();
  });

  it('a chip switched on, moved or shown as color at once, on the preview too, and sent; the last switched off too', async () => {
    const { container } = render(SettingsPage, { address: '/settings' });
    await fireEvent.click(container.querySelector('#customize-chips-kind')!);
    await settle();
    expect(container.querySelector('#settings-look-preview [data-id="T-12"] .kind-chip')).toHaveTextContent('feature');
    const kind = container.querySelector<HTMLInputElement>('#customize-chips-kind')!;
    await fireEvent.keyDown(kind, { key: 'ArrowUp', altKey: true });
    await settle();
    await fireEvent.click(container.querySelector('#customize-chips-kind-color')!);
    await settle();
    expect(customization.value.card_chips.slice(0, 2)).toEqual([
      { chip: 'kind', shown: true, look: 'color' },
      { chip: 'priority', shown: true, look: 'text' },
    ]);
    expect(container.querySelector('#settings-look-preview [data-id="T-12"] .kind-chip')).toBeNull();
    // None need stay on
    await fireEvent.click(container.querySelector('#customize-chips-priority')!);
    await fireEvent.click(container.querySelector('#customize-chips-kind')!);
    await settle();
    expect(customization.value.card_chips.filter((c) => c.shown)).toEqual([]);
    expect(api.saved).toHaveLength(5);
  });

  it('the Components chip is grayed with Components off', () => {
    customization.value = withFeature(allOn(), 'components', false);
    const { container } = render(SettingsPage, { address: '/settings' });
    expect(rows(container, 'customize-chips')).toContain('– Components');
    expect(container.querySelector('#customize-chips-components')).toBeNull();
  });
});

describe('Settings ▸ Documents', () => {
  it('the document style, the sample following', async () => {
    const { container } = render(SettingsPage, { address: '/settings/documents' });
    await fireEvent.change(container.querySelector('#doc-style-select')!, { target: { value: 'github' } });
    expect(dashboard.docStyle).toBe('github');
    expect(container.querySelector('#documents-sample')).toHaveAttribute('data-doc-style', 'github');
    await fireEvent.change(container.querySelector('#doc-style-select')!, { target: { value: 'auto' } });
    expect(container.querySelector('#documents-sample')).not.toHaveAttribute('data-doc-style');
  });
});
