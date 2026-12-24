import { readFileSync } from 'node:fs';
import { CARGO_TOML, workspacePackage } from '../../build/workspace';
import { expect, openDashboard, openView, test } from './helpers';

const { repository } = workspacePackage(readFileSync(CARGO_TOML, 'utf8'));

test.describe('Footer', () => {
  test.beforeEach(async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard');
  });

  test('shows the logo and name, the copyright, the version and a GitHub link on every view', async ({ page }) => {
    const footer = page.locator('#site-footer');
    for (const view of ['graph', 'kanban', 'list', 'agents', 'progress']) {
      await openView(page, view);
      await expect(footer).toBeVisible();
      // The ATM logo and name come first, before the copyright
      await expect(footer.locator('#footer-brand')).toHaveText('Agentic Task Manager (atm)');
      await expect(footer.locator('#footer-brand #footer-logo svg')).toBeVisible();
      await expect(footer).toContainText(/Agentic Task Manager \(atm\)\s*© \d{4} Hakan Serce · Apache License 2\.0/);
      await expect(footer.locator('#footer-github')).toHaveAttribute('href', repository as string);
    }
  });

  test("the version opens What's new", async ({ page }) => {
    await page.locator('#footer-version').click();
    await expect(page.locator('#whats-new-overlay')).toBeVisible();
    // Read: the ⋯ menu's What's new no longer says New
    await page.keyboard.press('Escape');
    await page.locator('#settings-btn').click();
    await expect(page.locator('#whats-new-open .version-new')).toHaveCount(0);
  });

  test('stays at the bottom of the window while the page scrolls', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'large-90');
    await openView(page, 'list');
    const viewport = page.viewportSize()!;
    expect(await page.evaluate(() => document.documentElement.scrollHeight)).toBeGreaterThan(viewport.height);
    for (const y of [0, 600, 100_000]) {
      await page.evaluate((top) => window.scrollTo(0, top), y);
      const box = (await page.locator('#site-footer').boundingBox())!;
      // Within a pixel: the page's height can end on a half pixel (1.5 line heights of odd text sizes), and the
      // browser scrolls in whole ones
      expect(Math.abs(box.y + box.height - viewport.height)).toBeLessThan(1);
    }
  });

  test('the sync line (ATM-1215): none for files; on sidedb synced and how long ago, offline and why, changes waiting', async ({
    page,
    tasksServer,
  }) => {
    // The project on files: no line
    await expect(page.locator('#sync-line')).toHaveCount(0);
    const fiveMinutesAgo = new Date(Date.now() - 5 * 60_000).toISOString();
    tasksServer
      .onSidedb()
      .syncing({ state: 'synced', last_success: fiveMinutesAgo, last_failure: null, writes: 'empty' });
    await page.reload();
    const line = page.locator('#site-footer #sync-line');
    await expect(line).toHaveText('Synced 5 m ago');
    await expect(line).not.toHaveClass(/offline/);
    await expect(line).toHaveAttribute('title', /^Last synced /);
    // Its remote out of reach, with changes made since: offline, why in its title
    tasksServer.syncing({
      state: 'offline',
      last_success: fiveMinutesAgo,
      last_failure: { at: new Date().toISOString(), message: 'could not reach the remote' },
      writes: 'waiting',
    });
    await page.reload();
    await expect(line).toHaveText('Offline · changes waiting');
    await expect(line).toHaveClass(/offline/);
    await expect(line).toHaveAttribute('title', /could not reach the remote/);
  });

  // ATM-1228: atm tells the page when a sync fails and when the next works, as it tells of a change (sidedb's feed);
  // the page reads the sync line again then, without a reload or a change of the tasks
  test('the sync line goes offline and back as atm tells of it', async ({ page, tasksServer }) => {
    const fiveMinutesAgo = new Date(Date.now() - 5 * 60_000).toISOString();
    const synced = { state: 'synced', last_success: fiveMinutesAgo, last_failure: null, writes: 'empty' } as const;
    tasksServer.onSidedb().syncing(synced);
    await page.reload();
    const line = page.locator('#site-footer #sync-line');
    await expect(line).toHaveText('Synced 5 m ago');
    await expect.poll(() => tasksServer.waitsForChanges).toBeGreaterThan(0);
    tasksServer
      .syncing({
        state: 'offline',
        last_success: fiveMinutesAgo,
        last_failure: { at: new Date().toISOString(), message: 'could not reach the remote' },
        writes: 'empty',
      })
      .changed();
    await expect(line).toHaveText('Offline');
    await expect(line).toHaveClass(/offline/);
    tasksServer.syncing({ ...synced, last_success: new Date().toISOString() }).changed();
    await expect(line).not.toHaveClass(/offline/);
    await expect(line).toHaveText(/^Synced/);
  });

  test('wraps at narrow widths without scrolling sideways', async ({ page }) => {
    await page.setViewportSize({ width: 360, height: 800 });
    const footer = page.locator('#site-footer');
    const { scrollWidth, clientWidth } = await footer.evaluate((el) => ({
      scrollWidth: el.scrollWidth,
      clientWidth: el.clientWidth,
    }));
    expect(scrollWidth).toBeLessThanOrEqual(clientWidth);
  });
});
