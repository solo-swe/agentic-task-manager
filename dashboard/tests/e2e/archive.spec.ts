// The archive (D-5.2 to D-5.4): tasks-archive.json is loaded only when a view needs history.
import {
  closeFilters,
  expect,
  loadFixture,
  matchCount,
  openDashboard,
  openFilters,
  test,
  type TasksData,
} from './helpers';

/** standard.json after `atm archive` moved three tasks: meta.archived says so, and T-001 depends on one of them */
function archivedProject(): TasksData {
  const data = loadFixture('standard');
  data.meta = { ...data.meta, archived: 3 };
  data.tasks.find((t) => t.id === 'T-001')!.dependencies = ['T-090'];
  return data;
}

test.describe('archive', () => {
  test('is not loaded by the lists; the header counts it from meta', async ({ page, tasksServer }) => {
    tasksServer.archive('archive');
    await openDashboard(page, tasksServer, archivedProject(), { tab: 'list' });
    await expect(page.locator('#archived-count')).toHaveText('3 archived');
    await expect(page.locator('#subtitle')).toContainText('12 tasks across 3 sprints · 3 archived — loaded');
    await expect(page.locator('.task-card')).toHaveCount(12);
    await page.getByRole('tab', { name: 'Kanban', exact: true }).click();
    await page.getByRole('tab', { name: 'Dependencies' }).click();
    expect(tasksServer.archiveRequests).toBe(0);
  });

  test('one click away: the subtitle’s count toggles Include archived; the List’s note shows them (T-354)', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.archive('archive');
    await openDashboard(page, tasksServer, archivedProject(), { tab: 'list' });
    const count = page.locator('#archived-count');
    // The subtitle's count turns it on, and off again. Clicked first, before anything scrolls: scrolled down, the
    // title bar collapses and hides the subtitle (a click there raced the collapse on CI)
    await count.click();
    await expect(page.locator('.task-card')).toHaveCount(15);
    await expect(count).toHaveText('showing 3 archived');
    await expect(count).toHaveAttribute('aria-pressed', 'true');
    await openFilters(page);
    await expect(page.locator('#include-archived')).toBeChecked();
    await closeFilters(page);
    await count.click();
    await expect(page.locator('.task-card')).toHaveCount(12);
    await expect(count).toHaveText('3 archived');
    // At the end of the List: how many are hidden, and a way to show them
    const note = page.locator('#list-archived-toggle');
    await expect(note).toHaveText('3 archived tasks hidden · show');
    await note.click();
    await expect(page.locator('.task-card')).toHaveCount(15);
    await expect(note).toHaveCount(0);
    // Text and state only from here: the subtitle may be hidden now
    await expect(count).toHaveText('showing 3 archived');
    await expect(count).toHaveAttribute('aria-pressed', 'true');
  });

  test('"Include archived" loads it: search, lists and the graph show archived tasks', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.archive('archive');
    await openDashboard(page, tasksServer, archivedProject(), { tab: 'list' });
    // At the foot of the filter popup (T-323)
    await openFilters(page);
    await page.locator('#include-archived').check();
    await closeFilters(page);
    await expect(page.locator('.task-card')).toHaveCount(15);
    await expect(matchCount(page)).toHaveText('15 of 15 tasks');
    // The archive's tasks as the List's own pages (ATM-1218), never its whole load
    expect(tasksServer.listRequests.some((q) => q.includes('archived=true'))).toBe(true);
    expect(tasksServer.archiveRequests).toBe(0);
    await page.locator('#task-search').fill('guidelines');
    await expect(page.locator('.task-card')).toHaveCount(1);
    await page.locator('.task-card[data-id="T-091"] .task-name').click();
    await expect(page.locator('#detail-archived')).toBeVisible();
    await page.keyboard.press('Escape');
    await page.locator('#task-search').fill('');
    await page.getByRole('tab', { name: 'Dependencies' }).click();
    await expect(page.locator('#dep-graph [data-id="T-090"]')).toHaveCount(1);
  });

  test('the header Progress widget counts archived tasks as what they are, without loading the archive (ATM-722)', async ({
    page,
    tasksServer,
  }) => {
    const counts = async () => {
      const label = (await page.locator('#progress-card').getAttribute('aria-label'))!;
      const [, done, total] = /(\d+) of (\d+) tasks done/.exec(label)!.map(Number);
      return { done, total };
    };
    // atm counts both files: the done tasks, of all but the skipped ones (an archived skipped task is neither done nor
    // to do)
    const all = [...loadFixture('standard').tasks, ...loadFixture('archive').tasks];
    const expected = {
      done: all.filter((t) => t.status === 'done').length,
      total: all.filter((t) => t.status !== 'skipped').length,
    };
    tasksServer.archive('archive');
    await openDashboard(page, tasksServer, archivedProject(), { tab: 'list' });
    await expect.poll(counts).toEqual(expected);
    await expect(page.locator('#progress-card')).toHaveAttribute('title', /\(3 archived\)/);
    expect(tasksServer.archiveRequests).toBe(0);
    // Its popover lists the archived tasks' resolutions from atm's tally (ATM-1230): opening it loads nothing more;
    // the count stays
    await page.locator('#progress-card').click();
    await expect(page.locator('#overall-archived')).toContainText('3 archived');
    expect(await counts()).toEqual(expected);
    expect(tasksServer.archiveRequests).toBe(0);
  });

  // ATM-1232: atm's history holds the archive's tasks, so the tab counts them without loading the archive
  test('the Progress tab counts archived tasks from atm’s history, not the archive’s list', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.archive('archive');
    await openDashboard(page, tasksServer, archivedProject(), { tab: 'progress' });
    await expect.poll(() => tasksServer.historyRequests).toBeGreaterThan(0);
    await expect(page.locator('#burndown-range')).toBeVisible();
    expect(tasksServer.archiveRequests).toBe(0);
  });

  test('a dependency on an archived task is a stub in the detail panel', async ({ page, tasksServer }) => {
    tasksServer.archive('archive');
    await openDashboard(page, tasksServer, archivedProject(), { tab: 'list' });
    await page.locator('.task-card[data-id="T-001"] .task-name').click();
    await expect(page.locator('.detail-dep-item[data-archived="T-090"]')).toHaveText(/T-090\s*· archived, done/);
  });

  test('without an archive: no count, no toggle, nothing fetched', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard', { tab: 'progress' });
    await expect(page.locator('#progress')).toBeVisible();
    await expect(page.locator('#archived-count')).toHaveCount(0);
    await expect(page.locator('#include-archived')).toHaveCount(0);
    expect(tasksServer.archiveRequests).toBe(0);
  });

  test('on sidedb (ATM-1216): no archive view, even for a project moved there with archived tasks in its meta', async ({
    page,
    tasksServer,
  }) => {
    // Moved from files with three archived: its meta still says so, but atm says a sidedb store keeps no archive
    tasksServer.archive('archive').onSidedb();
    await openDashboard(page, tasksServer, archivedProject(), { tab: 'list' });
    await expect(page.locator('.task-card')).toHaveCount(12);
    await expect(page.locator('#subtitle')).toContainText('12 tasks across 3 sprints — loaded');
    await expect(page.locator('#archived-count')).toHaveCount(0);
    await expect(page.locator('#list-archived-toggle')).toHaveCount(0);
    await openFilters(page);
    await expect(page.locator('#include-archived')).toHaveCount(0);
    await closeFilters(page);
    // The views that load history ask for none: the Progress tab, a dependency's stub
    await page.locator('.task-card[data-id="T-001"] .task-name').click();
    // Once the details have atm's answer for T-001 (ATM-1222: the tasks that need it come with it), its dependency on
    // T-090 is shown, but never as archived
    await expect(page.locator('#detail-overlay.open .detail-dep-item', { hasText: 'T-002' })).toBeVisible();
    await expect(page.locator('.detail-dep-item[data-archived="T-090"]')).toHaveCount(0);
    await page.keyboard.press('Escape');
    await page.getByRole('tab', { name: 'Progress' }).click();
    await expect(page.locator('#progress')).toBeVisible();
    expect(tasksServer.archiveRequests).toBe(0);
  });

  test('the footer says when tasks.json has grown past the archive threshold', async ({ page, tasksServer }) => {
    const data = loadFixture('standard');
    data.meta = { ...data.meta, archive: { threshold_tasks: 2, keep_days: 0 } };
    await openDashboard(page, tasksServer, data);
    await expect(page.locator('#archive-notice')).toContainText('`atm archive` would move 6 finished tasks');
  });
});
