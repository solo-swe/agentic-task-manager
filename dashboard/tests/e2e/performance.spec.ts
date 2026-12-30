import type { Page } from '@playwright/test';
import { expect, loadFixture, migratedFixture, openDashboard, openView, test } from './helpers';

const BUDGET_MS = 200 * (process.env.CI ? 2 : 1);
const GRAPH_FIRST_VISIT_MS = 300 * (process.env.CI ? 2 : 1);
const budgetOf = (measure: string) => (measure === 'graph' ? GRAPH_FIRST_VISIT_MS : BUDGET_MS);

function timeAction(page: Page, selector: string, done: string) {
  return page.evaluate(
    async ([selector, done]) => {
      const check = new Function(`return (${done})`) as () => boolean;
      const frame = () => new Promise((r) => requestAnimationFrame(r));
      const start = performance.now();
      (document.querySelector(selector) as HTMLElement).click();
      while (!check()) await frame();
      await frame();
      await frame();
      return performance.now() - start;
    },
    [selector, done],
  );
}

const ARCHIVE_SIZE = 5000;
function largeArchive() {
  return {
    meta: { archived_at: '2026-04-01T00:00:00Z' },
    tasks: Array.from({ length: ARCHIVE_SIZE }, (_, i) => {
      const day = String(1 + (i % 28)).padStart(2, '0');
      return {
        id: `A-${String(i + 1).padStart(4, '0')}`,
        name: `Archived task ${i + 1} with a reasonably long name`,
        phase: Math.floor(i / 250),
        type: ['feature', 'test', 'docs', 'infra'][i % 4],
        description: `Archived ${i + 1}.`,
        status: 'done',
        dependencies: [],
        created_at: `2026-03-${day}T08:00:00Z`,
        started_at: `2026-03-${day}T09:00:00Z`,
        started_by: `claude:arch${i % 5}`,
        completed_at: `2026-03-${day}T10:00:00Z`,
      };
    }),
  };
}

function sinceStarted(page: Page, done: string) {
  return page.evaluate(async (done) => {
    const check = new Function(`return (${done})`) as () => boolean;
    const frame = () => new Promise((r) => requestAnimationFrame(r));
    while (!check()) await frame();
    await frame();
    await frame();
    return performance.now() - (window as unknown as { __started: number }).__started;
  }, done);
}

test.describe('performance in the app: its tabs (T-525)', { tag: '@timed' }, () => {
  const LARGE = 'Performance Pro…';
  const shown = (scope: string, view: string) =>
    `document.querySelector('#dashboard-title')?.textContent?.startsWith(${JSON.stringify(`${scope} - `)}) && ${view}`;
  const KANBAN = "document.querySelector('#kanban .kanban-card')?.offsetParent";
  const LIST = "document.querySelector('#panel-list:not([hidden]) .task-card')?.offsetParent";
  const GRAPH = "document.querySelector('#panel-graph:not([hidden]) #dep-graph .graph-node')";
  const tabs = [
    { name: 'kanban', done: shown(LARGE, KANBAN) },
    { name: 'list', done: shown(LARGE, LIST) },
    { name: 'graph', done: shown(LARGE, GRAPH) },
    { name: 'second project', done: shown('Minimal Project', KANBAN) },
  ];

  test.beforeEach(async ({ page, tasksServer }) => {
    await page.clock.setFixedTime(new Date('2026-04-20T12:00:00Z'));
    await tasksServer.asApp();
    tasksServer.use('large-500');
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const large = `/projects/${tasksServer.projectId}`;
    tasksServer.restoredTabs = {
      addresses: [`${large}/kanban`, `${large}/list`, `${large}/graph`, '/projects/second/kanban'],
      active: 0,
    };
    await page.goto('/');
    await expect(page.locator('#app-sidebar-open [role="tab"]')).toHaveCount(4);
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
  });

  test('a click on a tab, and Next Tab round them all', async ({ page, tasksServer }) => {
    const timings: Record<string, number> = {};
    const round = [1, 2, 3, 0].map((i) => [i, tabs[i]] as const);
    for (const [i, tab] of round) {
      timings[i === 0 ? 'back to the large project' : tab.name] = await page.evaluate(
        async ([i, done]) => {
          const check = new Function(`return (${done})`) as () => boolean;
          const frame = () => new Promise((r) => requestAnimationFrame(r));
          const start = performance.now();
          (document.querySelectorAll('#app-sidebar-open [role="tab"]')[i] as HTMLElement).click();
          while (!check()) await frame();
          await frame();
          await frame();
          return performance.now() - start;
        },
        [i, tab.done] as const,
      );
    }
    for (const [i, tab] of round) {
      await page.evaluate(() => ((window as unknown as { __started: number }).__started = performance.now()));
      await tasksServer.chooseMenu({ kind: 'next_tab' });
      timings[`next tab: ${i === 0 ? 'back to the large project' : tab.name}`] = await sinceStarted(page, tab.done);
    }
    console.log('tab switch in the app (ms):', JSON.stringify(timings));
    for (const [tab, ms] of Object.entries(timings)) expect(ms, tab).toBeLessThan(budgetOf(tab));
  });
});

test.describe('performance with 500 tasks and a large archive', { tag: '@timed' }, () => {
  test.beforeEach(async ({ page, tasksServer }) => {
    await page.clock.setFixedTime(new Date('2026-04-20T12:00:00Z'));
    const data = loadFixture('large-500');
    data.meta = { ...data.meta, archived: ARCHIVE_SIZE };
    tasksServer.archive(largeArchive());
    await openDashboard(page, tasksServer, data, { tab: 'kanban' });
    await expect(page.locator('#kanban .kanban-card').first()).toBeAttached();
  });

  test('the views that need history load it once, then switch within budget', async ({ page, tasksServer }) => {
    await timeAction(page, '#tab-kanban', "document.querySelector('#kanban .kanban-card')?.offsetParent");
    await timeAction(page, '#tab-graph', "document.querySelector('#panel-graph:not([hidden]) #dep-graph')");
    expect(tasksServer.archiveRequests).toBe(0);
    await page.locator('#tab-progress').click();
    await expect.poll(() => tasksServer.historyRequests).toBeGreaterThan(0);
    expect(tasksServer.archiveRequests).toBe(0);
    await expect(page.locator('#sprint-table')).toBeVisible();
    await page.locator('#tab-kanban').click();
    const timings = {
      progress: await timeAction(page, '#tab-progress', "document.querySelector('#burndown svg')?.isConnected"),
      agents: await timeAction(page, '#tab-agents', "document.querySelector('#panel-agents .agents-grid')"),
      kanban: await timeAction(page, '#tab-kanban', "document.querySelector('#kanban .kanban-card')?.offsetParent"),
    };
    console.log(`tab switch with ${ARCHIVE_SIZE} archived (ms):`, JSON.stringify(timings));
    for (const [tab, ms] of Object.entries(timings)) expect(ms, tab).toBeLessThan(BUDGET_MS);
  });
});

test.describe('performance with 500 tasks', { tag: '@timed' }, () => {
  test.beforeEach(async ({ page, tasksServer }) => {
    await page.clock.setFixedTime(new Date('2026-04-20T12:00:00Z'));
    await openDashboard(page, tasksServer, 'large-500', { tab: 'kanban' });
    await expect(page.locator('#kanban .kanban-card').first()).toBeAttached();
  });

  test('switching tabs', async ({ page }) => {
    const timings = {
      kanban: await timeAction(page, '#tab-kanban', "document.querySelector('#kanban .kanban-card')?.offsetParent"),
      graph: await timeAction(
        page,
        '#tab-graph',
        "document.querySelector('#panel-graph:not([hidden]) #dep-graph .graph-node')",
      ),
      list: await timeAction(page, '#tab-list', "document.querySelector('#panel-list .task-card')?.offsetParent"),
      progress: await timeAction(page, '#tab-progress', "document.querySelector('#burndown svg')?.isConnected"),
      agents: await timeAction(page, '#tab-agents', "document.querySelector('#panel-agents .agents-grid')"),
    };
    console.log('tab switch (ms):', JSON.stringify(timings));
    for (const [tab, ms] of Object.entries(timings)) expect(ms, tab).toBeLessThan(budgetOf(tab));
  });

  test('an arrow on the board of 500 cards moves within a frame or two (ATM-1431)', async ({ page }) => {
    const KEY_MS = 32 * (process.env.CI ? 2 : 1);
    await page.locator('#kanban .kanban-card .card-link').first().focus();
    const slowest = await page.evaluate(() => {
      let worst = 0;
      for (const key of ['ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowRight', 'ArrowUp', 'ArrowLeft', 'ArrowDown']) {
        const start = performance.now();
        document.activeElement!.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
        worst = Math.max(worst, performance.now() - start);
      }
      return worst;
    });
    console.log('slowest arrow on 500 cards (ms):', slowest);
    expect(slowest).toBeLessThan(KEY_MS);
  });

  test('the graph of 500 tasks, fitted, draws its nodes without labels; zoomed to 100%, with them', async ({
    page,
  }) => {
    await page.locator('#tab-graph').click();
    const nodes = page.locator('#panel-graph #dep-graph .graph-node');
    await expect(nodes).toHaveCount(500);
    await expect(page.locator('.graph-zoom-level')).toHaveText('10%');
    await expect(nodes.locator('text')).toHaveCount(0);
    await expect(nodes.first().locator('title')).not.toBeEmpty();
    await expect(nodes.locator('use')).toHaveCount(500);
    await page
      .locator('.graph-controls button')
      .and(page.getByTitle(/^Actual size/))
      .click();
    await expect(page.locator('.graph-zoom-level')).toHaveText('100%');
    await expect(page.locator('#panel-graph .graph-node[data-labeled]')).toHaveCount(500);
    await expect(nodes.first().locator('text')).toHaveCount(2);
    await expect(nodes.locator('use')).toHaveCount(0);
  });

  test('a reload that changes the data, on every tab', async ({ page, tasksServer }) => {
    const data = migratedFixture('large-500');
    const changed = (status: string) =>
      `document.querySelector('#kanban .kanban-column[data-status="${status}"] .kanban-card[data-id="T-301"]')`;
    const timings: Record<string, number> = {};
    for (const tab of ['graph', 'kanban', 'progress']) {
      await openView(page, tab);
      const status = tab === 'kanban' ? 'in_progress' : 'blocked';
      data.tasks.find((t) => t.id === 'T-301')!.status = status;
      tasksServer.use(data);
      timings[tab] = await timeAction(page, '#reload-btn', changed(status));
    }
    console.log('reload (ms):', JSON.stringify(timings));
    for (const [tab, ms] of Object.entries(timings)) expect(ms, tab).toBeLessThan(BUDGET_MS);
  });
});
