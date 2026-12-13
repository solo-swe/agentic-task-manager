import type { Page } from '@playwright/test';
import { atmNowFor, atmSummaryOf, expect, openDashboard, test, type TasksData } from './helpers';

// A project's Timeline (ATM-817, docs/timeline-design.md §3): Analysis's third sub-tab, atm's own answer for each
// window (`atm project timeline --json`, the fixture's route)

const NOW = new Date('2026-11-20T12:00:00Z');
const DATA: TasksData = {
  meta: {
    project: 'Time',
    sprints: [
      // A sprint's ID is its name
      { id: 'First', state: 'closed', start: '2026-11-02T09:00:00Z', end: '2026-11-09T09:00:00Z' },
      { id: 'Second', state: 'active', start: '2026-11-10T09:00:00Z', due: '2026-11-21' },
      // Planned: no start, a due date; drawn from now to it
      { id: 'Third', state: 'planned', due: '2026-11-24' },
    ],
    // Two releases an hour apart: a month wide, one name has room, not both (CR-222)
    releases: [
      { id: '1.0', name: '1.0', state: 'released', released_at: '2026-11-09T10:00:00Z' },
      { id: '1.0.1', name: '1.0.1', state: 'released', released_at: '2026-11-09T11:00:00Z' },
    ],
  },
  tasks: [
    {
      id: 'T-1',
      name: 'Set up',
      type: 'infra',
      status: 'done',
      sprint: 'First',
      created_at: '2026-11-02T09:00:00Z',
      started_at: '2026-11-03T10:00:00Z',
      completed_at: '2026-11-04T10:00:00Z',
    },
    {
      id: 'T-2',
      name: 'Going',
      type: 'feature',
      status: 'in_progress',
      sprint: 'Second',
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
  test('a tab of its own (ATM-827): the lanes, each event named on hover, now a labeled line', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, DATA, { tab: 'progress' });
    await page.locator('#tab-timeline').click();
    await expect(page).toHaveURL(/\/projects\/fixture\/timeline(\?|$)/);
    const timeline = page.locator('#panel-timeline #timeline');
    await expect(timeline.locator('[data-sprint="First"]')).toHaveText('First');
    // The last month, with now near its right end
    await expect(timeline.locator('[data-range="month"]')).toHaveAttribute('aria-pressed', 'true');
    await expect(timeline.locator('[data-sprint="Second"]')).toHaveAttribute('title', /^Sprint Second: .+ – now$/);
    await expect(timeline.locator('[data-release="1.0"]')).toHaveAttribute('title', /^Release 1\.0: made /);
    await expect(timeline.locator('.tl-task')).toHaveCount(3);
    await expect(timeline.locator('[data-key="T-1"][data-kind="done"]')).toHaveAttribute('title', /^T-1 Set up: done /);
    await expect(timeline.locator('#timeline-now-label')).toHaveText('now');
    await expect(timeline.locator('.tl-future').first()).toBeVisible();
    // Each sprint a box from its start to its end (CR-222); the planned one from now to its due date, dashed
    const box = async (id: string) => (await timeline.locator(`[data-sprint="${id}"]`).boundingBox())!;
    const now = (await timeline.locator('.tl-now').first().boundingBox())!;
    expect((await box('First')).width).toBeGreaterThan(100);
    expect(Math.abs((await box('Second')).x + (await box('Second')).width - now.x)).toBeLessThan(4);
    expect(Math.abs((await box('Third')).x - now.x)).toBeLessThan(4);
    expect((await box('Third')).width).toBeGreaterThan(40);
    // Close releases: one name between them, not two drawn over each other
    await expect(timeline.locator('.tl-release-name')).toHaveCount(1);
    await expect(timeline.locator('[data-release="1.0.1"]')).toHaveAttribute('title', /^Release 1\.0\.1: made /);
    expect(tasksServer.timelineRequests.at(-1)).not.toContain('bucket');
  });

  test('the window in the address: a link opens it; a preset is a step Back undoes', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, DATA, { tab: 'progress' });
    await page.goto(NOVEMBER);
    const timeline = page.locator('#timeline');
    await expect(timeline.locator('#timeline-range')).toHaveText('Nov 1, 2026 – Nov 30, 2026');
    await expect(timeline.locator('[data-sprint="First"]')).toBeVisible();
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
    await expect(page.locator('#timeline [data-sprint="First"]')).toBeVisible();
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

  test('a line follows the pointer across the lanes, with its time on the axis; gone when it leaves (CR-222)', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, DATA, { tab: 'progress' });
    await page.goto(NOVEMBER);
    await expect(page.locator('#timeline [data-sprint="First"]')).toBeVisible();
    const track = (await page.locator('#timeline .tl-track[data-lane="tasks"]').boundingBox())!;
    const lanes = (await page.locator('#timeline .tl-lanes').boundingBox())!;
    // November 11, noon (10.5 of its 30 days across)
    const x = track.x + (track.width * 10.5) / 30;
    await page.mouse.move(x, track.y + 5);
    const line = page.locator('#timeline-pointer');
    await expect(line).toBeVisible();
    const box = (await line.boundingBox())!;
    expect(Math.abs(box.x - x)).toBeLessThan(2);
    // Across every lane, top to bottom
    expect(box.height).toBeGreaterThan(lanes.height - 4);
    await expect(line).toHaveText(/Nov 11/);
    await page.mouse.move(lanes.x + lanes.width / 2, lanes.y + lanes.height + 60);
    await expect(line).toHaveCount(0);
  });
});

// The Overview's last two weeks (ATM-819, ATM-828, docs/timeline-design.md §5)
test.describe('the Overview’s timeline strip (ATM-819)', () => {
  test('the last two weeks: the sprints, the release, the tasks per day; its link opens the Timeline there', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, DATA, { tab: 'project' });
    const strip = page.locator('#project #tl-recent');
    await expect(strip).toHaveAttribute('aria-busy', 'false');
    // First ended on the 9th, Second runs to now; the release on the 9th; T-2 started on the 12th
    await expect(strip.locator('[data-sprint]')).toHaveCount(2);
    await expect(strip.locator('[data-release="1.0"]')).toHaveCount(1);
    await expect(strip.locator('.tl-recent-count')).not.toHaveCount(0);
    await expect(strip).toHaveAttribute('aria-label', /^The last 14 days: 1 tasks started, 0 done, sprint Second, /);
    await expect(page.locator('#project #tl-recent-summary')).toHaveText(/1 started\s+0 done/);
    expect(tasksServer.timelineRequests.at(-1)).toContain('bucket=day');
    // The picture isn't a button: the link is what opens the Timeline
    await expect(page.locator('#project-timeline button')).toHaveCount(0);
    await page.locator('#project #overview-timeline').click();
    await expect(page).toHaveURL(/\/projects\/fixture\/timeline\?from=2026-11-06T12:00Z&to=2026-11-20T12:00Z$/);
    const timeline = page.locator('#panel-timeline #timeline');
    await expect(timeline.locator('#timeline-range')).toHaveText('Nov 6, 2026 – Nov 20, 2026');
    await expect(timeline.locator('[data-sprint="Second"]')).toBeVisible();
    // Back returns to the Overview
    await page.goBack();
    await expect(page.locator('#project #overview-timeline')).toBeVisible();
  });
});

// All projects' Timeline (ATM-818): a lane per project with its sprints and releases, their open tasks summed on top,
// the project filter (ATM-796) choosing them; atm's answer for each project, put together as atm serve does
const LIFEBOOK: TasksData = {
  meta: {
    project: 'Lifebook',
    key: 'LFB',
    sprints: [{ id: 'Pages', state: 'active', start: '2026-11-14T09:00:00Z', due: '2026-11-28' }],
  },
  tasks: [
    { id: 'LFB-1', name: 'Draw', type: 'feature', status: 'todo', sprint: 'Pages', created_at: '2026-11-15T09:00:00Z' },
  ],
};
const ALL_NOVEMBER = '/timeline?from=2026-11-01&to=2026-11-30';

test.describe('All projects’ Timeline (ATM-818)', () => {
  test.beforeEach(({ tasksServer }) => {
    tasksServer.withAtmSummary().addProject('lfb', LIFEBOOK, 'Lifebook', atmSummaryOf(LIFEBOOK));
  });

  test('All projects’ Overview has their last two weeks (ATM-829): a row per project, its link to the Timeline there', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, DATA);
    await page.goto('/projects');
    const strip = page.locator('#all-recent-chart');
    await expect(strip).toHaveAttribute('aria-busy', 'false');
    // Each project's sprint on its own row: the fixture's Second runs to now, Lifebook's Pages too
    const sprints = strip.locator('[data-sprint]');
    await expect(sprints).not.toHaveCount(0);
    await expect(strip.locator('[data-sprint="Pages"]')).toHaveAttribute('title', /^LFB · Sprint Pages: /);
    // Each row named; the rows, the days and the axis inside the card, after the names (Hakan, CR-230)
    await expect(strip.locator('[data-row-label]')).toHaveText(['Time', 'LFB']);
    const fits = await page.locator('#all-recent').evaluate((card) => {
      const right = card.getBoundingClientRect().right;
      return [...card.querySelectorAll('.tl-recent > *')].every((part) => part.getBoundingClientRect().right <= right);
    });
    expect(fits).toBe(true);
    expect(tasksServer.timelineRequests.filter((r) => r.includes('bucket=day')).length).toBeGreaterThanOrEqual(2);
    await page.locator('#all-overview-timeline').click();
    await expect(page).toHaveURL(/\/timeline\?.*from=2026-11-06T12:00Z&to=2026-11-20T12:00Z/);
    await expect(page.locator('#overview-panel #timeline')).toBeVisible();
    await page.goBack();
    await expect(page.locator('#all-recent')).toBeVisible();
  });

  test('a tab of its own (ATM-827): a lane per project, its sprints and releases only, the open tasks on top', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, DATA);
    await page.goto('/progress');
    await page.locator('#overview-tab-timeline').click();
    await expect(page).toHaveURL(/\/timeline(\?|$)/);
    const timeline = page.locator('#overview-panel #timeline');
    const lanes = timeline.locator('.tl-track[data-lane="project"]');
    await expect(lanes).toHaveCount(2);
    await expect(timeline.locator('.tl-project-name')).toHaveText(['Time', 'LFB']);
    await expect(lanes.nth(0).locator('[data-sprint="First"]')).toHaveText('First');
    await expect(lanes.nth(1).locator('[data-sprint="Pages"]')).toHaveAttribute(
      'title',
      /^LFB · Sprint Pages: .+ – now$/,
    );
    await expect(lanes.nth(0).locator('[data-release="1.0"]')).toBeVisible();
    // No tasks, reviews or inbox here
    await expect(timeline.locator('.tl-task, .tl-review, .tl-inbox')).toHaveCount(0);
    // The two projects' open tasks now: T-2 and LFB-1
    await expect(timeline.locator('#timeline-burndown')).toHaveAttribute(
      'aria-label',
      'Open tasks in the projects shown: 2 now',
    );
    expect(tasksServer.timelineRequests.at(-1)).not.toContain('bucket');
  });

  test('a project’s name opens its own Timeline at the same window', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, DATA);
    await page.goto(ALL_NOVEMBER);
    await page.locator('#timeline .tl-project-name[data-project="lfb"]').click();
    await expect(page).toHaveURL(/\/projects\/lfb\/timeline\?from=2026-11-01&to=2026-11-30$/);
    await expect(page.locator('#panel-timeline #timeline [data-sprint="Pages"]')).toHaveText('Pages');
    await expect(page.locator('#panel-timeline #timeline-range')).toHaveText('Nov 1, 2026 – Nov 30, 2026');
  });

  test('the project filter leaves a project out of the lanes and the open tasks, kept in the address', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, DATA);
    await page.goto(ALL_NOVEMBER);
    const timeline = page.locator('#timeline');
    await expect(timeline.locator('.tl-track[data-lane="project"]')).toHaveCount(2);
    await page.locator('#board-projects').click();
    await page.locator('#board-projects-menu [data-project="lfb"]').click();
    await page.keyboard.press('Escape');
    await expect(page).toHaveURL(/[?&]hide=lfb/);
    await expect(timeline.locator('.tl-track[data-lane="project"]')).toHaveCount(1);
    await expect(timeline.locator('[data-sprint="Pages"]')).toHaveCount(0);
    await expect(timeline.locator('#timeline-burndown')).toHaveAttribute(
      'aria-label',
      'Open tasks in the projects shown: 1 now',
    );
    // The window stays as it was
    await expect(timeline.locator('#timeline-range')).toHaveText('Nov 1, 2026 – Nov 30, 2026');
    await page.reload();
    await expect(timeline.locator('.tl-track[data-lane="project"]')).toHaveCount(1);
  });
});

// 5,000 archived tasks over a year (docs/timeline-design.md §4): a year's window, which atm sums per week, so the page
// draws a few dozen bars, not thousands of dots; and a month's, a dot each, panned (CR-222: too slow to move)
test.describe('the Timeline over a year', { tag: '@timed' }, () => {
  const BUDGET_MS = 200 * (process.env.CI ? 2 : 1);
  const ARCHIVED = 5000;

  test.beforeEach(async ({ page, tasksServer }) => {
    const day = 86_400_000;
    // Whole seconds, as atm writes its times
    const iso = (t: number) => new Date(Math.floor(t / 1000) * 1000).toISOString().replace('.000Z', 'Z');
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
  });

  test('a year’s window is drawn within budget', async ({ page }) => {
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

  test('a month of dots pans and zooms smoothly: each step drawn within a frame or two', async ({
    page,
    tasksServer,
  }) => {
    await page.goto('/projects/fixture/timeline');
    // The month and one on each side: about 700 tasks, each started and done
    await expect.poll(() => page.locator('#timeline .tl-task').count()).toBeGreaterThan(1200);
    expect(tasksServer.timelineRequests).toHaveLength(1);
    const steps = await page.evaluate(async () => {
      const lanes = document.querySelector('#timeline .tl-lanes') as HTMLElement;
      const frame = () => new Promise((r) => requestAnimationFrame(r));
      const times: number[] = [];
      for (let i = 0; i < 40; i++) {
        const start = performance.now();
        // A sideways scroll, then (every fourth) Ctrl + the wheel
        lanes.dispatchEvent(
          i % 4 === 3
            ? new WheelEvent('wheel', { deltaY: -20, ctrlKey: true, cancelable: true, bubbles: true })
            : new WheelEvent('wheel', { deltaX: 30, cancelable: true, bubbles: true }),
        );
        await frame();
        await frame();
        times.push(performance.now() - start);
      }
      return times.sort((a, b) => a - b);
    });
    const median = steps[Math.floor(steps.length / 2)];
    const slowest = steps[steps.length - 1];
    console.log('timeline pan and zoom, a month of dots (ms):', JSON.stringify({ median, slowest }));
    // Within what atm answered: asked nothing more while it moved
    expect(tasksServer.timelineRequests).toHaveLength(1);
    // Two frames are ~33 ms; a step that redrew every dot took several times that
    expect(median).toBeLessThan(BUDGET_MS / 4);
    expect(slowest).toBeLessThan(BUDGET_MS / 2);
  });
});
