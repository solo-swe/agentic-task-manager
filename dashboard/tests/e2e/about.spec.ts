import { addressOf, expect, leaveSettings, openDashboard, test } from './helpers';

test.describe('About', () => {
  test('opens from the footer as Settings ▸ About, at its address; Back returns to the page it came from', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await page.locator('#footer-about').click();
    await expect(page.locator('#settings-about')).toBeVisible();
    await expect(page.locator('#settings-item-about')).toHaveAttribute('aria-current', 'page');
    expect(addressOf(page)).toBe('/settings/about');
    await expect(page.locator('#about-facts')).toContainText('Hakan Serce');
    await expect(page.locator('#about-version')).not.toBeEmpty();
    await expect(page.locator('#about-corridor')).toHaveText(/^corridor \d+\.\d+\.\d+ \(Apache-2\.0\)$/);
    await expect(page.locator('#about-corridor a')).toHaveAttribute('href', 'https://github.com/solo-swe/corridor');
    await leaveSettings(page);
    await expect(page.locator('#panel-kanban')).toBeVisible();
  });
});
