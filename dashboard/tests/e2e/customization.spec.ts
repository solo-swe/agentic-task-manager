import type { Page } from '@playwright/test';
import { DEFAULTS, EVERYTHING, expect, openDashboard, openMenu, test } from './helpers';

// Customization (ATM-903, docs/ui-simplification-design.md §5): which tabs a project and All Projects show, in which
// order, kept by atm (the fixture's route) and the same in every window

const tabNames = (page: Page, list = '#graph-section [role=tablist]') =>
  page.locator(`${list} [role=tab]`).allTextContents();
/** Settings' Customize…, from the ⋯ popup */
async function openCustomization(page: Page) {
  await openMenu(page, '#settings-btn');
  await page.locator('#customize-open').click();
  await expect(page.locator('#customize-overlay')).toHaveClass(/open/);
}

test.describe('customization', () => {
  test('a new user’s defaults: a project shows its Kanban alone, no tab row; All projects its Overview, no strip', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.customize(DEFAULTS);
    tasksServer.addProject('second', { meta: { project: 'Second' }, tasks: [] }, 'Second');
    await openDashboard(page, tasksServer, 'standard');
    // Two projects: the landing page is All projects
    await expect(page.locator('#projects-grid')).toBeVisible();
    await expect(page.locator('#projects-overview [role=tablist]')).toHaveCount(0);
    await expect(page.locator('#all-recent-title')).toHaveCount(0);
    await page.goto(`/projects/${tasksServer.projectId}`);
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await expect(page.locator('#graph-section [role=tablist]')).toHaveCount(0);
  });

  test('a link to a tab not shown visits it, dashed, at the row’s end; Add to my tabs makes it one', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.customize(DEFAULTS);
    await openDashboard(page, tasksServer, 'standard', { tab: 'inbox' });
    await expect(page.locator('#panel-inbox')).toBeVisible();
    expect(await tabNames(page)).toEqual(['Kanban', 'Inbox']);
    await expect(page.locator('#tab-inbox')).toHaveClass(/visiting/);
    // Leaving it, it goes
    await page.locator('#tab-kanban').click();
    await expect(page.locator('#graph-section [role=tablist]')).toHaveCount(0);
    await page.goto(`/projects/${tasksServer.projectId}/inbox`);
    await expect(page.locator('#tab-inbox')).toHaveClass(/visiting/);
    await page.locator('#tab-add').click();
    await expect(page.locator('#tab-inbox')).not.toHaveClass(/visiting/);
    await expect(page.locator('#tab-add')).toHaveCount(0);
    // Kept by atm, from the revision read, with the page's token
    await expect.poll(() => tasksServer.customizationChanges.length).toBe(1);
    const [change] = tasksServer.customizationChanges;
    expect(change.ifMatch).toBe('"r2"');
    expect(change.session).toBeTruthy();
    // Kept: a reload shows it as one of the tabs
    await page.reload();
    await page.locator('#tab-kanban').click();
    expect(await tabNames(page)).toEqual(['Kanban', 'Inbox']);
  });

  test('Settings ▸ Customize…: checking a tab adds it, ⌥↑ moves it, the row follows', async ({ page, tasksServer }) => {
    await tasksServer.customize(DEFAULTS);
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await openCustomization(page);
    await page.locator('#customize-default-list').check();
    await page.locator('#customize-default-agents').check();
    await page.locator('#customize-default-agents').press('Alt+ArrowUp');
    await expect(page.locator('#customize-default-agents')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(page.locator('#customize-overlay')).not.toHaveClass(/open/);
    expect(await tabNames(page)).toEqual(['Kanban', 'Task List', 'Agents']);
    // Kept by atm as shown (changes made while one is on its way go after it, the last of them only)
    const shown = () =>
      (tasksServer.customization as typeof DEFAULTS).project_view.filter((t) => t.shown).map((t) => t.tab);
    await expect.poll(shown).toEqual(['kanban', 'list', 'agents']);
  });

  test('a project’s own view: unchecking Use the default project view gives it its own tabs', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.customize(DEFAULTS);
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await openCustomization(page);
    await page.locator('#customize-project-default').uncheck();
    await page.locator('#customize-project-progress').check();
    await page.locator('#customize-project-kanban').uncheck();
    await page.keyboard.press('Escape');
    // Its Kanban hidden: shown as visiting until left
    await page.locator('#tab-progress').click();
    await expect(page.locator('#graph-section [role=tablist]')).toHaveCount(0);
    await expect(page.locator('#panel-progress')).toBeVisible();
    const kept = tasksServer.customization as typeof DEFAULTS & {
      project_views: Record<string, Record<string, unknown>>;
    };
    expect(Object.keys(kept.project_views.default ?? {})).toEqual([tasksServer.projectId]);
    expect(kept.project_view).toEqual(DEFAULTS.project_view);
  });

  test('Show everything asks first, then shows every tab and the strip; Back to the defaults likewise', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.customize(DEFAULTS);
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await openCustomization(page);
    await page.locator('#customize-everything').click();
    await expect(page.locator('#customize-confirm-no')).toBeFocused();
    await page.locator('#customize-confirm-yes').click();
    await expect.poll(() => tasksServer.customization).toEqual(EVERYTHING);
    await page.keyboard.press('Escape');
    expect(await tabNames(page)).toHaveLength(10);
    await page.goto('/projects');
    await expect(page.locator('#all-recent-title')).toBeVisible();
    await openCustomization(page);
    await page.locator('#customize-defaults').click();
    await page.locator('#customize-confirm-yes').click();
    await expect.poll(() => tasksServer.customization).toEqual(DEFAULTS);
  });

  test('a change another window made first is not overwritten: the page says so and shows theirs', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.customize(DEFAULTS);
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await openCustomization(page);
    // Another window's change, after this page read it
    tasksServer.customization = { ...DEFAULTS, timeline_strip: true };
    await tasksServer.customize(tasksServer.customization);
    await page.locator('#customize-default-list').check();
    await expect(page.locator('#customize-problem')).toContainText('another window');
    await expect(page.locator('#customize-default-list')).not.toBeChecked();
    await expect(page.locator('#customize-timeline-strip')).toBeChecked();
  });
});
