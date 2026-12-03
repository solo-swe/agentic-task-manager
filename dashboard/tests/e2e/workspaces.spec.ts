// Workspaces (ADR-003 §5, T-457): the switcher next to the project selector when there are several, the /w/<w>
// addresses, and `/` opening the workspace opened last.
import type { Page } from '@playwright/test';
import { addressOf, expect, openDashboard, test } from './helpers';

/** The switcher's workspace: its name (its mark beside it is decoration, ATM-846) */
const shownName = (page: Page) => page.locator('#workspace-selector .workspace-name');

test.describe('workspaces', () => {
  test('with one workspace there is no switcher, and the addresses have no /w/', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project');
    await expect(page.locator('#workspace-selector')).toHaveCount(0);
    expect(addressOf(page)).toMatch(new RegExp(`^/projects/${tasksServer.projectId}(\\?|$)`));
  });

  test('the switcher lists the workspaces; choosing one opens its page, and back again', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.workspaces(['work']);
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project');
    await expect(shownName(page)).toHaveText('default');
    await page.locator('#workspace-selector').click();
    await expect(page.locator('#workspace-menu .workspace-option')).toHaveText([/default/, /work\s*0 projects/]);
    await expect(page.locator('.workspace-option[data-id="default"]')).toHaveAttribute('aria-current', 'true');
    await page.locator('.workspace-option[data-id="work"]').click();
    // Its own projects (none here): how to add one, in the workspace's address
    await expect(shownName(page)).toHaveText('work');
    await expect.poll(() => addressOf(page)).toBe('/w/work');
    await expect(page.locator('#workspace-menu')).toHaveCount(0);

    await page.locator('#workspace-selector').click();
    await page.locator('.workspace-option[data-id="default"]').click();
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project');
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${tasksServer.projectId}(\\?|$)`));
  });

  test('/ opens the workspace opened last; a /w/<w> address opens that workspace', async ({ page, tasksServer }) => {
    tasksServer.workspaces(['work'], 'work');
    await openDashboard(page, tasksServer, 'standard');
    await expect.poll(() => addressOf(page)).toBe('/w/work');
    await expect(shownName(page)).toHaveText('work');

    await page.goto(`/w/default/projects/${tasksServer.projectId}`);
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project');
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${tasksServer.projectId}(\\?|$)`));
  });

  // ATM-846: each workspace by its mark (its icon, ATM-885, else its initial, on its color) and its name
  test('the switcher shows each workspace’s icon or initial, its color and its name', async ({ page, tasksServer }) => {
    tasksServer.workspaces(['work', 'home']);
    await page.route('**/api/v2/workspaces', (route) =>
      route.fulfill({
        json: {
          workspaces: [
            { id: 'default', projects: 1 },
            { id: 'work', projects: 0, name: 'Work', icon: 'briefcase', color: 'blue' },
            { id: 'home', projects: 0, name: 'Home', color: 'green' },
          ],
          recent: 'default',
        },
      }),
    );
    await openDashboard(page, tasksServer, 'standard');
    await expect(shownName(page)).toHaveText('default');
    await page.locator('#workspace-selector').click();
    const option = (id: string) => page.locator(`.workspace-option[data-id="${id}"]`);
    await expect(option('work').locator('.workspace-option-name')).toHaveText('Work');
    await expect(option('work').locator('.workspace-mark svg')).toBeVisible();
    await expect(option('work').locator('.workspace-mark')).toHaveAttribute('data-icon', 'briefcase');
    await expect(option('home').locator('.workspace-mark')).toHaveText('H');
    await expect(option('default').locator('.workspace-mark')).toHaveText('D');
    // Its color: the palette's, not the neutral one the default has
    const colorOf = (id: string) =>
      option(id)
        .locator('.workspace-mark')
        .evaluate((el) => getComputedStyle(el).color);
    expect(await colorOf('work')).not.toBe(await colorOf('default'));
    expect(await colorOf('home')).not.toBe(await colorOf('work'));
    await option('work').click();
    await expect(shownName(page)).toHaveText('Work');
  });
});
