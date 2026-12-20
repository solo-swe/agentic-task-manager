import { expect, projectDocument, test } from './helpers';

// ATM-1110: Settings ▸ Sidebar ▸ Tab size. As cards, a task's, a code review's and a document's tab in the app's
// sidebar show under their id line the title of what they show, and a task's or a review's status; a page with no
// title of its own stays one line
test.describe('card tabs (ATM-1110)', () => {
  test('a task’s, a review’s and a document’s tab as cards, their title and status; minimal again, one line @webkit', async ({
    page,
    tasksServer,
  }) => {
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
    // Each page shown once, so the page has what it shows
    await tasksServer.pushLink(`/projects/${id}/tasks/T-001`);
    await expect(page.getByRole('heading', { name: 'T-001 Set up repository' })).toBeVisible();
    await tasksServer.pushLink(`/projects/${id}/reviews/CR-2`);
    await expect(page.locator('#review-approve')).toBeVisible();
    await tasksServer.pushLink(`/projects/${id}/documents/docs/sidebar.md`);
    await expect(page.getByRole('heading', { name: 'Sidebar design' }).first()).toBeVisible();
    await tasksServer.pushLink('/settings/sidebar');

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
    // A page with no title of its own: one line
    await expect(kanban).not.toHaveClass(/\bcard\b/);
    // About two to two and a half minimal tabs tall; a long title cut at two lines
    const card = (await review.boundingBox())!.height;
    expect(card / minimal).toBeGreaterThan(1.8);
    expect(card / minimal).toBeLessThan(2.8);
    const title = review.locator('.app-sidebar-card-title');
    expect(await title.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
    // The rail keeps its icons, one line each
    await expect(page.locator('#app-sidebar-rail .card')).toHaveCount(0);

    await page.locator('#sidebar-size-minimal').click();
    await expect(page.locator('#app-sidebar-open .app-sidebar-tab.card')).toHaveCount(0);
    expect((await task.boundingBox())!.height).toBe(minimal);
  });
});
