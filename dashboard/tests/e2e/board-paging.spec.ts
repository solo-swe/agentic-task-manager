import { expect, openDashboard, test } from './helpers';

// ATM-1236: the board loads only what it shows: each column asks atm for its own query (the filters on, its status,
// its order) a page at a time, more as its end scrolls into view, and its count is atm's.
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
    // Each column asked for its own first page, in its own order
    expect(tasksServer.listRequests).toContain('status=todo&sort=ready_first&offset=0&limit=50');
    expect(tasksServer.listRequests).toContain('status=done&sort=recently_completed&offset=0&limit=50');
    await todo.locator('.kanban-load-more').scrollIntoViewIfNeeded();
    await expect(todo.locator('.kanban-card')).toHaveCount(100);
    expect(tasksServer.listRequests).toContain('status=todo&sort=ready_first&offset=50&limit=50');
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
