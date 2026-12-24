import type { Page } from '@playwright/test';
import { closeFilters, expect, filterButton, loadFixture, openDashboard, openFilters, openView, test } from './helpers';

const column = (page: Page, status: string) => page.locator(`.kanban-column[data-status="${status}"]`);
const cardIds = (page: Page, status: string) =>
  column(page, status)
    .locator('.kanban-card')
    .evaluateAll((cards) => cards.map((c) => (c as HTMLElement).dataset.id));
const card = (page: Page, id: string) => page.locator(`.kanban-card[data-id="${id}"]`);

async function openKanban(
  page: Page,
  tasksServer: Parameters<typeof openDashboard>[1],
  data: Parameters<typeof openDashboard>[2],
) {
  // Next up is atm's answer, from the project's summary in api/projects (T-321)
  await openDashboard(page, tasksServer.withAtmSummary(), data);
  await openView(page, 'kanban');
  await expect(page.locator('#kanban')).toBeVisible();
}

test.describe('Kanban board', () => {
  test('status columns with counts; Other only for unknown statuses', async ({ page, tasksServer }) => {
    await openKanban(page, tasksServer, 'kanban');
    const columns = await page
      .locator('.kanban-column')
      .evaluateAll((cols) => cols.map((c) => (c as HTMLElement).dataset.status));
    expect(columns).toEqual(['todo', 'in_progress', 'in_review', 'blocked', 'done', 'other']);
    await expect(page.locator('.kanban-column-title')).toHaveText([
      'To Do',
      'In Progress',
      'In Review',
      'Blocked',
      'Done',
      'Other',
    ]);
    await expect(page.locator('.kanban-count')).toHaveText(['6', '3', '0', '2', '24', '1']);
  });

  test('cards are ordered like the loop works', async ({ page, tasksServer }) => {
    await openKanban(page, tasksServer, 'kanban');
    // Todo: ready first (by priority, then ID; phases no longer count), then waiting
    expect(await cardIds(page, 'todo')).toEqual(['T-028', 'T-029', 'T-032', 'T-030', 'T-031', 'T-033']);
    // In progress: most recently started first
    expect(await cardIds(page, 'in_progress')).toEqual(['T-027', 'T-025', 'T-026']);
    // Done: most recently completed first
    expect((await cardIds(page, 'done')).slice(0, 3)).toEqual(['T-024', 'T-023', 'T-022']);
    expect(await cardIds(page, 'blocked')).toEqual(['T-035', 'T-034']);
  });

  test("a project's git worktrees on one board: each task where it got furthest, with its branch", async ({
    page,
    tasksServer,
  }) => {
    const tasks = loadFixture('kanban').tasks;
    // A linked worktree's copies come as views, with atm's derived values from that worktree (T-387)
    const view = (task: Record<string, unknown>, kind: string) => ({
      task,
      derived: { kind, ready: kind === 'todo', waiting_for: [], priority: 'P2', archived: false },
    });
    const copy = (id: string, kind: string, fields: Record<string, unknown>) =>
      view({ ...tasks.find((t) => t.id === id)!, ...fields }, kind);
    const onlyHere = { id: 'T-099', name: 'Only here', phase: 1, type: 'feature', description: '', status: 'todo' };
    tasksServer.worktrees([
      { path: '/projects/fixture', branch: 'main', main: true },
      {
        path: '/projects/fixture-2',
        branch: 'agent-2',
        main: false,
        tasks: [
          copy('T-029', 'active', { status: 'in_progress', started_at: '2026-01-02T00:00:00Z' }),
          copy('T-027', 'done', { status: 'done', completed_at: '2026-04-05T00:00:00Z' }), // the newest: shown first
          copy('T-024', 'todo', { status: 'todo' }), // behind the main worktree: not shown
          view(onlyHere, 'todo'),
        ],
        // Which copies the board shows from here, as atm ranks them (ATM-724): not T-024, behind main's
        shown: ['T-027', 'T-029', 'T-099'],
      },
    ]);
    await openKanban(page, tasksServer, 'kanban');
    await expect(column(page, 'in_progress').locator('.kanban-card[data-id="T-029"]')).toBeVisible();
    await expect(column(page, 'done').locator('.kanban-card[data-id="T-027"]')).toBeVisible();
    await expect(column(page, 'todo').locator('.kanban-card[data-id="T-099"]')).toBeVisible();
    // Ready as atm says it in that worktree
    await expect(card(page, 'T-099').locator('.kanban-readiness')).toHaveText('Ready');
    for (const id of ['T-029', 'T-027', 'T-099']) {
      await expect(card(page, id).locator('.branch-chip')).toHaveText('agent-2');
    }
    await expect(card(page, 'T-024').locator('.branch-chip')).toHaveCount(0);
    await expect(column(page, 'done').locator('.kanban-card[data-id="T-024"]')).toBeVisible();
    // Paged (ATM-1242): atm's pages hold each task from where it got furthest
    expect(tasksServer.listRequests.length).toBeGreaterThan(0);
    await card(page, 'T-027').click();
    await expect(page.locator('#detail-overlay.open .branch-chip')).toHaveText('agent-2');
    await page.keyboard.press('Escape');

    // The branch merged and its worktree was removed: the board shows the main worktree's tasks again
    tasksServer.worktrees([{ path: '/projects/fixture', branch: 'main', main: true }]);
    await page.locator('#reload-btn').click();
    await expect(page.locator('.branch-chip')).toHaveCount(0);
    await expect(card(page, 'T-099')).toHaveCount(0);
    await expect(column(page, 'todo').locator('.kanban-card[data-id="T-029"]')).toBeVisible();
  });

  test('on sidedb (ATM-1216): every worktree shows the one database, each task once and with no branch', async ({
    page,
    tasksServer,
  }) => {
    // As atm serves a sidedb project's worktrees: listed, but no copy differs from main's, as all are the one database
    tasksServer.onSidedb().worktrees([
      { path: '/projects/fixture', branch: 'main', main: true },
      { path: '/projects/fixture-2', branch: 'agent-2', main: false, tasks: [], shown: [] },
      { path: '/projects/fixture-3', branch: 'agent-3', main: false, tasks: [], shown: [] },
    ]);
    await openKanban(page, tasksServer, 'kanban');
    await expect(column(page, 'todo').locator('.kanban-card[data-id="T-029"]')).toBeVisible();
    // Each task once: no worktree adds a copy
    const ids = await page.locator('.kanban-card').evaluateAll((cards) => cards.map((c) => c.getAttribute('data-id')));
    expect(ids.length).toBeGreaterThan(0);
    expect(new Set(ids).size).toBe(ids.length);
    await expect(page.locator('.branch-chip')).toHaveCount(0);
    await card(page, 'T-029').click();
    await expect(page.locator('#detail-overlay.open .branch-chip')).toHaveCount(0);
  });

  test('todo cards show readiness', async ({ page, tasksServer }) => {
    await openKanban(page, tasksServer, 'kanban');
    await expect(card(page, 'T-029').locator('.kanban-readiness')).toHaveText('Ready');
    await expect(card(page, 'T-030').locator('.kanban-readiness')).toHaveText('Waiting on T-025, T-026');
    await expect(card(page, 'T-031').locator('.kanban-readiness')).toHaveText('Waiting on T-999');
    await expect(card(page, 'T-025').locator('.kanban-readiness')).toHaveCount(0);
  });

  test('Next up marks the task the loop would pick, and moves when it is done', async ({ page, tasksServer }) => {
    await openKanban(page, tasksServer, 'kanban');
    await expect(page.locator('.kanban-card.next-up')).toHaveCount(1);
    await expect(card(page, 'T-028')).toHaveClass(/next-up/);
    await expect(card(page, 'T-028').locator('.kanban-next-up')).toHaveText('Next up');

    const data = loadFixture('kanban');
    data.tasks.find((t) => t.id === 'T-028')!.status = 'done';
    tasksServer.use(data);
    await page.locator('#reload-btn').click();
    await expect(card(page, 'T-029')).toHaveClass(/next-up/);
    await expect(page.locator('.kanban-card.next-up')).toHaveCount(1);
  });

  test('no Next up without one from atm (a summary without next)', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'kanban');
    await openView(page, 'kanban');
    await expect(card(page, 'T-028')).toBeVisible();
    await expect(page.locator('.kanban-card.next-up')).toHaveCount(0);
  });

  test("a project's own statuses make the columns, by kind", async ({ page, tasksServer }) => {
    const data = loadFixture('kanban');
    data.meta = {
      ...data.meta,
      statuses: [
        { id: 'todo', label: 'Backlog', kind: 'todo' },
        { id: 'in_progress', label: 'Doing', kind: 'active' },
        { id: 'awaiting_user', label: 'Awaiting you', kind: 'review' },
        { id: 'done', label: 'Shipped', kind: 'done' },
      ],
    };
    data.tasks.find((t) => t.id === 'T-025')!.status = 'awaiting_user';
    await openKanban(page, tasksServer, data);
    await expect(page.locator('.kanban-column-title')).toHaveText([
      'Backlog',
      'Doing',
      'Awaiting you',
      'Shipped',
      'Other',
    ]);
    expect(await cardIds(page, 'awaiting_user')).toEqual(['T-025']);
    // blocked is no longer one of its statuses: those tasks show under Other
    expect(await cardIds(page, 'other')).toContain('T-035');
  });

  test('In Review: its own column; cards and the detail panel say how long it has waited', async ({
    page,
    tasksServer,
  }) => {
    await page.clock.setFixedTime(new Date('2026-04-03T13:30:00Z'));
    const data = loadFixture('kanban');
    Object.assign(
      data.tasks.find((t) => t.id === 'T-025')!,
      {
        status: 'in_review',
        review_requested_at: '2026-04-03T11:00:00Z',
        notes: [{ at: '2026-04-03T11:00:00Z', kind: 'review', text: 'Check the column order' }],
      },
    );
    await openKanban(page, tasksServer, data);
    expect(await cardIds(page, 'in_review')).toEqual(['T-025']);
    await expect(card(page, 'T-025').locator('.review-wait')).toHaveText('Waiting for review · 2 h');
    await card(page, 'T-025').click();
    await expect(page.locator('#detail-review')).toContainText('Waiting for review · 2 h');
    await expect(page.locator('#detail-review .review-note')).toHaveText('Check the column order');
  });

  test('Next up for the standard fixture', async ({ page, tasksServer }) => {
    await openKanban(page, tasksServer, 'standard');
    await expect(page.locator('.kanban-card.next-up')).toHaveAttribute('data-id', 'T-006');
  });

  test('clicking a card or pressing Enter on it opens its details', async ({ page, tasksServer }) => {
    await openKanban(page, tasksServer, 'kanban');
    await card(page, 'T-030').click();
    await expect(page.locator('#detail-panel h3')).toHaveText('T-030 Waiting on work in progress');
    await page.keyboard.press('Escape');
    // The card's one stop for the keyboard is its link (ATM-698)
    await card(page, 'T-025').locator('.card-link').focus();
    await page.keyboard.press('Enter');
    await expect(page.locator('#detail-panel h3')).toHaveText('T-025 Build the board');
  });

  // ATM-698: a card is a real link to its details, for Copy Link and a new tab; a plain click still opens them here
  test('a card is a link to its details: its address the page’s with ?task=, a plain click in place', async ({
    page,
    tasksServer,
  }) => {
    await openKanban(page, tasksServer, 'kanban');
    const link = card(page, 'T-025').locator('a.card-link');
    await expect(link).toHaveAttribute('href', /^\/projects\/[^/?]+(\/kanban)?\?(.*&)?task=T-025$/);
    // A click anywhere on the card is the link's (it covers the card), and opens the details here
    const before = await page.evaluate(() => history.length);
    await card(page, 'T-025').click({ position: { x: 8, y: 8 } });
    await expect(page.locator('#detail-panel h3')).toHaveText('T-025 Build the board');
    expect(await page.evaluate(() => history.length)).toBe(before + 1);
  });

  // ATM-619: a card in review shows its code review, a link that opens it from the board, not the task
  test('a card in review links to its code review: Enter or a click opens it; ⌘-click a tab of its own', async ({
    page,
    tasksServer,
  }) => {
    const data = loadFixture('standard');
    Object.assign(
      data.tasks.find((t) => t.id === 'T-004')!,
      {
        status: 'in_review',
        code_reviews: [{ id: 'u2', ref: 'CR-2' }],
      },
    );
    await openKanban(page, tasksServer, data);
    const link = card(page, 'T-004').locator('.card-review .review-link');
    await expect(link).toHaveAttribute('data-review', 'CR-2');
    const reviews = `/projects/${tasksServer.projectId}/reviews`;
    const [tab] = await Promise.all([
      page.context().waitForEvent('page'),
      link.click({ modifiers: [process.platform === 'darwin' ? 'Meta' : 'Control'] }),
    ]);
    await expect.poll(() => new URL(tab.url()).pathname).toBe(`${reviews}/CR-2`);
    await tab.close();
    await expect(page.locator('#detail-overlay')).not.toHaveClass(/open/);
    // Enter on the link (in the card's tab order) opens the review, not the task's details
    await link.focus();
    await page.keyboard.press('Enter');
    await expect.poll(() => new URL(page.url()).pathname).toBe(`${reviews}/CR-2`);
    expect(new URL(page.url()).searchParams.get('task')).toBeNull();
  });

  // ATM-621: the badge says where the review stands, from the task's own view (atm serves each review's status with
  // its tasks): waiting, then approved after the next refresh; the details say it too
  test('a card’s code review badge says the review’s status, and follows its decision on the next refresh', async ({
    page,
    tasksServer,
  }) => {
    const data = loadFixture('standard');
    Object.assign(
      data.tasks.find((t) => t.id === 'T-004')!,
      {
        status: 'in_review',
        code_reviews: [{ id: 'u2', ref: 'CR-2' }],
      },
    );
    tasksServer.reviewStatuses = { u2: 'waiting' };
    await openDashboard(page, tasksServer.withAtmSummary(), data, { tab: 'kanban' });
    const status = card(page, 'T-004').locator('.card-review .review-link-status');
    await expect(status).toHaveText('Waiting for review');
    await expect(status).toHaveAttribute('data-status', 'waiting');
    // Approved: the views change (their stamp has the reviews' files), and atm telling of the change shows it
    tasksServer.reviewStatuses = { u2: 'approved' };
    await expect.poll(() => tasksServer.waitsForChanges).toBeGreaterThan(0);
    tasksServer.use({ ...data, meta: { ...data.meta, refreshed: 1 } }).changed();
    await expect(status).toHaveText('Approved');
    await expect(status).toHaveAttribute('data-status', 'approved');
    // The details say it too
    await card(page, 'T-004').locator('.kanban-card-name').click();
    await expect(page.locator('#detail-review .review-link-status')).toHaveText('Approved');
  });

  // Hakan: on a narrow card the badge broke inside its parts, "CR-" over "79", "Waiting for" over "review". It wraps
  // between them now, each kept on one line, and stays inside the card
  test('a narrow card’s code review badge wraps between its parts, never inside one', async ({ page, tasksServer }) => {
    const data = loadFixture('standard');
    Object.assign(
      data.tasks.find((t) => t.id === 'T-004')!,
      {
        status: 'in_review',
        code_reviews: [{ id: 'u2', ref: 'CR-79' }],
      },
    );
    tasksServer.reviewStatuses = { u2: 'waiting' };
    await openDashboard(page, tasksServer.withAtmSummary(), data, { tab: 'kanban' });
    const the = card(page, 'T-004');
    const link = the.locator('.card-review .review-link');
    await expect(link.locator('.review-link-status')).toHaveText('Waiting for review');
    await the.evaluate((c) => ((c as HTMLElement).style.width = '200px'));
    const parts = await link.evaluate((a) => {
      const line = parseFloat(getComputedStyle(a).lineHeight) || 16;
      const box = a.getBoundingClientRect();
      const card = a.closest('.kanban-card')!.getBoundingClientRect();
      return {
        broken: [...a.children].filter((p) => p.getBoundingClientRect().height > line * 1.4).map((p) => p.textContent),
        inside: box.right <= card.right + 0.5,
      };
    });
    expect(parts).toEqual({ broken: [], inside: true });
  });

  test('skipped tasks are hidden behind a toggle', async ({ page, tasksServer }) => {
    await openKanban(page, tasksServer, 'kanban');
    await expect(column(page, 'skipped')).toHaveCount(0);
    await page.locator('#kanban-show-skipped').check();
    await expect(column(page, 'skipped').locator('.kanban-card')).toHaveCount(2);
  });

  test('Done shows the 20 most recent tasks until "Show all"', async ({ page, tasksServer }) => {
    await openKanban(page, tasksServer, 'kanban');
    await expect(column(page, 'done').locator('.kanban-card')).toHaveCount(20);
    await column(page, 'done').getByRole('button', { name: 'Show all (24)' }).click();
    await expect(column(page, 'done').locator('.kanban-card')).toHaveCount(24);
    await expect(column(page, 'done').getByRole('button', { name: /Show all/ })).toHaveCount(0);
    await column(page, 'done').getByRole('button', { name: 'Show the latest 20' }).click();
    await expect(column(page, 'done').locator('.kanban-card')).toHaveCount(20);
  });

  // @webkit: the app's engine (Hakan: in the app, the regular themes' board scrolled as a whole, with a scrollbar)
  test('columns reach down to the status bar and scroll inside; the page itself never scrolls (T-237, T-262) @webkit', async ({
    page,
    tasksServer,
  }) => {
    for (const height of [1600, 720]) {
      await page.setViewportSize({ width: 1280, height });
      await openKanban(page, tasksServer, 'kanban');
      const done = column(page, 'done');
      // "Show all" is remembered: only the first round has the button
      const showAll = done.getByRole('button', { name: /Show all/ });
      if (await showAll.count()) await showAll.click();
      // One scrollbar at most: the page is exactly the window's height
      expect(await page.evaluate(() => document.documentElement.scrollHeight)).toBe(height);
      // The board doesn't scroll as a whole: its columns fit it, each scrolling inside (without a scrollbar)
      const board = page.locator('.kanban-board');
      expect(await board.evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(0);
      const footer = (await page.locator('footer').boundingBox())!;
      const box = (await done.boundingBox())!;
      expect(footer.y - (box.y + box.height)).toBeGreaterThanOrEqual(0);
      expect(footer.y - (box.y + box.height)).toBeLessThanOrEqual(40);
      const cards = done.locator('.kanban-cards');
      expect(await cards.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
    }
  });

  test('a long column hides its scrollbar and says how many cards are above and below (T-262)', async ({
    page,
    tasksServer,
  }) => {
    await page.setViewportSize({ width: 1280, height: 720 });
    await openKanban(page, tasksServer, 'kanban');
    const done = column(page, 'done');
    await done.getByRole('button', { name: /Show all/ }).click();
    const cards = done.locator('.kanban-cards');
    // Reaching the button scrolled the column down: back to the top
    await cards.evaluate((el) => (el.scrollTop = 0));
    // No scrollbar takes room: the scroller is as wide inside as it is outside
    expect(await cards.evaluate((el) => (el as HTMLElement).offsetWidth - el.clientWidth)).toBe(0);
    await expect(done.locator('.kanban-more.top')).toHaveCount(0);
    await expect(done.locator('.kanban-more.bottom')).toHaveText(/^▼ \d+ more$/);

    // The wheel scrolls the column, not the page
    const box = (await cards.boundingBox())!;
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.wheel(0, 400);
    await expect.poll(() => cards.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
    expect(await page.evaluate(() => scrollY)).toBe(0);
    await expect(done.locator('.kanban-more.top')).toHaveText(/^▲ \d+ more$/);

    // At the end, nothing below; a hint scrolls a page back up
    await cards.evaluate((el) => (el.scrollTop = el.scrollHeight));
    await expect(done.locator('.kanban-more.bottom')).toHaveCount(0);
    const before = await cards.evaluate((el) => el.scrollTop);
    await done.locator('.kanban-more.top').click();
    await expect.poll(() => cards.evaluate((el) => el.scrollTop)).toBeLessThan(before);

    // A short column shows neither
    await expect(column(page, 'in_progress').locator('.kanban-more')).toHaveCount(0);
  });

  test('grouped by sprint, the lanes scroll as one and the page still does not (T-262)', async ({
    page,
    tasksServer,
  }) => {
    await page.setViewportSize({ width: 1280, height: 720 });
    await openKanban(page, tasksServer, 'kanban');
    await page.locator('#kanban-group-by-sprint').check();
    // Each lane's cards come from atm once it is on screen (ATM-1236): measured once they are there
    await expect(page.locator('.kanban-lane .kanban-card').first()).toBeVisible();
    const kanban = page.locator('#kanban');
    await expect.poll(() => kanban.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
    expect(await page.evaluate(() => document.documentElement.scrollHeight)).toBe(720);
    // Columns are as long as their cards: nothing is cut off inside a lane
    await expect(page.locator('.kanban-more')).toHaveCount(0);
  });

  test('many long labels stay on one line; +N shows them all without opening the task (T-256)', async ({
    page,
    tasksServer,
  }) => {
    const data = loadFixture('kanban');
    const labels = ['security', 'dashboard-performance-improvements', 'interactive', 'spike-2', 'ux'];
    const id = 'T-028';
    data.tasks.find((t) => t.id === id)!.labels = labels;
    await openKanban(page, tasksServer, data);

    // One line of chips, not three, and inside the card
    const row = (await card(page, id).locator('.label-chips').boundingBox())!;
    const box = (await card(page, id).boundingBox())!;
    expect(row.height).toBeLessThan(24);
    expect(row.x + row.width).toBeLessThanOrEqual(box.x + box.width);
    const chips = card(page, id).locator('.label-chips > span.label-chip');
    await expect(chips).toHaveCount(2);
    const more = card(page, id).locator('.label-more');
    await expect(more).toHaveText('+3');

    await more.hover();
    await expect(page.locator('.label-popover .label-chip')).toHaveCount(5);
    await more.click();
    await expect(page.locator('#detail-overlay.open')).toHaveCount(0);
    await page.mouse.move(0, 0);
    await expect(page.locator('.label-popover')).toBeVisible(); // pinned
    await page.keyboard.press('Escape');
    await expect(page.locator('.label-popover')).toHaveCount(0);
  });

  test('filters apply; a status filter empties columns but keeps them', async ({ page, tasksServer }) => {
    await openKanban(page, tasksServer, 'kanban');
    await openFilters(page);
    await filterButton(page, 'sprint', 'Phase 2').click();
    await expect(page.locator('.kanban-count')).toHaveText(['3', '1', '0', '1', '0', '1']);
    await expect(column(page, 'done').locator('.kanban-empty')).toHaveText('No tasks');
    await filterButton(page, 'sprint', 'all').click();
    await filterButton(page, 'status', 'done').click();
    await filterButton(page, 'status', 'blocked').click();
    const columns = await page
      .locator('.kanban-column')
      .evaluateAll((cols) => cols.map((c) => (c as HTMLElement).dataset.status));
    expect(columns).toEqual(['todo', 'in_progress', 'in_review', 'blocked', 'done']);
    await expect(column(page, 'in_review').locator('.kanban-empty')).toHaveText('No tasks');
  });

  test("the scope bar has the board's one progress figure, skipped ones apart (T-323)", async ({
    page,
    tasksServer,
  }) => {
    await openKanban(page, tasksServer, 'kanban');
    const progress = page.locator('#scope-bar .sprint-progress');
    // 24 done of 36 that count (6 + 3 + 2 + 24 + 1); the 2 skipped are apart. No ring of its own on the board
    await expect(progress).toHaveText('24 of 36 done');
    await expect(page.locator('#kanban-completion')).toHaveCount(0);
    await openFilters(page);
    await filterButton(page, 'sprint', 'Phase 2').click();
    await expect(page.locator('#scope-trigger')).toHaveText('Phase 2');
    await filterButton(page, 'sprint', 'Phase 1').click();
    await expect(progress).toHaveText('8 of 20 done');
    await filterButton(page, 'status', 'done').click();
    await expect(page.locator('#scope-filtered')).toHaveText('showing 8, filtered: Status Done');
  });
});

// ATM-788 (IN-6, IN-7): a card's CR link is a link to the review: ⌘-click (Ctrl elsewhere) opens the review in a new
// tab, a right-click in the app offers the review's link menu; a plain click still opens it here. Never the card's task
test.describe('Kanban: a card’s code review link', () => {
  const withReview = () => {
    const data = loadFixture('standard');
    Object.assign(
      data.tasks.find((t) => t.id === 'T-004')!,
      {
        status: 'in_review',
        code_reviews: [{ id: 'r2', ref: 'CR-2' }],
      },
    );
    return data;
  };
  const link = (page: Page) => card(page, 'T-004').locator('.card-review .review-link');
  const modifier = process.platform === 'darwin' ? 'Meta' : 'Control';

  test('⌘-click opens the review in a browser tab of its own; the board stays, no details open', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, withReview(), { tab: 'kanban' });
    const [tab] = await Promise.all([page.context().waitForEvent('page'), link(page).click({ modifiers: [modifier] })]);
    await expect.poll(() => new URL(tab.url()).pathname).toBe(`/projects/${tasksServer.projectId}/reviews/CR-2`);
    await tab.close();
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await expect(page.locator('#detail-overlay')).not.toHaveClass(/open/);
  });

  // Tab-focused: project-focused opens its own project's review in its tab (ATM-892, app.spec)
  test('in the app: ⌘-click opens the review in a tab of its own; right-click, the review’s link menu', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use(withReview());
    tasksServer.link(`/projects/${tasksServer.projectId}/kanban`);
    await page.goto('/');
    await expect(page.locator('#panel-kanban')).toBeVisible();
    // The Open section's tabs: the Projects rows are tabs too (ATM-904)
    const tabs = page.locator('#app-sidebar-open [role="tab"]');
    // A tab's name is its label's (aria-labelledby)
    const named = (n: number) => tabs.nth(n - 1);
    await link(page).click({ modifiers: [modifier] });
    await expect(tabs).toHaveCount(2);
    await expect(named(2)).toHaveAccessibleName(/CR-2/);
    await expect(page.locator('#detail-overlay')).not.toHaveClass(/open/);
    const menu = page.locator('#app-context-menu');
    await link(page).click({ button: 'right' });
    await expect(menu.locator('.app-context-item')).toHaveText([
      'Open',
      'Open in New Tab',
      'Open in New Window',
      'Copy Link',
    ]);
    // The review is open in a tab already: that tab is shown, no second one (ATM-1118)
    await menu.locator('[data-item="open-tab"]').click();
    await expect(tabs).toHaveCount(2);
    await expect(named(2)).toHaveAttribute('aria-selected', 'true');
    await page.locator('#app-sidebar-projects [role="tab"]').first().click();
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await link(page).click({ button: 'right' });
    await menu.locator('[data-item="open"]').click();
    await expect(page).toHaveURL(new RegExp(`/projects/${tasksServer.projectId}/reviews/CR-2$`));
  });
});

test.describe('Kanban: group by sprint', () => {
  const lanes = (page: Page) => page.locator('.kanban-lane');

  test('one swimlane per sprint (here its phases, read as sprints), with progress and aligned columns; remembered', async ({
    page,
    tasksServer,
  }) => {
    await openKanban(page, tasksServer, 'kanban');
    await page.locator('#kanban-group-by-sprint').check();
    await expect(lanes(page)).toHaveCount(3);
    await expect(page.locator('.kanban-lane-header')).toHaveText([
      /Phase 0\s*16\/16 done/,
      /Phase 1\s*8\/15 done/,
      /Phase 2\s*0\/7 done/,
    ]);
    for (const lane of await lanes(page).all()) {
      await expect(lane.locator('.kanban-column-title')).toHaveText([
        'To Do',
        'In Progress',
        'In Review',
        'Blocked',
        'Done',
        'Other',
      ]);
    }
    await expect(
      page.locator('.kanban-lane[data-sprint="Phase 1"] .kanban-column[data-status="todo"] .kanban-card'),
    ).toHaveCount(3);
    // A lane names its sprint, so its cards don't
    await expect(page.locator('.kanban-card-sprint')).toHaveCount(0);

    await page.reload();
    await page.locator('#tab-kanban').click();
    await expect(page.locator('#kanban-group-by-sprint')).toBeChecked();
    await expect(lanes(page)).toHaveCount(3);
  });

  test('a migrated project: the sprints in order, the backlog last; cards name their sprint only when the board shows several', async ({
    page,
    tasksServer,
  }) => {
    // It opens on the active sprint: one sprint, so cards don't name it, and no grouping to offer (T-323)
    await openKanban(page, tasksServer, 'sprints');
    await expect(page.locator('.kanban-card-sprint')).toHaveCount(0);
    await expect(page.locator('#kanban-group-by-sprint')).toHaveCount(0);
    await openFilters(page);
    await filterButton(page, 'sprint', 'all').click();
    await expect(card(page, 'T-002').locator('.kanban-card-sprint')).toHaveText('Ada Lovelace');
    await expect(card(page, 'T-005').locator('.kanban-card-sprint')).toHaveText('Backlog');

    // The Filters popover closed, as it would be before reaching what it lies over
    await closeFilters(page);
    await page.locator('#kanban-group-by-sprint').check();
    expect(await lanes(page).evaluateAll((all) => all.map((lane) => (lane as HTMLElement).dataset.sprint))).toEqual([
      'Foundations',
      'Ada Lovelace',
      ':backlog',
    ]);
    await expect(page.locator('.kanban-lane-header')).toHaveText([
      /Foundations\s*1\/1 done/,
      /Ada Lovelace\s*0\/3 done/,
      /Backlog\s*0\/1 done/,
    ]);
  });

  test('a view saved before sprints keeps its grouping', async ({ page, tasksServer }) => {
    await openKanban(page, tasksServer, 'kanban');
    // The tab's view (ATM-894: the window's session), as an older page wrote it
    await page.evaluate(() => {
      for (const key of Object.keys(sessionStorage).filter((k) => k.startsWith('atm-dashboard:tab-view:'))) {
        const view = JSON.parse(sessionStorage.getItem(key)!);
        sessionStorage.setItem(key, JSON.stringify({ ...view, kanban: { groupByPhase: true } }));
      }
    });
    await page.reload();
    await page.locator('#tab-kanban').click();
    await expect(page.locator('#kanban-group-by-sprint')).toBeChecked();
  });
});
