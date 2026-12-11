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
    await page.locator('#customize-project-list').check();
    await page.locator('#customize-project-agents').check();
    await page.locator('#customize-project-agents').press('Alt+ArrowUp');
    await expect(page.locator('#customize-project-agents')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(page.locator('#customize-overlay')).not.toHaveClass(/open/);
    expect(await tabNames(page)).toEqual(['Kanban', 'Task List', 'Agents']);
    // Kept by atm as shown (changes made while one is on its way go after it, the last of them only)
    const shown = () =>
      (tasksServer.customization as typeof DEFAULTS).project_view.filter((t) => t.shown).map((t) => t.tab);
    await expect.poll(shown).toEqual(['kanban', 'list', 'agents']);
  });

  test('the All Projects view: checking Task List and the strip shows them on All projects', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.customize(DEFAULTS);
    tasksServer.addProject('second', { meta: { project: 'Second' }, tasks: [] }, 'Second');
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#projects-grid')).toBeVisible();
    await openCustomization(page);
    await page.locator('#customize-all-list').check();
    await page.locator('#customize-timeline-strip').check();
    await page.keyboard.press('Escape');
    expect(await tabNames(page, '#projects-overview [role=tablist]')).toEqual(['Overview', 'Task List']);
    await expect(page.locator('#all-recent-title')).toBeVisible();
    // The project view is unchanged
    await expect.poll(() => (tasksServer.customization as typeof DEFAULTS).timeline_strip).toBe(true);
    expect((tasksServer.customization as typeof DEFAULTS).project_view).toEqual(DEFAULTS.project_view);
  });

  // ATM-905, §5.2: the cards' chips
  test('Task cards: a new user’s show their priority only; checked, the kind shows, and labels as color, on Kanban and the Task List', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.customize(DEFAULTS);
    // T-007: a feature labeled api, in progress
    await openDashboard(page, tasksServer, 'v4', { tab: 'kanban' });
    const card = page.locator('.kanban-card[data-id="T-007"]');
    await expect(card.locator('.priority-badge')).toBeVisible();
    await expect(card.locator('.kind-chip, .label-chip, .component-chip, .chip-swatch')).toHaveCount(0);
    await openCustomization(page);
    await page.locator('#customize-chips-kind').check();
    await page.locator('#customize-chips-kind').press('Alt+ArrowUp');
    await page.locator('#customize-chips-labels').check();
    await page.locator('#customize-chips-labels-look').selectOption('color');
    await page.keyboard.press('Escape');
    await expect(card.locator('.kanban-card-top > .kind-chip')).toHaveText('feature');
    // The kind first now, then the priority
    await expect(card.locator('.kind-chip + .priority-badge')).toHaveCount(1);
    await expect(card.locator('.label-chip')).toHaveCount(0);
    const swatches = card.locator('.chip-swatch[data-label]');
    await expect(swatches.first()).toHaveAttribute('role', 'img');
    await expect(swatches.first()).toHaveAttribute('aria-label', /^Label: /);
    const kept = () => (tasksServer.customization as typeof DEFAULTS).card_chips.filter((c) => c.shown);
    await expect.poll(kept).toEqual([
      { chip: 'kind', shown: true, look: 'text' },
      { chip: 'priority', shown: true, look: 'text' },
      { chip: 'labels', shown: true, look: 'color' },
    ]);
    // The Task List's cards the same
    await page.goto(`/projects/${tasksServer.projectId}/list`);
    const row = page.locator('.task-card[data-id="T-007"]');
    await expect(row.locator('.kind-chip')).toHaveText('feature');
    await expect(row.locator('.chip-swatch[data-label]').first()).toBeVisible();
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
    await page.locator('#customize-project-list').check();
    await expect(page.locator('#customize-problem')).toContainText('another window');
    await expect(page.locator('#customize-project-list')).not.toBeChecked();
    await expect(page.locator('#customize-timeline-strip')).toBeChecked();
  });
});
