import type { Page } from '@playwright/test';
import { expect, projectDocument, test, type TasksServer } from './helpers';

async function openCards(page: Page, tasksServer: TasksServer) {
  await tasksServer.asApp();
  tasksServer.use('standard');
  const id = tasksServer.projectId;
  const header = {
    id: 'r2',
    reference: 'CR-2',
    number: 2,
    title: 'Trim the names the sidebar gives its tabs, so a long one doesn’t push the others out',
    status: 'changes_requested',
    tasks: [],
    author: 'claude:a',
    reviewers: [],
    created: '2026-11-17T10:00:00Z',
    updated: '2026-11-17T10:00:00Z',
  };
  tasksServer
    .setReviews({ reviews: [{ review: header, branch: null, chains: 0, open: 0, needs_you: false }], you: 'Ana' })
    .setReview('CR-2', {
      review: header,
      summary: '',
      branch: null,
      rounds: [{ number: 1, kind: { kind: 'files' }, files: [], by: 'claude:a', at: '' }],
      chains: [],
      view: { round: 1, against: null, files: [] },
      needs_you: false,
      you: 'Ana',
    });
  tasksServer.setDocument(projectDocument('docs/sidebar.md', '# Sidebar design\n\nThe tabs.\n'));
  tasksServer.link(`/projects/${id}/kanban`);
  await page.goto('/');
  await expect(page.locator('#app-sidebar')).toBeVisible();
  await tasksServer.pushLink(`/projects/${id}/tasks/T-001`);
  await expect(page.getByRole('heading', { name: 'T-001 Set up repository' })).toBeVisible();
  await tasksServer.pushLink(`/projects/${id}/reviews/CR-2`);
  await expect(page.locator('#review-approve')).toBeVisible();
  await tasksServer.pushLink(`/projects/${id}/documents/docs/sidebar.md`);
  await expect(page.getByRole('heading', { name: 'Sidebar design' }).first()).toBeVisible();
  await tasksServer.pushLink('/settings/sidebar');
}

test.describe('card tabs (ATM-1110)', () => {
  test('hidden, the rail keeps each card tab’s height, its colored line and its status; pointing at it moves no row (ATM-1266) @webkit', async ({
    page,
    tasksServer,
  }) => {
    await openCards(page, tasksServer);
    await page.locator('#sidebar-size-card').click();
    await expect(page.locator('#app-sidebar-open .app-sidebar-tab.card')).toHaveCount(3);
    const rows = (nav: string) =>
      page
        .locator(`${nav} .app-sidebar-section:not(.pinned, .projects) .app-sidebar-tab`)
        .evaluateAll((els) =>
          els.map((el) => [Math.round(el.getBoundingClientRect().top), Math.round(el.getBoundingClientRect().height)]),
        );
    const shown = await rows('#app-sidebar');
    await page.locator('#app-sidebar-toggle').click();
    const rail = page.locator('#app-sidebar-rail');
    await expect(rail).toBeVisible();
    expect(await rows('#app-sidebar-rail')).toEqual(shown);
    const cards = rail.locator('.app-sidebar-rail-item.card');
    await expect(cards).toHaveCount(3);
    const withStatus = cards.filter({ has: page.locator('.app-sidebar-card-status') });
    await expect(withStatus).toHaveCount(2);
    await expect(withStatus.first().locator('.app-sidebar-card-status')).toBeVisible();
    await expect(withStatus.first().locator('.app-sidebar-card-title')).toBeHidden();
    await expect(rail.locator('.app-sidebar-rail-item.card .app-sidebar-tab-mark').first()).toBeVisible();
    const peek = page.locator('#app-sidebar.peeking');
    await expect(async () => {
      await page.mouse.move(600, 300);
      await rail.locator('.app-sidebar-heading').nth(0).hover();
      await expect(peek).toBeVisible({ timeout: 1000 });
    }).toPass();
    expect(await rows('#app-sidebar.peeking')).toEqual(shown);
  });

  test('a task’s, a review’s and a document’s tab as cards, their title and status; minimal again, one line @webkit', async ({
    page,
    tasksServer,
  }) => {
    await openCards(page, tasksServer);
    const id = tasksServer.projectId;
    const tab = (address: string) => page.locator(`#app-sidebar-open .app-sidebar-tab[data-address^="${address}"]`);
    const kanban = tab(`/projects/${id}/kanban`);
    const task = tab(`/projects/${id}/tasks/T-001`);
    const review = tab(`/projects/${id}/reviews/CR-2`);
    const doc = tab(`/projects/${id}/documents/docs/sidebar.md`);
    await expect(page.locator('#sidebar-size [aria-checked="true"]')).toHaveText('Minimal');
    await expect(page.locator('#app-sidebar-open .app-sidebar-tab.card')).toHaveCount(0);
    const minimal = (await task.boundingBox())!.height;

    await page.locator('#sidebar-size-card').click();
    await expect(task).toHaveClass(/\bcard\b/);
    await expect(task.locator('.app-sidebar-card-title')).toHaveText('Set up repository, Done');
    await expect(task.locator('.app-sidebar-card-status')).toHaveAttribute('title', 'Done');
    await expect(review.locator('.app-sidebar-card-title')).toContainText('Trim the names the sidebar gives its tabs');
    await expect(review.locator('.app-sidebar-card-status')).toHaveAttribute('title', 'Changes asked');
    await expect(doc.locator('.app-sidebar-card-title')).toHaveText('Sidebar design');
    await expect(doc.locator('.app-sidebar-card-status')).toHaveCount(0);
    await expect(kanban).not.toHaveClass(/\bcard\b/);
    const card = (await review.boundingBox())!.height;
    expect(card / minimal).toBeGreaterThan(1.8);
    expect(card / minimal).toBeLessThan(2.8);
    const title = review.locator('.app-sidebar-card-title');
    expect(await title.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
    await expect(page.locator('#app-sidebar-rail .card')).toHaveCount(0);

    await page.locator('#sidebar-size-minimal').click();
    await expect(page.locator('#app-sidebar-open .app-sidebar-tab.card')).toHaveCount(0);
    expect((await task.boundingBox())!.height).toBe(minimal);
  });
});
