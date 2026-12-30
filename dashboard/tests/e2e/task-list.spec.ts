import { expect, openDashboard, test } from './helpers';

test.describe('the Task List by keys (ATM-1431)', () => {
  test('Up and Down should move through the rows, Space open a row’s details, Escape close them back on the row', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, 'standard', { tab: 'list' });
    const names = page.locator('#phases .task-card .task-name');
    await expect(names.first()).toBeVisible();
    await expect(names.nth(1)).toHaveAttribute('tabindex', '-1');
    await expect(names.first()).not.toHaveAttribute('tabindex', '-1');
    await names.first().focus();
    await page.keyboard.press('ArrowDown');
    await expect(names.nth(1)).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await expect(names.nth(2)).toBeFocused();
    await page.keyboard.press('ArrowUp');
    await expect(names.nth(1)).toBeFocused();
    const second = await names.nth(1).textContent();

    await page.keyboard.press(' ');
    await expect(page.locator('#detail-panel h3')).toContainText(second!);
    await page.keyboard.press('Escape');
    await expect(page.locator('#detail-overlay.open')).toHaveCount(0);
    await expect(names.nth(1)).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(page.locator('#detail-panel h3')).toContainText(second!);
  });
});
