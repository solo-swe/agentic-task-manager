import { expect, openDashboard, test } from './helpers';

const pageBuild = (page: import('@playwright/test').Page) =>
  page.locator('meta[name="atm-dashboard-build"]').getAttribute('content');

test.describe('new version notice', () => {
  test('appears once the server holds another build, and Reload reloads', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard');
    await tasksServer.serverBuild((await pageBuild(page))!);
    await page.locator('#reload-btn').click();
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project');
    await expect(page.locator('#update-notice')).toHaveCount(0);

    await tasksServer.serverBuild('newer-build');
    await page.locator('#reload-btn').click();
    await expect(page.locator('#update-notice')).toContainText('A new version of the dashboard is ready');
    const reloaded = page.waitForEvent('load');
    await page.locator('#update-reload').click();
    await reloaded;
  });

  test('“Not now” hides it for that build, also after a reload; another build brings it back', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.serverBuild('newer-build');
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#update-notice')).toHaveCount(1);
    await page.getByRole('button', { name: 'Not now' }).click();
    const checked = () => page.waitForResponse((r) => r.url().endsWith('/__atm/whoami'));
    let answer = checked();
    await page.locator('#reload-btn').click();
    await answer;
    await expect(page.locator('#update-notice')).toHaveCount(0);

    answer = checked();
    await page.reload();
    await answer;
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project');
    await expect(page.locator('#update-notice')).toHaveCount(0);

    await tasksServer.serverBuild('newest-build');
    await page.locator('#reload-btn').click();
    await expect(page.locator('#update-notice')).toHaveCount(1);
  });

  test('one line at the bottom: atm’s version, Update, What’s new to its release page, × @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.serverBuild('newer-build', '0.48.0');
    await openDashboard(page, tasksServer, 'standard');
    const notice = page.locator('#update-notice');
    await expect(notice.locator('.update-message')).toHaveText('atm 0.48.0 is ready');
    await expect(notice.locator('#update-reload')).toHaveText('Update');
    await expect(notice.locator('#update-whats-new')).toHaveAttribute('href', /\/releases\/tag\/v0\.48\.0$/);
    const box = (await notice.boundingBox())!;
    const pill = (await notice.locator('#update-reload').boundingBox())!;
    const viewport = page.viewportSize()!;
    expect(box.height).toBeLessThan(pill.height * 2);
    expect(Math.abs(box.x + box.width / 2 - viewport.width / 2)).toBeLessThanOrEqual(2);
    expect(viewport.height - (box.y + box.height)).toBeLessThan(80);
    const colors = await notice.locator('#update-reload').evaluate((el) => {
      const probe = document.body.appendChild(document.createElement('div'));
      probe.style.background = 'var(--accent)';
      const accent = getComputedStyle(probe).backgroundColor;
      probe.remove();
      return { pill: getComputedStyle(el).backgroundColor, accent };
    });
    expect(colors.pill).toBe(colors.accent);
    await page.getByRole('button', { name: 'Not now' }).click();
    await expect(notice).toHaveCount(0);
  });

  test('a server that doesn’t say its build never shows it', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard');
    await page.locator('#reload-btn').click();
    await expect(page.locator('#update-notice')).toHaveCount(0);
  });

  for (const where of ['project', 'overview'] as const) {
    test(`is fully visible on the ${where} page, over everything and clear of the title bar`, async ({
      page,
      tasksServer,
    }) => {
      if (where === 'overview') tasksServer.addProject('second', 'minimal', 'Second Project');
      await tasksServer.serverBuild('newer-build');
      await openDashboard(page, tasksServer, 'standard');
      await expect(page.locator(where === 'overview' ? '#landing' : '#dashboard-title')).toBeVisible();
      const notice = page.locator('#update-notice');
      await expect(notice).toBeVisible();
      await page.mouse.wheel(0, 400);

      const check = await notice.evaluate((el) => {
        const box = el.getBoundingClientRect();
        const topbar = document.querySelector('.topbar')!.getBoundingClientRect();
        const middle = box.top + box.height / 2;
        const corners = [
          [box.left + box.height / 2, middle],
          [box.left + box.width / 2, middle],
          [box.right - box.height / 2, middle],
        ];
        return {
          inViewport: box.top >= 0 && box.left >= 0 && box.bottom <= innerHeight && box.right <= innerWidth,
          cornersOnNotice: corners.every(([x, y]) => el.contains(document.elementFromPoint(x, y))),
          clearOfTopbar: box.top >= topbar.bottom,
        };
      });
      expect(check).toEqual({ inViewport: true, cornersOnNotice: true, clearOfTopbar: true });
    });
  }
});
