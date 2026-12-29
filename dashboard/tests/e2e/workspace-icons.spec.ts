import { expect, test } from './helpers';

test.use({ launchOptions: { ignoreDefaultArgs: ['--hide-scrollbars'] } });

test(
  'the workspace icon picker scrolls only vertically, ten whole square icons a row',
  { tag: '@webkit' },
  async ({ page, tasksServer }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.workspaces(['work']);
    tasksServer.restoredTabs = { addresses: ['/workspaces?w=work'], active: 0, workspace: 'default' };
    await page.goto('/');
    await page.locator('#workspace-look-trigger').click();
    const grid = page.locator('#workspace-look-menu .workspace-icons');
    await expect(grid).toBeVisible();
    const box = await grid.evaluate((el) => ({
      scrollWidth: el.scrollWidth,
      clientWidth: el.clientWidth,
      scrollHeight: el.scrollHeight,
      clientHeight: el.clientHeight,
      overflowX: getComputedStyle(el).overflowX,
    }));
    expect(box.scrollWidth).toBe(box.clientWidth);
    expect(box.overflowX).toBe('hidden');
    expect(box.scrollHeight).toBeGreaterThan(box.clientHeight);
    await grid.evaluate((el) => el.scrollBy(0, 100));
    expect(await grid.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
    await grid.evaluate((el) => el.scrollTo(0, 0));
    const icons = grid.locator('.workspace-icon-choice');
    const gridBox = (await grid.boundingBox())!;
    const row = await Promise.all([0, 9, 10].map(async (i) => (await icons.nth(i).boundingBox())!));
    expect(row[1].y).toBe(row[0].y);
    expect(row[2].y).toBeGreaterThan(row[0].y);
    for (const icon of row.slice(0, 2)) {
      expect(icon.x).toBeGreaterThanOrEqual(gridBox.x);
      expect(icon.x + icon.width).toBeLessThanOrEqual(gridBox.x + box.clientWidth + 0.5);
      expect(Math.abs(icon.width - icon.height)).toBeLessThan(1);
    }
    if (test.info().project.name !== 'webkit') expect(box.clientWidth).toBeLessThan(gridBox.width - 1);
  },
);
