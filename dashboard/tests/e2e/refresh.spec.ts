import type { Page } from '@playwright/test';
import {
  expect,
  filterButton,
  loadFixture,
  matchCount,
  openDashboard,
  openFilters,
  leaveSettings,
  openSettingsSection,
  test,
} from './helpers';

/** standard.json with T-005 marked done. */
function standardWithT005Done() {
  const data = loadFixture('standard');
  data.tasks.find((t) => t.id === 'T-005')!.status = 'done';
  return data;
}

/** The progress pill in the top bar, named "Progress 42%, 5 of 12 tasks done" */
const progress = (page: Page) => page.locator('#progress-card');

test.describe('reload', () => {
  test('the Reload button re-fetches and re-renders', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard', { tab: 'list' });
    await expect(progress(page)).toHaveAccessibleName('Progress 45%, 5 of 11 tasks done');
    // A change atm's watcher missed: the button is what shows it
    tasksServer.use(standardWithT005Done());
    await page.locator('#reload-btn').click();
    await expect(progress(page)).toHaveAccessibleName('Progress 55%, 6 of 11 tasks done');
    await expect(page.locator('.task-card[data-id="T-005"]')).toHaveClass(/status-done/);
    expect(tasksServer.requests).toBe(2);
  });

  test('active filters survive a reload', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard', { tab: 'list' });
    await openFilters(page);
    await filterButton(page, 'sprint', 'Phase 1').click();
    tasksServer.use(standardWithT005Done());
    await page.locator('#reload-btn').click();
    await expect(page.locator('.task-card[data-id="T-005"]')).toHaveClass(/status-done/);
    await expect(matchCount(page)).toHaveText('4 of 12 tasks');
    await expect(filterButton(page, 'sprint', 'Phase 1')).toHaveClass(/active/);
  });
});

// The page asks atm serve to answer when the project changes, and reads again each time (ATM-1213): no timer, no
// auto-refresh to set
test.describe('live updates', () => {
  const requests = (tasksServer: { requests: number }) => expect.poll(() => tasksServer.requests);

  test.beforeEach(async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard', { tab: 'list' });
    await expect.poll(() => tasksServer.waitsForChanges).toBeGreaterThan(0);
  });

  test('a change atm tells shows without a reload, and the page waits for the next', async ({ page, tasksServer }) => {
    await expect.poll(() => tasksServer.waitsForChanges).toBeGreaterThan(0);
    const waits = tasksServer.waitsForChanges;
    tasksServer.use(standardWithT005Done()).changed();
    await expect(progress(page)).toHaveAccessibleName('Progress 55%, 6 of 11 tasks done');
    await expect(page.locator('.task-card[data-id="T-005"]')).toHaveClass(/status-done/);
    await expect.poll(() => tasksServer.waitsForChanges).toBeGreaterThan(waits);
  });

  test('nothing is read until atm tells of a change: no timer', async ({ page, tasksServer }) => {
    await page.clock.install();
    const before = tasksServer.requests;
    await page.clock.runFor(60_000);
    expect(tasksServer.requests).toBe(before);
  });

  test('an answer with nothing changed is a 304: nothing is parsed or re-rendered', async ({ page, tasksServer }) => {
    // A marker on a rendered card survives only if the card isn't rendered again
    await page.locator('.task-card[data-id="T-005"]').evaluate((el) => el.setAttribute('data-marker', '1'));
    const before = tasksServer.requests;
    tasksServer.changed();
    await requests(tasksServer).toBe(before + 1);
    expect(tasksServer.notModified).toBe(1);
    await expect(page.locator('.task-card[data-id="T-005"][data-marker="1"]')).toHaveCount(1);
  });

  test('no auto-refresh to set, and no interval on the reload button', async ({ page }) => {
    await expect(page.locator('#reload-btn .refresh-state')).toHaveCount(0);
    await openSettingsSection(page, 'general');
    await expect(page.locator('#auto-refresh-check')).toHaveCount(0);
    await expect(page.locator('#general-live')).toHaveText('The page updates as tasks change.');
    await leaveSettings(page);
  });
});

test('the ⋯ menu: the mode, then Settings…, Workspaces…, What’s new and Help; closes on Escape and on a click outside (T-323, ATM-964)', async ({
  page,
  tasksServer,
}) => {
  await openDashboard(page, tasksServer, 'standard');
  const button = page.locator('#settings-btn');
  await button.click();
  const settings = page.locator('#settings-menu');
  await expect(settings).toBeVisible();
  await expect(settings.locator('.menu-label')).toHaveText(['Mode']);
  // The rest of the settings are on the Settings page
  await expect(settings.locator('.menu-item')).toHaveText(['Settings…⌘,', 'Workspaces…', /^What’s new/, 'Help']);
  await expect(button).toHaveAttribute('aria-expanded', 'true');
  await page.keyboard.press('Escape');
  await expect(settings).toHaveCount(0);
  await button.click();
  await page.locator('h1').click();
  await expect(settings).toHaveCount(0);
});
