import type { Page } from '@playwright/test';
import {
  ALL_FEATURES,
  DEFAULTS,
  EVERYTHING,
  expect,
  leaveSettings,
  loadFixture,
  openCustomization,
  openDashboard,
  openSettings,
  openSettingsSection,
  test,
} from './helpers';

const tabNames = (page: Page, list = '#graph-section [role=tablist]') =>
  page.locator(`${list} [role=tab]`).allTextContents();

const flip = (page: Page, id: string) => page.locator(`label:has(> #${id})`).click();

test.describe('customization', () => {
  test('a new user’s defaults: a project shows its Kanban alone, no tab row; All projects its Overview, no strip', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.customize(DEFAULTS);
    tasksServer.addProject('second', { meta: { project: 'Second' }, tasks: [] }, 'Second');
    await openDashboard(page, tasksServer, 'standard');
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
    await page.locator('#tab-kanban').click();
    await expect(page.locator('#graph-section [role=tablist]')).toHaveCount(0);
    await page.goto(`/projects/${tasksServer.projectId}/inbox`);
    await expect(page.locator('#tab-inbox')).toHaveClass(/visiting/);
    await page.locator('#tab-add').click();
    await expect(page.locator('#tab-inbox')).not.toHaveClass(/visiting/);
    await expect(page.locator('#tab-add')).toHaveCount(0);
    await expect.poll(() => tasksServer.customizationChanges.length).toBe(1);
    const [change] = tasksServer.customizationChanges;
    expect(change.ifMatch).toBe('"r2"');
    expect(change.session).toBeTruthy();
    await page.reload();
    await page.locator('#tab-kanban').click();
    expect(await tabNames(page)).toEqual(['Kanban', 'Inbox']);
  });

  test('Settings ▸ Customize…: checking a tab adds it, ⌥↑ moves it, the row follows', async ({ page, tasksServer }) => {
    await tasksServer.customize(DEFAULTS);
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await openCustomization(page);
    await flip(page, 'customize-project-list');
    await flip(page, 'customize-project-agents');
    await page.locator('#customize-project-agents').press('Alt+ArrowUp');
    await expect(page.locator('#customize-project-agents')).toBeFocused();
    await leaveSettings(page);
    expect(await tabNames(page)).toEqual(['Kanban', 'Task List', 'Agents']);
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
    await flip(page, 'customize-all-list');
    await page.locator('#settings-item-features').click();
    await flip(page, 'customize-timeline-strip');
    await leaveSettings(page);
    expect(await tabNames(page, '#projects-overview [role=tablist]')).toEqual(['Overview', 'Task List']);
    await expect(page.locator('#all-recent-title')).toBeVisible();
    await expect.poll(() => (tasksServer.customization as typeof DEFAULTS).timeline_strip).toBe(true);
    expect((tasksServer.customization as typeof DEFAULTS).project_view).toEqual(DEFAULTS.project_view);
  });

  test('Task cards: a new user’s show their priority only; checked, the kind shows, and labels as color, on Kanban and the Task List', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.customize(DEFAULTS);
    await openDashboard(page, tasksServer, 'v4', { tab: 'kanban' });
    const card = page.locator('.kanban-card[data-id="T-007"]');
    await expect(card.locator('.priority-badge')).toBeVisible();
    await expect(card.locator('.kind-chip, .label-chip, .component-chip, .chip-swatch')).toHaveCount(0);
    await openSettings(page);
    await flip(page, 'customize-chips-kind');
    await page.locator('#customize-chips-kind').press('Alt+ArrowUp');
    await flip(page, 'customize-chips-labels');
    await page.locator('#customize-chips-labels-color').click();
    await expect(page.locator('#customize-chips-labels-color')).toHaveAttribute('aria-checked', 'true');
    await leaveSettings(page);
    await expect(card.locator('.kanban-card-top > .kind-chip')).toHaveText('feature');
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
    await page.goto(`/projects/${tasksServer.projectId}/list`);
    const row = page.locator('.task-card[data-id="T-007"]');
    await expect(row.locator('.kind-chip')).toHaveText('feature');
    await expect(row.locator('.chip-swatch[data-label]').first()).toBeVisible();
  });

  test('Show everything asks first, then shows every tab of both views; Back to the defaults likewise', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.customize({ ...DEFAULTS, pills: 'advanced' });
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await openCustomization(page);
    await page.locator('#customize-everything').click();
    await expect(page.locator('#customize-confirm-no')).toBeFocused();
    await page.locator('#customize-confirm-yes').click();
    const everyTab = {
      ...DEFAULTS,
      pills: 'advanced',
      project_view: EVERYTHING.project_view,
      all_projects_view: EVERYTHING.all_projects_view,
      features: ALL_FEATURES,
      new_project_review: 'async',
      keys: [],
    };
    await expect.poll(() => tasksServer.customization).toEqual(everyTab);
    await leaveSettings(page);
    expect(await tabNames(page)).toHaveLength(10);
    await openCustomization(page);
    await page.locator('#customize-defaults').click();
    await page.locator('#customize-confirm-yes').click();
    await expect
      .poll(() => tasksServer.customization)
      .toEqual({
        ...DEFAULTS,
        features: ALL_FEATURES,
        new_project_review: 'async',
        keys: [],
      });
  });

  test('Settings ▸ Features: a new user’s all off; Inbox turned on shows its tab, off again hides it; View links there', async ({
    page,
    tasksServer,
  }) => {
    const none = ALL_FEATURES.map((f) => ({ ...f, on: false }));
    await tasksServer.customize({ ...DEFAULTS, features: none });
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await openCustomization(page);
    await expect(page.locator('#customize-project-inbox-off')).toContainText('Off in Features');
    await page.locator('#customize-project-inbox-off button').click();
    await expect(page).toHaveURL(/\/settings\/features$/);
    await expect(page.locator('#feature-inbox')).toBeFocused();
    await expect(page.locator('#feature-inbox')).not.toBeChecked();
    await page.locator('label:has(#feature-inbox)').click();
    const on = () =>
      (tasksServer.customization as { features: { feature: string; on: boolean }[] }).features
        .filter((f) => f.on)
        .map((f) => f.feature);
    await expect.poll(on).toEqual(['inbox']);
    await expect(page.locator('#feature-sprints-soon')).toBeVisible();
    await expect(page.locator('#feature-sprints')).toHaveCount(0);
    await leaveSettings(page);
    expect(await tabNames(page)).toEqual(['Kanban', 'Inbox']);
    await openSettings(page);
    await page.locator('#settings-item-features').click();
    await page.locator('label:has(#feature-inbox)').click();
    await expect.poll(on).toEqual([]);
    await leaveSettings(page);
    await expect(page.locator('#graph-section [role=tablist]')).toHaveCount(0);
  });

  test('Settings ▸ Features: Review off hides the empty In Review lane and a card’s review link; on again, both back; a mode chosen is kept', async ({
    page,
    tasksServer,
  }) => {
    const reviewsOn = () =>
      (tasksServer.customization as { features: { feature: string; on: boolean }[] }).features.find(
        (f) => f.feature === 'reviews',
      )?.on;
    await tasksServer.customize({ ...EVERYTHING, features: ALL_FEATURES });
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    const lane = page.locator('#kanban .kanban-column[data-status="in_review"]');
    await expect(lane).toBeVisible();
    await openSettings(page);
    await page.locator('#settings-item-features').click();
    await expect(page.locator('#new-project-review-blocker')).toBeEnabled();
    await page.locator('label:has(#new-project-review-blocker)').click();
    await expect
      .poll(() => (tasksServer.customization as { new_project_review?: string }).new_project_review)
      .toBe('blocker');
    await flip(page, 'feature-reviews');
    await expect.poll(reviewsOn).toBe(false);
    await expect(page.locator('#new-project-review-blocker')).toBeDisabled();
    await expect(page.locator('#new-project-review-none')).toBeChecked();
    await leaveSettings(page);
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await expect(lane).toHaveCount(0);
    const data = loadFixture('standard');
    Object.assign(
      data.tasks.find((t) => t.id === 'T-004')!,
      {
        status: 'in_review',
        code_reviews: [{ id: 'u2', ref: 'CR-2' }],
      },
    );
    tasksServer.use(data);
    await page.reload();
    const card = lane.locator('.kanban-card[data-id="T-004"]');
    await expect(card).toBeVisible();
    await expect(card.locator('.card-review')).toHaveCount(0);
    await openSettings(page);
    await page.locator('#settings-item-features').click();
    await flip(page, 'feature-reviews');
    await expect.poll(reviewsOn).toBe(true);
    await expect(page.locator('#new-project-review-blocker')).toBeChecked();
    await leaveSettings(page);
    await expect(card.locator('.card-review .review-link')).toHaveAttribute('data-review', 'CR-2');
  });

  test('Settings ▸ Features scrolled just past where the title bar compacts: the bar holds still', async ({
    page,
    tasksServer,
  }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await openDashboard(page, tasksServer, 'standard');
    await openSettings(page);
    await page.locator('#settings-item-features').click();
    await page.evaluate(() => window.scrollTo(0, 14));
    await page.waitForTimeout(400);
    const header = page.locator('header.topbar');
    const heights = new Set<number>();
    for (let i = 0; i < 10; i++) {
      heights.add(Math.round((await header.boundingBox())!.height));
      await page.waitForTimeout(50);
    }
    expect([...heights]).toHaveLength(1);
  });

  test('a link to a feature turned off still opens it, saying so; Turn on turns it on and keeps its tab', async ({
    page,
    tasksServer,
  }) => {
    const none = ALL_FEATURES.map((f) => ({ ...f, on: false }));
    await tasksServer.customize({ ...DEFAULTS, features: none });
    await openDashboard(page, tasksServer, 'standard', { tab: 'inbox' });
    await expect(page.locator('#panel-inbox')).toBeVisible();
    await expect(page.locator('#tab-off')).toHaveText('Inbox is off');
    await page.locator('#tab-add').click();
    await expect(page.locator('#tab-off')).toHaveCount(0);
    await expect(page.locator('#tab-inbox')).not.toHaveClass(/visiting/);
    const inbox = () =>
      (tasksServer.customization as { features: { feature: string; on: boolean }[] }).features.find(
        (f) => f.feature === 'inbox',
      )?.on;
    await expect.poll(inbox).toBe(true);
  });

  test('the Settings search keeps the sections it finds; Back leaves Settings in one step', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await openSettings(page);
    await expect(page).toHaveURL(/\/settings$/);
    await page.locator('#settings-item-documents').click();
    await page.locator('#settings-item-about').click();
    await expect(page).toHaveURL(/\/settings\/about$/);
    await page.locator('#settings-search').fill('theme');
    await expect(page.locator('#settings-list button')).toHaveText(['Look']);
    await expect(page.locator('#settings-look')).toBeVisible();
    await page.locator('#settings-search').fill('zzz');
    await expect(page.locator('#settings-none')).toBeVisible();
    await leaveSettings(page);
    await expect(page.locator('#panel-kanban')).toBeVisible();
  });

  test('a change another window made first is not overwritten: the page says so and shows theirs', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.customize(DEFAULTS);
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await openCustomization(page);
    tasksServer.customization = { ...DEFAULTS, timeline_strip: true };
    await tasksServer.customize(tasksServer.customization);
    await flip(page, 'customize-project-list');
    await expect(page.locator('#customize-problem')).toContainText('another window');
    await expect(page.locator('#customize-project-list')).not.toBeChecked();
    await page.locator('#settings-item-features').click();
    await expect(page.locator('#customize-timeline-strip')).toBeChecked();
  });

  test('Settings ▸ Keys: the key column starts at one x on every row, across the groups (ATM-1426)', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, 'standard');
    await openSettingsSection(page, 'keys');
    const starts = await page
      .locator('#settings-keys .key-field-cell')
      .evaluateAll((cells) => cells.map((c) => Math.round(c.getBoundingClientRect().left)));
    expect(starts.length).toBeGreaterThan(9);
    expect(new Set(starts).size).toBe(1);
  });
});
