// The workspace icon picker's grid (ATM-1109): it scrolls down only, ten icons a row, whole and square, beside its
// scrollbar. Headless Chromium hides scrollbars; shown here, Chromium's takes space, as on Windows or on macOS showing
// scrollbars always. In its own file: a browser's launch options are the file's (they force a worker of their own).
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
    // Nothing to scroll sideways, and no sideways scrollbar to show
    expect(box.scrollWidth).toBe(box.clientWidth);
    expect(box.overflowX).toBe('hidden');
    // More icons than fit: it scrolls down
    expect(box.scrollHeight).toBeGreaterThan(box.clientHeight);
    await grid.evaluate((el) => el.scrollBy(0, 100));
    expect(await grid.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
    await grid.evaluate((el) => el.scrollTo(0, 0));
    // Ten a row, each whole inside the grid and square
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
    // In Chromium the scrollbar takes its space beside the icons (WebKit's overlays here)
    if (test.info().project.name !== 'webkit') expect(box.clientWidth).toBeLessThan(gridBox.width - 1);
  },
);
