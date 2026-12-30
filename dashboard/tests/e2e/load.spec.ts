import type { Request } from '@playwright/test';
import { expect, openDashboard, test } from './helpers';

const V1_TASKS = /\/api\/v1\/projects\/[^/]+\/tasks(\?.*)?$/;

test.describe('loading the tasks', () => {
  test('uses meta.project for the page and heading titles', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard');
    await expect(page).toHaveTitle('Standard Project');
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project');
  });

  test('subtitle counts tasks and sprints (here the phases, read as sprints)', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#subtitle')).toHaveText('12 tasks across 3 sprints');
  });

  test('subtitle uses singular "sprint" (but always "tasks")', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'minimal');
    await expect(page.locator('#subtitle')).toHaveText('1 tasks across 1 sprint');
  });

  test('falls back to "Task Dashboard" without meta', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'no-meta');
    await expect(page).toHaveTitle('Task Dashboard');
    await expect(page.locator('#dashboard-title')).toHaveText('Task Dashboard');
  });

  test('fetches the tasks without a cache-buster, then asks whether they changed (If-None-Match)', async ({
    page,
    tasksServer,
  }) => {
    const whole = (r: Request) => V1_TASKS.test(r.url()) && new URL(r.url()).searchParams.get('limit') === '0';
    const first = page.waitForRequest(whole);
    await openDashboard(page, tasksServer, 'minimal');
    expect((await first).headers()['if-none-match']).toBeUndefined();
    const second = page.waitForRequest(whole);
    await page.locator('#reload-btn').click();
    expect((await second).headers()['if-none-match']).toBe('"v1"');
    await expect.poll(() => tasksServer.notModified).toBe(1);
  });

  test('loads the project list, then the project’s tasks from the v1 route (T-365)', async ({ page, tasksServer }) => {
    const projects = page.waitForRequest(/\/api\/projects$/);
    const tasks = page.waitForRequest(V1_TASKS);
    await openDashboard(page, tasksServer, 'minimal');
    await projects;
    await tasks;
    await expect(page.locator('#subtitle')).toContainText('1 tasks across 1 sprint');
  });

  test('tasks it can’t load: why in plain words, in the page between its bars, atm’s words under Details (ATM-1411)', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.fail(404);
    await page.goto('/');
    const error = page.locator('#app-main #load-error');
    await expect(error).toContainText('Couldn’t load this project');
    await expect(page.locator('#load-error-why')).toContainText('no longer finds this project');
    await expect(page.locator('#load-error-detail')).toBeHidden();
    await expect(error).not.toContainText('atm-serve');
    await page.locator('#load-error summary').click();
    await expect(page.locator('#load-error-detail')).toContainText('HTTP 404');
    const footer = (await page.locator('#site-footer').boundingBox())!;
    const box = (await error.boundingBox())!;
    expect(box.y + box.height).toBeLessThanOrEqual(footer.y);
  });

  test('says how to add a project when none is registered', async ({ page, tasksServer }) => {
    tasksServer.noProjects();
    await page.goto('/');
    await expect(page.locator('#no-projects')).toContainText('/atm-create-tasks');
    await expect(page.locator('#no-projects')).toContainText('atm workspace add-project');
  });

  test('a malformed tasks.json is shown as far as atm reads it, with what is wrong (T-377)', async ({
    page,
    tasksServer,
  }) => {
    const task = (id: string, extra = {}) => ({ id, name: `Task ${id}`, type: 'feature', status: 'todo', ...extra });
    const notATask = 'not a task' as unknown as Record<string, unknown>;
    await openDashboard(
      page,
      tasksServer,
      { meta: { project: 'Broken' }, tasks: [task('T-1'), notATask, task('T-2', { dependencies: 'T-1' })] },
      { tab: 'list' },
    );
    await expect(page.locator('.task-card')).toHaveCount(2);
    const notice = page.locator('#problems-notice');
    await expect(notice).toHaveText('atm check finds 2 problems in the task data');
    await expect(notice).toHaveAttribute('title', /isn't a task/);
    await page.locator('.task-card[data-id="T-2"] .task-name').click();
    await expect(page.locator('#detail-problems')).toContainText("its dependencies aren't a list of task IDs");
  });

  test('a clean tasks.json has no problems notice', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#site-footer')).toBeVisible();
    await expect(page.locator('#problems-notice')).toHaveCount(0);
  });

  test('shows the error box for invalid JSON', async ({ page, tasksServer }) => {
    tasksServer.use('minimal');
    await page.route(V1_TASKS, (route) => route.fulfill({ body: '{ not json' }));
    await page.goto('/');
    await expect(page.locator('#load-error')).toContainText('Couldn’t load this project');
    await expect(page.locator('#load-error-why')).toContainText('could not read');
    await expect(page.locator('#load-error-detail')).toContainText('JSON');
  });
});
