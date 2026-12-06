import {
  closeFilters,
  expect,
  filterButton,
  loadFixture,
  matchCount,
  openDashboard,
  openFilters,
  openView,
  test,
} from './helpers';

// FR-5, ATM-894: each tab's view of a project (filters, search, the options in each page and the zoom of the graph and
// the Agents timeline) is kept for the window's session: over a reload and a visit elsewhere in the tab, never across a
// restart (the per-project view kept until 0.48.0 is given up, on trial). The filters and the search are in the address
// too. Projects are told apart by meta.id (else meta.project).
const project = (id: string) => {
  const data = loadFixture('standard');
  data.meta = { ...data.meta, id };
  return data;
};

test.describe('the tab’s view', () => {
  test('filters, search and Kanban options come back in the tab; the page is the address’s; the filters are in it', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, project('p1'), { tab: 'kanban' });
    // Grouping is offered while the board shows several sprints (T-323): all of them, before picking one
    await page.locator('#kanban-group-by-sprint').check();
    await page.locator('#kanban-show-skipped').check();
    await openFilters(page);
    await filterButton(page, 'sprint', 'Phase 1').click();
    await filterButton(page, 'type', 'feature').click();
    await page.locator('#task-search').fill('user');
    await closeFilters(page);
    // In the address, as they are chosen (ATM-894)
    await expect(page).toHaveURL(/\/kanban\?sprint=Phase%201&type=feature&q=user$/);
    await page.locator('#tab-graph').click();

    // No page in the address: the project's first tab, the Kanban, not the page seen last (ATM-902); the rest of the
    // view is back
    await page.goto('/');
    await expect(page.locator('.filter-chip')).toHaveText(['Sprint: Phase 1', 'Type: Feature']);
    await expect(page.locator('#task-search')).toHaveValue('user');
    await expect(matchCount(page)).toHaveText('1 of 12 tasks');
    await expect(page.locator('#tab-kanban')).toHaveAttribute('aria-selected', 'true');
    await expect(page).toHaveURL(/\/projects\/p1\?sprint=Phase%201&type=feature&q=user$/);
    await openView(page, 'kanban');
    await expect(page.locator('#kanban-show-skipped')).toBeChecked();
    await openFilters(page);
    await expect(filterButton(page, 'sprint', 'Phase 1')).toHaveClass(/\bactive\b/);
    await filterButton(page, 'sprint', 'all').click();
    await closeFilters(page);
    await expect(page.locator('#kanban-group-by-sprint')).toBeChecked();
  });

  test('a link with filters opens with them, whatever the tab had; Back walks the filters', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, project('p1'), { tab: 'kanban' });
    await page.goto('/projects/p1/list?sprint=all&type=feature&q=user');
    await expect(page.locator('.filter-chip')).toHaveText(['Type: Feature']);
    await expect(page.locator('#task-search')).toHaveValue('user');
    await openFilters(page);
    await filterButton(page, 'type', 'bugfix').click();
    await closeFilters(page);
    await expect(page.locator('.filter-chip')).toHaveText(['Type: Feature, Bugfix']);
    await page.goBack();
    await expect(page.locator('.filter-chip')).toHaveText(['Type: Feature']);
  });

  test('a new browser tab (a fresh session) opens on the defaults: nothing kept across a restart', async ({
    page,
    context,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, project('p1'), { tab: 'kanban' });
    await openFilters(page);
    await filterButton(page, 'type', 'feature').click();
    await closeFilters(page);
    const fresh = await context.newPage();
    await fresh.goto(`/projects/p1/kanban`);
    await expect(fresh.locator('#panel-kanban')).toBeVisible();
    await expect(fresh.locator('.filter-chip')).toHaveCount(0);
    expect(await fresh.evaluate(() => Object.keys(localStorage).filter((k) => k.includes(':view:')))).toEqual([]);
  });

  test('"Show all" in the Kanban done column is kept over a reload', async ({ page, tasksServer }) => {
    const data = loadFixture('kanban');
    data.meta = { ...data.meta, id: 'kan' };
    await openDashboard(page, tasksServer, data, { tab: 'kanban' });
    const done = page.locator('.kanban-column[data-status="done"]');
    await done.getByRole('button', { name: /Show all/ }).click();
    await page.reload();
    await expect(done.locator('.kanban-card')).toHaveCount(24);
    await expect(done.getByRole('button', { name: 'Show the latest 20' })).toBeVisible();
  });

  test('graying out filtered tasks in the graph is kept over a reload', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, project('p1'), { tab: 'graph' });
    await page.locator('#task-search').fill('editor');
    await page.locator('#graph-filtered [data-mode="dim"]').click();
    await page.reload();
    await expect(page.locator('#graph-filtered [data-mode="dim"]')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('#dep-graph g.graph-dimmed')).toHaveCount(9);
  });

  test('the focused phase on the Progress tab is kept over a reload', async ({ page, tasksServer }) => {
    await page.clock.setFixedTime(new Date('2026-04-06T12:00:00Z'));
    const data = loadFixture('progress');
    data.meta = { ...data.meta, id: 'prog' };
    await openDashboard(page, tasksServer, data);
    await openView(page, 'progress');
    await page.locator('#sprint-table tbody tr').nth(1).click();
    const focused = await page.locator('#burndown-focus').textContent();
    expect(focused).toMatch(/^Phase \d+$/);
    await page.reload();
    await expect(page.locator('#burndown-focus')).toHaveText(focused!);
  });

  test('each project keeps its own view in the tab', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, project('p1'));
    await openFilters(page);
    await filterButton(page, 'sprint', 'Phase 2').click();
    // Opened fresh (no filters from the other project's address)
    tasksServer.use(project('p2'));
    await page.goto('/');
    await expect(page.locator('.filter-chip')).toHaveCount(0);
    tasksServer.use(project('p1'));
    await page.goto('/');
    await expect(page.locator('.filter-chip')).toHaveText(['Sprint: Phase 2']);
  });

  test('a ?view= link wins over the page kept', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, project('p1'));
    await openView(page, 'progress');
    await page.goto('/?view=kanban');
    await page.reload();
    await expect(page.locator('#tab-kanban')).toHaveAttribute('aria-selected', 'true');
  });

  test('values that no longer exist are dropped quietly, from the address too', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, project('p1'));
    await openFilters(page);
    await filterButton(page, 'type', 'polish').click();
    await filterButton(page, 'sprint', 'Phase 2').click();
    const data = project('p1');
    data.tasks = data.tasks.filter((t) => t.type !== 'polish');
    tasksServer.use(data);
    await page.reload();
    await expect(page.locator('.filter-chip')).toHaveText(['Sprint: Phase 2']);
    await expect(matchCount(page)).toHaveText('3 of 11 tasks');
  });

  test('the view is kept for the tab under the project id the server gives (meta.id, or its stand-in)', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, 'standard'); // no meta.id: the server's id stands in
    await openFilters(page);
    await filterButton(page, 'sprint', 'Phase 0').click();
    const stored = await page.evaluate(() => Object.keys(sessionStorage).filter((k) => k.includes(':tab-view:')));
    expect(stored).toEqual([`atm-dashboard:tab-view:|id:${tasksServer.projectId}`]);
  });
});
