import type { Page } from '@playwright/test';
import { atmNowFor, expect, openDashboard, test, type TasksData } from './helpers';

// A project's Timeline (ATM-817, docs/timeline-design.md §3): Analysis's third sub-tab, atm's own answer for each
// window (`atm project timeline --json`, the fixture's route)

const NOW = new Date('2026-11-20T12:00:00Z');
const DATA: TasksData = {
  meta: {
    project: 'Time',
    sprints: [
      {
        id: 'S1',
        name: 'First',
        state: 'closed',
        started_at: '2026-11-02T09:00:00Z',
        closed_at: '2026-11-09T09:00:00Z',
      },
      { id: 'S2', name: 'Second', state: 'active', started_at: '2026-11-10T09:00:00Z' },
    ],
    releases: [{ id: '1.0', name: '1.0', state: 'released', released_at: '2026-11-09T10:00:00Z' }],
  },
  tasks: [
    {
      id: 'T-1',
      name: 'Set up',
      type: 'infra',
      status: 'done',
      sprint: 'S1',
      created_at: '2026-11-02T09:00:00Z',
      started_at: '2026-11-03T10:00:00Z',
      completed_at: '2026-11-04T10:00:00Z',
    },
    {
      id: 'T-2',
      name: 'Going',
      type: 'feature',
      status: 'in_progress',
      sprint: 'S2',
      created_at: '2026-11-10T09:00:00Z',
      started_at: '2026-11-12T10:00:00Z',
    },
  ],
};
const NOVEMBER = '/projects/fixture/timeline?from=2026-11-01&to=2026-11-30';

test.beforeEach(async ({ page }) => {
  await page.clock.setFixedTime(NOW);
  atmNowFor(NOW);
});

/** The window the address names now */
const windowOf = (page: Page) => {
  const params = new URL(page.url()).searchParams;
  return { from: params.get('from'), to: params.get('to'), range: params.get('range') };
};

test.describe('the Timeline (ATM-817)', () => {
  test('Analysis’s third sub-tab: the lanes, each event named on hover, now a labeled line', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, DATA, { tab: 'progress' });
    await page.locator('#tab-timeline').click();
    await expect(page).toHaveURL(/\/projects\/fixture\/timeline(\?|$)/);
    const timeline = page.locator('#panel-timeline #timeline');
    await expect(timeline.locator('[data-sprint="S1"]')).toHaveText('First');
    // The last month, with now near its right end
    await expect(timeline.locator('[data-range="month"]')).toHaveAttribute('aria-pressed', 'true');
    await expect(timeline.locator('[data-sprint="S2"]')).toHaveAttribute('title', /^Sprint Second: .+ – now$/);
    await expect(timeline.locator('[data-release="1.0"]')).toHaveAttribute('title', /^Release 1\.0: made /);
    await expect(timeline.locator('.tl-task')).toHaveCount(3);
    await expect(timeline.locator('[data-key="T-1"][data-kind="done"]')).toHaveAttribute('title', /^T-1 Set up: done /);
    await expect(timeline.locator('#timeline-now-label')).toHaveText('now');
    await expect(timeline.locator('.tl-future').first()).toBeVisible();
    expect(tasksServer.timelineRequests.at(-1)).not.toContain('bucket');
  });

  test('the window in the address: a link opens it; a preset is a step Back undoes', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, DATA, { tab: 'progress' });
    await page.goto(NOVEMBER);
    const timeline = page.locator('#timeline');
    await expect(timeline.locator('#timeline-range')).toHaveText('Nov 1, 2026 – Nov 30, 2026');
    await expect(timeline.locator('[data-sprint="S1"]')).toBeVisible();
    await timeline.locator('[data-range="year"]').click();
    await expect(page).toHaveURL(/\/timeline\?range=year$/);
    // A year: the tasks summed per week
    await expect(timeline.locator('.tl-count').first()).toBeVisible();
    await expect(timeline.locator('.tl-task')).toHaveCount(0);
    expect(tasksServer.timelineRequests.at(-1)).toContain('bucket=week');
    await page.goBack();
    await expect(timeline.locator('#timeline-range')).toHaveText('Nov 1, 2026 – Nov 30, 2026');
  });

  test('the keys move and zoom it, written to the address in place once it settles', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, DATA, { tab: 'progress' });
    await page.goto(NOVEMBER);
    const lanes = page.locator('#timeline .tl-lanes');
    await expect(page.locator('#timeline [data-sprint="S1"]')).toBeVisible();
    await lanes.focus();
    await page.keyboard.press('ArrowLeft');
    // A fifth of the 30 days back
    await expect.poll(() => windowOf(page).from).toBe('2026-10-26T00:00Z');
    await page.keyboard.press('-');
    // Zoomed out around its middle: 1.5 times the span
    await expect
      .poll(() => {
        const zoomed = windowOf(page);
        return Math.round((Date.parse(zoomed.to!) - Date.parse(zoomed.from!)) / 86_400_000);
      })
      .toBe(45);
    await page.keyboard.press('Home');
    await expect.poll(() => windowOf(page).to).toMatch(/^2026-1[12]-/);
    // In place: Back leaves the Timeline's first window, not each step
    await page.goBack();
    await expect(page).not.toHaveURL(/\/timeline/);
  });

  test('a drag pans it; the click that ends a drag opens nothing; a click opens the event', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, DATA, { tab: 'progress' });
    await page.goto(NOVEMBER);
    const dot = page.locator('#timeline [data-key="T-1"][data-kind="done"]');
    await expect(dot).toBeVisible();
    const track = page.locator('#timeline .tl-track[data-lane="inbox"]');
    const box = (await track.boundingBox())!;
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width / 2 + box.width / 10, box.y + box.height / 2, { steps: 5 });
    await page.mouse.up();
    // Dragged right: back in time
    await expect.poll(() => windowOf(page).from).toMatch(/^2026-10-/);
    await expect(page.locator('#detail-overlay.open')).toHaveCount(0);
    await dot.click();
    await expect(page).toHaveURL(/[?&]task=T-1/);
    await expect(page.locator('#detail-overlay.open')).toBeVisible();
  });
});

// A year's window over a project with 5,000 archived tasks (docs/timeline-design.md §4): atm sums them per week, so
// the page draws a few dozen bars, not thousands of dots
test.describe('the Timeline over a year', { tag: '@timed' }, () => {
  const BUDGET_MS = 200 * (process.env.CI ? 2 : 1);
  const ARCHIVED = 5000;

  test('a year’s window is drawn within budget', async ({ page, tasksServer }) => {
    const day = 86_400_000;
    // Whole seconds, as atm writes its times
    const iso = (t: number) => new Date(t).toISOString().replace('.000Z', 'Z');
    tasksServer.archive({
      meta: { archived_at: '2026-11-01T00:00:00Z' },
      tasks: Array.from({ length: ARCHIVED }, (_, i) => {
        const started = NOW.getTime() - 360 * day + Math.floor((i * 355 * day) / ARCHIVED);
        return {
          id: `A-${i + 1}`,
          name: `Archived task ${i + 1}`,
          type: 'feature',
          status: 'done',
          created_at: iso(started - day),
          started_at: iso(started),
          completed_at: iso(started + 3 * 3_600_000),
        };
      }),
    });
    await openDashboard(
      page,
      tasksServer,
      { ...DATA, meta: { ...DATA.meta, archived: ARCHIVED } },
      { tab: 'progress' },
    );
    // atm's answer for the year, worked out once before it is timed: the page's drawing is what is measured
    await page.goto('/projects/fixture/timeline?range=year');
    await expect.poll(() => page.locator('#timeline .tl-count').count()).toBeGreaterThanOrEqual(40);
    await page.locator('#timeline [data-range="month"]').click();
    await expect(page.locator('#timeline .tl-task').first()).toBeVisible();
    const ms = await page.evaluate(async () => {
      const frame = () => new Promise((r) => requestAnimationFrame(r));
      const start = performance.now();
      (document.querySelector('#timeline [data-range="year"]') as HTMLElement).click();
      while (document.querySelectorAll('#timeline .tl-count').length < 40) await frame();
      await frame();
      await frame();
      return performance.now() - start;
    });
    console.log(`timeline, a year of ${ARCHIVED} archived tasks (ms):`, Math.round(ms));
    expect(ms).toBeLessThan(BUDGET_MS);
  });
});
