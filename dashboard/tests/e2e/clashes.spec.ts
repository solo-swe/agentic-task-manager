import type { FieldClash } from '../../../.generated/dashboard/api';
import { expect, openDashboard, test } from './helpers';
import { E2E_SESSION } from './session.mjs';

// Conflicts a person settles (ATM-1233): a task whose field two machines wrote differently says so on its card and in
// its details, with each side's value and author; the person picks one and settles it through atm's settlements route
// (ATM-1219); a settle that changed meanwhile is refused and shown again as it is now

const clash = (sides: [string, string][]): FieldClash => ({
  id: 'item.name.a:1+b:2',
  task: 'T-001',
  field: 'name',
  kept: sides[0][0],
  sides: sides.map(([value, author]) => ({ value, author, at: '2026-12-24T10:00:00Z' })),
});

test.describe('conflicts', () => {
  test('shown on the card and in the details; a side picked is settled and the conflict goes', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.clashing([
      clash([
        ['Mine', 'Ada'],
        ['Theirs', 'Bo'],
      ]),
    ]);
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    const card = page.locator('.kanban-card[data-id="T-001"]');
    await expect(card.locator('.clash-chip')).toHaveText('Conflict');
    await expect(page.locator('.kanban-card[data-id="T-002"] .clash-chip')).toHaveCount(0);

    await card.locator('.kanban-card-name, a').first().click();
    const panel = page.locator('#detail-overlay.open #detail-clashes');
    await expect(panel.locator('.clash[data-field="name"] .clash-value')).toHaveText(['Mine', 'Theirs']);
    await expect(panel.locator('.clash-by').nth(1)).toContainText('Bo');
    await panel.locator('.clash-side').nth(1).locator('input[type="radio"]').check();
    await panel.locator('.clash-settle').click();

    await expect(panel).toHaveCount(0);
    await expect(card.locator('.clash-chip')).toHaveCount(0);
    expect(tasksServer.settlements).toEqual([
      { body: { clash: 'item.name.a:1+b:2', value: 'Theirs' }, session: E2E_SESSION },
    ]);
  });

  test('a value of the person’s own is settled', async ({ page, tasksServer }) => {
    tasksServer.clashing([
      clash([
        ['Mine', 'Ada'],
        ['Theirs', 'Bo'],
      ]),
    ]);
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await page.locator('.kanban-card[data-id="T-001"]').locator('.kanban-card-name, a').first().click();
    const panel = page.locator('#detail-overlay.open #detail-clashes');
    await panel.locator('.clash-own').fill('Both, merged');
    await panel.locator('.clash-settle').click();
    await expect(panel).toHaveCount(0);
    expect(tasksServer.settlements.map((s) => s.body)).toEqual([{ clash: 'item.name.a:1+b:2', value: 'Both, merged' }]);
  });

  test('a settle that changed meanwhile is refused and the conflict shown again as it is now', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.clashing([
      clash([
        ['Mine', 'Ada'],
        ['Theirs', 'Bo'],
      ]),
    ]);
    tasksServer.settledMeanwhile = [
      clash([
        ['Mine', 'Ada'],
        ['Newer', 'Cy'],
      ]),
    ];
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await page.locator('.kanban-card[data-id="T-001"]').locator('.kanban-card-name, a').first().click();
    const panel = page.locator('#detail-overlay.open #detail-clashes');
    await panel.locator('.clash-settle').click();
    await expect(panel.locator('.clash-refused')).toContainText('changed or was settled since');
    await expect(panel.locator('.clash-value')).toHaveText(['Mine', 'Newer']);
  });
});
