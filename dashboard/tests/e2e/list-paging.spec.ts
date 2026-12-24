import { expect, filterButton, matchCount, openDashboard, openFilters, test } from './helpers';

// ATM-1235: the List loads only what it shows: each group asks atm for a page of its tasks at a time, more as its end
// scrolls into view, and its counts are atm's (the filters' "N of M", a group's "d of n done"), not the loaded tasks'.
const many = (n: number) => ({
  meta: { id: 'paged', project: 'Paged', key: 'PG', labels: [] },
  tasks: Array.from({ length: n }, (_, i) => ({
    id: `T-${String(i + 1).padStart(3, '0')}`,
    number: i + 1,
    name: `Task ${i + 1}`,
    type: 'feature',
    status: i < 10 ? 'done' : 'todo',
    labels: i % 2 === 0 ? ['even'] : [],
  })),
});

test.describe('the paged List', () => {
  test('shows a page, then more as its end scrolls into view, asking atm a page at a time', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, many(120), { tab: 'list' });
    const cards = page.locator('#phases .task-card');
    await expect(cards).toHaveCount(50);
    await expect(page.locator('#phases .list-more')).toHaveText('Show more · 70 left');
    expect(tasksServer.listRequests).toEqual(['offset=0&limit=50']);
    await page.locator('#phases .list-more').scrollIntoViewIfNeeded();
    await expect(cards).toHaveCount(100);
    await page.locator('#phases .list-more').scrollIntoViewIfNeeded();
    await expect(cards).toHaveCount(120);
    await expect(page.locator('#phases .list-more')).toHaveCount(0);
    expect(tasksServer.listRequests).toEqual(['offset=0&limit=50', 'offset=50&limit=50', 'offset=100&limit=50']);
  });

  test('the counts are atm’s: each group’s tasks and done, the tasks with no label a group, the filters’ N of M', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, many(120), { tab: 'list' });
    await expect(matchCount(page)).toHaveText('120 of 120 tasks');
    await page.locator('#list-group').selectOption('label');
    const header = (key: string) => page.locator(`.list-group[data-group="${key}"] .list-group-count`);
    await expect(header('even')).toHaveText('60 tasks · 5 of 60 done');
    await expect(header(':none')).toHaveText('60 tasks · 5 of 60 done');
    await expect(page.locator('.list-group[data-group=":none"] .list-group-name')).toHaveText('No label');
    expect(tasksServer.listRequests).toContain('label=%3Anone&offset=0&limit=50');
    // A label filter narrows the groups to its own, and the count to what it keeps
    await openFilters(page);
    await filterButton(page, 'label', 'even').click();
    await expect(matchCount(page)).toHaveText('60 of 120 tasks');
    await expect(page.locator('.list-group')).toHaveCount(1);
    await expect(header('even')).toHaveText('60 tasks · 5 of 60 done');
  });
});
