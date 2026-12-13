import type { Page } from '@playwright/test';
import { expect, openDashboard, openMenu, openSettings, test } from './helpers';

// FR-2: light and dark modes. The dashboard follows the OS (prefers-color-scheme) until a mode is chosen; the
// choice is remembered per browser and applied before the first paint.
const html = (page: Page) => page.locator('html');
/** The mode is in the ⋯ menu, top right (T-323); the theme is Settings ▸ Look's (ATM-964) */
const menu = (page: Page) => openMenu(page, '#settings-btn');
const themeSelect = (page: Page) => page.locator('#settings-theme');
const bodyBackground = (page: Page) => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
const DARK_BG = 'rgb(13, 17, 23)';
const LIGHT_BG = 'rgb(255, 255, 255)';

test.describe('light and dark mode', () => {
  test('System follows the OS setting, also when it changes while the page is open', async ({ page, tasksServer }) => {
    await page.emulateMedia({ colorScheme: 'light' });
    await openDashboard(page, tasksServer, 'standard');
    await menu(page);
    await expect(page.locator('.mode-btn[data-mode="system"]')).toHaveAttribute('aria-pressed', 'true');
    await expect(html(page)).toHaveAttribute('data-mode', 'light');
    expect(await bodyBackground(page)).toBe(LIGHT_BG);
    await page.emulateMedia({ colorScheme: 'dark' });
    await expect(html(page)).toHaveAttribute('data-mode', 'dark');
    expect(await bodyBackground(page)).toBe(DARK_BG);
  });

  test('choosing Light or Dark overrides the OS and is remembered', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard'); // tests run with a dark OS setting
    await menu(page);
    await page.locator('.mode-btn[data-mode="light"]').click();
    await expect(html(page)).toHaveAttribute('data-mode', 'light');
    await expect(page.locator('.mode-btn[data-mode="light"]')).toHaveAttribute('aria-pressed', 'true');
    await page.reload();
    await expect(html(page)).toHaveAttribute('data-mode', 'light');
    expect(await bodyBackground(page)).toBe(LIGHT_BG);
    await menu(page);
    await page.locator('.mode-btn[data-mode="dark"]').click();
    await page.emulateMedia({ colorScheme: 'light' });
    await expect(html(page)).toHaveAttribute('data-mode', 'dark');
  });

  test('the stored mode is applied before anything is painted', async ({ page, tasksServer }) => {
    // Record the mode at the moment <body> is created: nothing can be painted before that
    await page.addInitScript(() => {
      localStorage.setItem('atm-dashboard', JSON.stringify({ mode: 'light', autoRefresh: false }));
      new MutationObserver((_, observer) => {
        if (!document.body) return;
        (window as unknown as { modeAtBody: string }).modeAtBody = document.documentElement.dataset.mode ?? 'unset';
        observer.disconnect();
      }).observe(document, { childList: true, subtree: true }); // <html> doesn't exist yet when this runs
    });
    await openDashboard(page, tasksServer, 'standard');
    expect(await page.evaluate(() => (window as unknown as { modeAtBody: string }).modeAtBody)).toBe('light');
  });

  test('broken or blocked storage falls back to the OS setting', async ({ page, tasksServer }) => {
    await page.addInitScript(() => localStorage.setItem('atm-dashboard', '{not json'));
    await page.emulateMedia({ colorScheme: 'light' });
    await openDashboard(page, tasksServer, 'standard');
    await expect(html(page)).toHaveAttribute('data-mode', 'light');
    await expect(html(page)).toHaveAttribute('data-theme', 'default');
  });
});

test.describe('themes', () => {
  const tokens = (page: Page) =>
    page.evaluate(() => {
      const s = getComputedStyle(document.documentElement);
      return { bg: s.getPropertyValue('--bg').trim(), accent: s.getPropertyValue('--accent').trim() };
    });

  test('picking a theme in Settings ▸ Look changes the colors, per mode, and is remembered', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, 'standard');
    await openSettings(page);
    // The drawn boards' palettes are themes too (their board is Look's Board, ATM-964); Custom is one's own colors
    await expect(themeSelect(page).locator('option')).toHaveText([
      'Default',
      'Nord',
      'Solarized',
      'Catppuccin',
      'Tokyo Night',
      'Ayu',
      'Night Owl',
      'Gruvbox',
      'Noctis',
      'Sublime Material',
      'High contrast',
      'Blackboard',
      'Notebook',
      'Custom',
    ]);
    const before = await tokens(page);
    await themeSelect(page).selectOption('nord');
    await expect(themeSelect(page)).toHaveValue('nord');
    await expect(html(page)).toHaveAttribute('data-theme', 'nord');
    expect(await tokens(page)).toEqual({ bg: '#2e3440', accent: '#88c0d0' });
    expect(await tokens(page)).not.toEqual(before);
    await page.locator('#settings-mode-light').click();
    expect((await tokens(page)).bg).toBe('#eceff4');
    await page.reload();
    await expect(themeSelect(page)).toHaveValue('nord');
    await expect(html(page)).toHaveAttribute('data-theme', 'nord');
    await expect(html(page)).toHaveAttribute('data-mode', 'light');
  });

  test('an unknown stored theme falls back to Default', async ({ page, tasksServer }) => {
    await page.addInitScript(() => localStorage.setItem('atm-dashboard', JSON.stringify({ theme: 'vaporwave' })));
    await openDashboard(page, tasksServer, 'standard');
    await openSettings(page);
    await expect(themeSelect(page)).toHaveValue('default');
    await expect(html(page)).toHaveAttribute('data-theme', 'default');
    expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor)).toBe(DARK_BG);
  });

  test('the theme is a compact combo box, labeled Color theme, with the current theme', async ({
    page,
    tasksServer,
  }) => {
    await page.addInitScript(() => localStorage.setItem('atm-dashboard', JSON.stringify({ theme: 'noctis' })));
    await openDashboard(page, tasksServer, 'standard');
    await openSettings(page);
    await expect(page.getByLabel('Color theme', { exact: true })).toHaveValue('noctis');
    // One line, not a list of every theme
    expect((await themeSelect(page).boundingBox())!.height).toBeLessThan(40);
  });

  test('the keyboard: typing a letter on the theme picks one', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard');
    await openSettings(page);
    await themeSelect(page).focus();
    await page.keyboard.type('g');
    await expect(html(page)).toHaveAttribute('data-theme', 'gruvbox');
    await expect(themeSelect(page)).toHaveValue('gruvbox');
  });

  test('the ⋯ button opens the menu and Escape closes it', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard');
    const button = page.locator('#settings-btn');
    await expect(button).toHaveAccessibleName('Menu');
    await button.click();
    await expect(button).toHaveAttribute('aria-expanded', 'true');
    await expect(page.locator('#settings-menu')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.locator('#settings-menu')).toHaveCount(0);
  });
});
