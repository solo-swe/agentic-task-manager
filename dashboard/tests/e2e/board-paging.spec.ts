import { expect, openDashboard, test } from './helpers';

const many = (todo: number, done: number) => ({
  meta: { id: 'board', project: 'Board', key: 'BD' },
  tasks: Array.from({ length: todo + done }, (_, i) => ({
    id: `T-${String(i + 1).padStart(3, '0')}`,
    number: i + 1,
    name: `Task ${i + 1}`,
    type: 'feature',
    status: i < todo ? 'todo' : 'done',
    ...(i < todo ? {} : { completed_at: `2026-01-${String((i % 28) + 1).padStart(2, '0')}T00:00:00Z` }),
  })),
});

test.describe('the paged board', () => {
  test('each column’s count is atm’s, its first page shown, more as its end scrolls into view', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, many(120, 3), { tab: 'kanban' });
    const todo = page.locator('.kanban-column[data-status="todo"]');
    await expect(todo.locator('.kanban-count')).toHaveText('120');
    await expect(page.locator('.kanban-column[data-status="done"] .kanban-count')).toHaveText('3');
    await expect(page.locator('.kanban-column[data-status="in_progress"] .kanban-empty')).toHaveText('No tasks');
    await expect(todo.locator('.kanban-card')).toHaveCount(50);
    expect(tasksServer.listRequests).toContain('status=todo&sort=ready_first&fields=card&offset=0&limit=50');
    expect(tasksServer.listRequests).toContain('status=done&sort=recently_completed&fields=card&offset=0&limit=50');
    await todo.locator('.kanban-load-more').scrollIntoViewIfNeeded();
    await expect(todo.locator('.kanban-card')).toHaveCount(100);
    expect(tasksServer.listRequests).toContain('status=todo&sort=ready_first&fields=card&offset=50&limit=50');
  });

  test('the project page asks atm for no task beyond its pages (ATM-1218): its load is a page of none', async ({
    page,
    tasksServer,
  }) => {
    const asked: string[] = [];
    page.on('request', (request) => {
      const url = new URL(request.url());
      if (/\/api\/v1\/projects\/[^/]+\/tasks$/.test(url.pathname)) asked.push(url.search);
    });
    await openDashboard(page, tasksServer, many(120, 3), { tab: 'kanban' });
    await expect(page.locator('.kanban-column[data-status="todo"] .kanban-card')).toHaveCount(50);
    await page.locator('#tab-list').click();
    await expect(page.locator('.task-card').first()).toBeVisible();
    expect(asked).toContain('?limit=0');
    expect(asked.every((query) => /[?&]limit=(0|[1-9]\d?)(&|$)/.test(query))).toBe(true);
    const shown = asked.map((query) => Number(new URLSearchParams(query).get('limit')));
    expect(Math.max(...shown)).toBeLessThanOrEqual(50);
  });

  test('a project still on phases is paged too (ATM-1240): its phases as sprints, the other columns by phase then key', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await expect(page.locator('.kanban-column[data-status="blocked"] .kanban-card')).toHaveCount(1);
    expect(tasksServer.listRequests.some((q) => q.startsWith('status=blocked&sort=phase&'))).toBe(true);
    await page.locator('#kanban-group-by-sprint').check();
    await expect(page.locator('.kanban-lane-header').first()).toContainText('Phase 0');
    await expect.poll(() => tasksServer.listRequests.some((q) => /sprint=Phase\+\d/.test(q))).toBe(true);
  });

  test('a switch of tab and back asks atm for no page, and the board comes back as it was', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, many(120, 3), { tab: 'kanban' });
    const todo = page.locator('.kanban-column[data-status="todo"]');
    await expect(todo.locator('.kanban-card')).toHaveCount(50);
    const asked = tasksServer.listRequests.length;
    await page.locator('#tab-graph').click();
    await expect(page.locator('#panel-graph:not([hidden]) #dep-graph')).toBeVisible();
    await page.locator('#tab-kanban').click();
    await expect(todo.locator('.kanban-card')).toHaveCount(50);
    await expect(todo.locator('.kanban-count')).toHaveText('120');
    expect(tasksServer.listRequests.slice(asked)).toEqual([]);
  });
});
