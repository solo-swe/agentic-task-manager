import type { Page } from '@playwright/test';
import { expect, test, type TasksServer } from './helpers';

const NOW = new Date('2026-04-13T10:30:00Z');
const at = (days: number, hour: number) =>
  new Date(Date.UTC(2026, 3, 13 - days, hour, 0, 0)).toISOString().replace('.000Z', 'Z');
const done = (id: string, days: number, hour: number) => ({
  id,
  name: `Task ${id}`,
  type: 'feature',
  status: 'done',
  started_by: 'claude:a1',
  started_at: at(days, hour - 1),
  completed_at: at(days, hour),
});
const project = (name: string, prefix: string) => ({
  meta: { project: name },
  tasks: [
    done(`${prefix}-1`, 0, 8),
    done(`${prefix}-2`, 0, 9),
    done(`${prefix}-3`, 3, 10),
    done(`${prefix}-4`, 10, 10),
  ],
});

async function openActivity(page: Page, tasksServer: TasksServer) {
  await page.clock.setFixedTime(NOW);
  tasksServer.use(project('Alpha', 'A'));
  tasksServer.addProject('beta', project('Beta', 'B'), 'Beta');
  await page.goto('/projects');
  await page.locator('#activity-card').click();
  await expect(page.locator('#activity-panel')).toBeVisible();
}

const axis = (page: Page) => page.locator('#dive-cycle .dive-axis span');
const completedBars = (page: Page) =>
  page
    .locator('#dive-completed > svg rect[rx="1.5"]')
    .evaluateAll((rects) => new Set(rects.map((r) => r.getAttribute('x'))).size);

test.describe('Activity: the periods and the hover (T-350)', () => {
  test('a period running now spans the whole period: what is to come stays empty', async ({ page, tasksServer }) => {
    await openActivity(page, tasksServer);
    await page.locator('#activity-panel [data-range="week"]').click();
    await expect(axis(page)).toHaveText(['Apr 13', 'Apr 20']);
    await expect.poll(() => completedBars(page)).toBe(1);
    const bar = await page.locator('#dive-completed > svg rect[rx="1.5"]').first().boundingBox();
    const chart = await page.locator('#dive-completed > svg').boundingBox();
    expect(bar!.width).toBeLessThan(chart!.width / 6);
    await page.locator('#activity-panel [data-range="day"]').click();
    await expect(axis(page)).toHaveText(['Apr 13 12:00 AM', 'Apr 14 12:00 AM']);
    await expect.poll(() => completedBars(page)).toBe(2);
    await page.locator('#activity-panel [data-range="week"]').click();
    await page.locator('#activity-prev').click();
    await expect(axis(page)).toHaveText(['Apr 6', 'Apr 13']);
    await expect.poll(() => completedBars(page)).toBe(1);
  });

  test('the hover’s tooltip stays inside the popup, beside the pointer, wherever it is', async ({
    page,
    tasksServer,
  }) => {
    await page.setViewportSize({ width: 1280, height: 1200 });
    await openActivity(page, tasksServer);
    await page.locator('#activity-panel [data-range="week"]').click();
    const size = () =>
      page.locator('#activity-panel').evaluate((el) => [el.clientWidth, el.clientHeight, el.scrollHeight]);
    const before = await size();
    for (const [chart, fx, fy] of [
      ['#dive-completed', 0.08, 0.5],
      ['#dive-completed', 0.5, 0.5],
      ['#dive-completed', 0.95, 0.5],
      ['#dive-cycle', 0.95, 0.8],
      ['#dive-cycle', 0.3, 0.98],
    ] as const) {
      const svg = page.locator(`${chart} > svg`);
      const box = (await svg.boundingBox())!;
      await svg.hover({ position: { x: box.width * fx, y: box.height * fy } });
      const panel = (await page.locator('#activity-panel').boundingBox())!;
      const tip = (await page.locator('#dive-tooltip').boundingBox())!;
      expect(await size()).toEqual(before);
      expect(tip.x).toBeGreaterThanOrEqual(panel.x);
      expect(tip.x + tip.width).toBeLessThanOrEqual(panel.x + panel.width);
      expect(tip.y).toBeGreaterThanOrEqual(panel.y);
      expect(tip.y + tip.height).toBeLessThanOrEqual(panel.y + panel.height);
    }
  });
});
