import { fireEvent, render, screen } from '@testing-library/svelte';
import { tick } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization, everything, withFeature } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import SettingsMenu from '../../src/lib/shell/SettingsMenu.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

// The ⋯ menu (shell/SettingsMenu.svelte, ATM-964, docs/settings-page-design.md §2): the mode switch, then Settings…,
// Workspaces…, What's new and Help, the same in the browser and the app; in the browser, when the tasks were last loaded
const settle = async () => {
  for (let i = 0; i < 5; i++) await tick();
};
async function open() {
  await fireEvent.click(screen.getByRole('button', { name: 'Menu' }));
  await settle();
  return document.querySelector<HTMLElement>('#settings-menu')!;
}

beforeEach(() => {
  loadIntoDashboard(standard);
  dashboard.settingsOpen = false;
  dashboard.live = false;
  dashboard.releaseNotesUnseen = false;
  customization.value = { ...defaultCustomization(), features: everything().features };
});

describe('the ⋯ menu', () => {
  it('opens under its button: the mode switch, Settings…, Workspaces…, What’s new, Help, and when the tasks were last loaded', async () => {
    render(SettingsMenu);
    const menu = await open();
    expect([...menu.querySelectorAll('.mode-btn')].map((b) => b.textContent?.trim())).toEqual([
      'System',
      'Light',
      'Dark',
    ]);
    expect([...menu.querySelectorAll('.menu-item')].map((b) => b.textContent)).toEqual([
      'Settings…⌘,',
      'Workspaces…',
      'What’s new',
      'Help',
    ]);
    expect(menu.querySelector('#last-loaded')).toHaveTextContent(/^Last loaded /);
  });

  it('the mode changes at once, the menu staying open', async () => {
    render(SettingsMenu);
    const menu = await open();
    await fireEvent.click(menu.querySelector('[data-mode=dark]')!);
    expect(dashboard.modePref).toBe('dark');
    expect(menu.querySelector('[data-mode=dark]')).toHaveAttribute('aria-pressed', 'true');
    expect(dashboard.settingsOpen).toBe(true);
    await fireEvent.click(menu.querySelector('[data-mode=system]')!);
  });

  it.each([
    ['#settings-open', 'openSettings'],
    ['#workspaces-open', 'openWorkspaces'],
    ['#whats-new-open', 'openWhatsNew'],
    ['#help-open', 'openHelp'],
  ] as const)('%s closes the menu, then %s', async (item, action) => {
    const spy = vi.spyOn(dashboard, action).mockImplementation(() => {});
    render(SettingsMenu);
    const menu = await open();
    await fireEvent.click(menu.querySelector(item)!);
    expect(dashboard.settingsOpen).toBe(false);
    expect(spy).toHaveBeenCalledOnce();
    spy.mockRestore();
  });

  it('Workspaces… only with the Workspaces feature on', async () => {
    customization.value = withFeature(customization.value, 'workspaces', false);
    render(SettingsMenu);
    const menu = await open();
    expect(menu.querySelector('#workspaces-open')).toBeNull();
  });

  it('What’s new says New while this version’s notes are unread', async () => {
    dashboard.releaseNotesUnseen = true;
    render(SettingsMenu);
    const menu = await open();
    expect(menu.querySelector('#whats-new-open .version-new')).toHaveTextContent('new');
  });

  it('in the app, which follows each change, no last-loaded line', async () => {
    dashboard.live = true;
    render(SettingsMenu);
    const menu = await open();
    expect(menu.querySelector('#last-loaded')).toBeNull();
  });
});
