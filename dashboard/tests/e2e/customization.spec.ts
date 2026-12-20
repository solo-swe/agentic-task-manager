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
  test,
} from './helpers';

// Customization (ATM-903, docs/ui-simplification-design.md §5): which tabs a project and All Projects show, in which
// order, kept by atm (the fixture's route) and the same in every window

const tabNames = (page: Page, list = '#graph-section [role=tablist]') =>
  page.locator(`${list} [role=tab]`).allTextContents();

/** A switch turned over as the user does: a click on it, its label (its box is drawn by the track beside it) */
const flip = (page: Page, id: string) => page.locator(`label:has(> #${id})`).click();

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
    await flip(page, 'customize-project-list');
    await flip(page, 'customize-project-agents');
    await page.locator('#customize-project-agents').press('Alt+ArrowUp');
    await expect(page.locator('#customize-project-agents')).toBeFocused();
    await leaveSettings(page);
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
    await flip(page, 'customize-all-list');
    // The strip: an option of Features ▸ Timeline (ATM-964)
    await page.locator('#settings-item-features').click();
    await flip(page, 'customize-timeline-strip');
    await leaveSettings(page);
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
    // Settings ▸ Look ▸ Task cards (ATM-964)
    await openSettings(page);
    await flip(page, 'customize-chips-kind');
    await page.locator('#customize-chips-kind').press('Alt+ArrowUp');
    await flip(page, 'customize-chips-labels');
    await page.locator('#customize-chips-labels-color').click();
    await expect(page.locator('#customize-chips-labels-color')).toHaveAttribute('aria-checked', 'true');
    await leaveSettings(page);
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
    // Every tab of both views; the rest (the cards' chips, the strip, the pills, the features) as it was (ATM-964)
    const everyTab = {
      ...DEFAULTS,
      pills: 'advanced',
      project_view: EVERYTHING.project_view,
      all_projects_view: EVERYTHING.all_projects_view,
      features: ALL_FEATURES,
      // Not chosen: async, as new projects were before (ATM-1119)
      new_project_review: 'async',
    };
    await expect.poll(() => tasksServer.customization).toEqual(everyTab);
    await leaveSettings(page);
    expect(await tabNames(page)).toHaveLength(10);
    // Back to the defaults: the tabs and the pills a new user's
    await openCustomization(page);
    await page.locator('#customize-defaults').click();
    await page.locator('#customize-confirm-yes').click();
    await expect
      .poll(() => tasksServer.customization)
      .toEqual({
        ...DEFAULTS,
        features: ALL_FEATURES,
        new_project_review: 'async',
      });
  });

  // ATM-964, docs/settings-page-design.md §3.4
  test('Settings ▸ Features: a new user’s all off; Inbox turned on shows its tab, off again hides it; View links there', async ({
    page,
    tasksServer,
  }) => {
    const none = ALL_FEATURES.map((f) => ({ ...f, on: false }));
    await tasksServer.customize({ ...DEFAULTS, features: none });
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await openCustomization(page);
    // Its tab listed, off, with a link to its switch
    await expect(page.locator('#customize-project-inbox-off')).toContainText('Off in Features');
    await page.locator('#customize-project-inbox-off button').click();
    await expect(page).toHaveURL(/\/settings\/features$/);
    await expect(page.locator('#feature-inbox')).toBeFocused();
    await expect(page.locator('#feature-inbox')).not.toBeChecked();
    // A switch is its label (the box itself is drawn by the track beside it)
    await page.locator('label:has(#feature-inbox)').click();
    const on = () =>
      (tasksServer.customization as { features: { feature: string; on: boolean }[] }).features
        .filter((f) => f.on)
        .map((f) => f.feature);
    await expect.poll(on).toEqual(['inbox']);
    // Sprints, Releases and Forecasts to come: no switch yet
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

  // ATM-1119: Review is a switch: off hides the review lane and the review links, never a task; on brings them back.
  // Under it, the review mode new projects start with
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
    // Off: the empty lane goes
    await openSettings(page);
    await page.locator('#settings-item-features').click();
    await expect(page.locator('#new-project-review-blocker')).toBeEnabled();
    await page.locator('label:has(#new-project-review-blocker)').click();
    await expect
      .poll(() => (tasksServer.customization as { new_project_review?: string }).new_project_review)
      .toBe('blocker');
    await flip(page, 'feature-reviews');
    await expect.poll(reviewsOn).toBe(false);
    // Off, the choice shows none, disabled, and is kept for when it is on again
    await expect(page.locator('#new-project-review-blocker')).toBeDisabled();
    await expect(page.locator('#new-project-review-none')).toBeChecked();
    await leaveSettings(page);
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await expect(lane).toHaveCount(0);
    // A task in review keeps its lane, without its review link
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
    // On again: the link is back, and the mode chosen before
    await openSettings(page);
    await page.locator('#settings-item-features').click();
    await flip(page, 'feature-reviews');
    await expect.poll(reviewsOn).toBe(true);
    await expect(page.locator('#new-project-review-blocker')).toBeChecked();
    await leaveSettings(page);
    await expect(card.locator('.card-review .review-link')).toHaveAttribute('data-review', 'CR-2');
  });

  // An "Off in Features" link scrolls Features to the switch, which can leave it just past where the title bar
  // compacts: the shrinking bar used to scroll it back under that point, and the bar flickered between its sizes for
  // as long as the page stayed open (compactAt, scroll.ts)
  test('Settings ▸ Features scrolled just past where the title bar compacts: the bar holds still', async ({
    page,
    tasksServer,
  }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await openDashboard(page, tasksServer, 'standard');
    await openSettings(page);
    await page.locator('#settings-item-features').click();
    await page.evaluate(() => window.scrollTo(0, 14));
    // Settled (the bar changes size in a transition), it stays one size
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
    // Another window's change, after this page read it
    tasksServer.customization = { ...DEFAULTS, timeline_strip: true };
    await tasksServer.customize(tasksServer.customization);
    await flip(page, 'customize-project-list');
    await expect(page.locator('#customize-problem')).toContainText('another window');
    await expect(page.locator('#customize-project-list')).not.toBeChecked();
    // Theirs shown: the strip on, in Features ▸ Timeline
    await page.locator('#settings-item-features').click();
    await expect(page.locator('#customize-timeline-strip')).toBeChecked();
  });
});
