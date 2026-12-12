// Workspaces in the web app (ADR-003 §5, T-457): the /w/<w> addresses, `/` opening the workspace opened last, and
// another workspace reached through the ⋯ menu's Workspaces…, never a selector beside the chevron (ATM-907, ATM-964,
// docs/ui-simplification-design.md §4)
import type { Page } from '@playwright/test';
import { addressOf, expect, openDashboard, test } from './helpers';

const PROJECT_PAGE = (id: string) => new RegExp(`^/projects/${id}(\\?|$)`);
/** The chevron's projects, by name */
async function chevronProjects(page: Page) {
  await page.locator('#project-selector').click();
  return page.locator('#project-menu [role=option] .project-option-name').allTextContents();
}

test.describe('workspaces', () => {
  test('with one workspace the addresses have no /w/', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project');
    expect(addressOf(page)).toMatch(PROJECT_PAGE(tasksServer.projectId));
  });

  test('with two, nothing beside the chevron; the ⋯ menu’s Workspaces… opens another, and back again', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.workspaces(['work']);
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project');
    // The title row: the title and the chevron, last; no workspace selector
    await expect(page.locator('#workspace-selector')).toHaveCount(0);
    await expect(page.locator('.title-row > .project-selector:last-child')).toBeVisible();
    // The chevron: this workspace's projects only; the others are the ⋯ menu's Workspaces…
    expect(await chevronProjects(page)).toEqual(['Standard Project']);
    await page.keyboard.press('Escape');
    await page.locator('#settings-btn').click();
    await page.locator('#workspaces-open').click();
    await page.locator('#workspaces-list .workspace-row', { hasText: 'work' }).click();
    await expect(page.locator('#workspace-make-active')).toHaveCount(0);
    await page.locator('#workspace-open').click();
    // Its own projects (none here): how to add one, and the way back, in the workspace's address
    await expect.poll(() => addressOf(page)).toBe('/w/work');
    await expect(page.locator('#no-projects')).toBeVisible();
    await expect(page.locator('#project-selector')).toHaveCount(0);

    await page.locator('#no-projects-configure').click();
    await expect.poll(() => addressOf(page)).toMatch(/^\/w\/work\/workspaces/);
    await page.locator('#workspaces-list .workspace-row', { hasText: 'default' }).click();
    await page.locator('#workspace-open').click();
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project');
    await expect.poll(() => addressOf(page)).toMatch(PROJECT_PAGE(tasksServer.projectId));
  });

  test('/ opens the workspace opened last; a /w/<w> address opens that workspace', async ({ page, tasksServer }) => {
    tasksServer.workspaces(['work'], 'work');
    await openDashboard(page, tasksServer, 'standard');
    await expect.poll(() => addressOf(page)).toBe('/w/work');
    await expect(page.locator('#no-projects')).toBeVisible();

    await page.goto(`/w/default/projects/${tasksServer.projectId}`);
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project');
    await expect.poll(() => addressOf(page)).toMatch(PROJECT_PAGE(tasksServer.projectId));
  });
});
