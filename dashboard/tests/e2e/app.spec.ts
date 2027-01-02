import { fileURLToPath } from 'node:url';
import type { Locator, Page } from '@playwright/test';
import {
  addressOf,
  ALL_FEATURES,
  atmSummaryOf,
  commandKey,
  decide,
  EVERYTHING,
  expect,
  loadFixture,
  openDashboard,
  openSettings,
  openView,
  projectDocument,
  test,
  type TasksServer,
  WINDOW_SHELLS,
} from './helpers';
import { PREFS_KEY } from '../../src/lib/prefs';

test.describe('the dashboard in the atm app', () => {
  test('loads its projects and their tasks through the app’s commands, with no request to a server', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    expect(tasksServer.httpRequests).toEqual([]);
  });

  test('the window takes the page’s title, and follows it to another project (T-511)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    await page.goto('/');
    await expect(page.locator('#dashboard-title')).toHaveText(/^All - /);
    await expect.poll(() => tasksServer.windowTitles.at(-1)).toBe(await page.title());

    await tasksServer.pushLink('/projects/second/list');
    await expect(page.locator('#dashboard-title')).toHaveText(/^Minimal Project - /);
    await expect.poll(() => tasksServer.windowTitles.at(-1)).toContain('Minimal Project');
  });

  test('the menu’s items do what their controls do, and the menu shows what the page shows (T-512)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    await expect.poll(() => tasksServer.menuState?.view).toBe('kanban');

    await expect
      .poll(() => (tasksServer.menuState?.tabs as { tab: string; number: number | null }[] | undefined)?.[0])
      .toEqual({ tab: 'kanban', label: 'Kanban', number: 1 });
    await tasksServer.chooseMenu({ kind: 'view', id: 'list' });
    await expect.poll(() => addressOf(page)).toMatch(/\/list(\?|$)/);
    await expect.poll(() => tasksServer.menuState?.view).toBe('list');

    await tasksServer.chooseMenu({ kind: 'toggle_filters' });
    await expect(page.locator('.filter-panel')).toBeVisible();
    await expect.poll(() => tasksServer.menuState?.filters).toBe(true);
    await page.keyboard.press('Escape');
    await expect.poll(() => tasksServer.menuState?.filters).toBe(false);

    await tasksServer.chooseMenu({ kind: 'about' });
    await expect(page.locator('#settings-about')).toBeVisible();
    await expect.poll(() => addressOf(page)).toMatch(/\/settings\/about$/);
  });

  test('Settings is a page of its own (ATM-964; a sheet before, T-517): from the ⋯ menu and the menu bar’s Settings…, with the badge’s switch', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();

    await page.locator('#settings-btn').click();
    await expect(page.locator('#settings-menu #mode-control')).toBeVisible();
    await page.locator('#settings-open').click();
    await expect(page.locator('#settings-page')).toBeVisible();
    await expect.poll(() => addressOf(page)).toMatch(/\/settings(\/look)?$/);
    await expect(page.locator('#settings-theme')).toBeVisible();
    await page.locator('#settings-mode-dark').click();
    await expect(page.locator('html')).toHaveAttribute('data-mode', 'dark');

    await page.locator('#settings-item-general').click();
    await expect(page.locator('#general-live')).toBeVisible();
    await expect(page.locator('#auto-refresh-check')).toHaveCount(0);
    const badge = page.locator('#needs-you-badge-check');
    await expect(badge).toBeChecked();
    await page.locator('label:has(#needs-you-badge-check)').click();
    await expect(badge).not.toBeChecked();
    expect(await page.evaluate(() => JSON.parse(localStorage.getItem('atm-dashboard') ?? '{}').needsYouBadge)).toBe(
      false,
    );

    await tasksServer.chooseMenu({ kind: 'settings' });
    await expect(page.locator('#settings-page')).toBeVisible();
    await expect(page.locator('#settings-page')).toHaveCount(1);
  });

  test('a card and a document open their own page in the tab; Back returns to the board (ATM-809)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.setDocument(projectDocument('docs/design.md', '# The design\n'));
    tasksServer.use('standard');
    tasksServer.link(`/projects/${tasksServer.projectId}/kanban`);
    await page.goto('/');
    const card = page.locator('#kanban .kanban-card').first();
    const id = (await card.getAttribute('data-id'))!;
    await card.click();
    await expect(page.locator('#task-page')).toBeVisible();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/tasks/${id}$`));
    await expect(page.locator('#detail-overlay')).not.toHaveClass(/open/);
    await tasksServer.chooseMenu({ kind: 'back' });
    await expect(page.locator('#kanban')).toBeVisible();
    await expect(page.locator('#detail-overlay')).not.toHaveClass(/open/);

    await tasksServer.pushLink(`/projects/${tasksServer.projectId}/documents`);
    await page.locator('[data-folder="docs"]').click();
    await page.locator('[data-path="docs/design.md"]').click();
    await expect(page.locator('#doc-page')).toBeVisible();
    await expect.poll(() => addressOf(page)).toMatch(/\/documents\/docs\/design\.md$/);
    await expect(page.locator('#doc-viewer')).toHaveCount(0);
    await tasksServer.chooseMenu({ kind: 'back' });
    await expect(page.locator('#documents-list')).toBeVisible();
    await expect(page.locator('#doc-page, #doc-viewer')).toHaveCount(0);
  });

  test('the web has no layout setting, and its page is the web app’s whatever an earlier version chose', async ({
    page,
    tasksServer,
  }) => {
    await page.addInitScript(() => localStorage.setItem('atm-dashboard', JSON.stringify({ layout: 'tab' })));
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('data-layout', 'project');
    await openSettings(page);
    await expect(page.locator('#settings-theme')).toBeVisible();
    await expect(page.locator('#layout-control')).toHaveCount(0);
  });

  test(
    'the title bar (T-513): on macOS the system’s buttons and menu bar; elsewhere the page draws them',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp();
      tasksServer.use('standard');
      await page.goto('/');
      await expect(page.locator('#app-titlebar-title #dashboard-title')).toHaveText('Standard Project - Tasks');
      await expect(page.locator('#dashboard-title')).toHaveCount(1);
      await expect(page.locator('#app-tab-new, .title-bar-tab')).toHaveCount(0);
      await expect(page.locator('#app-titlebar [role="tab"]')).toHaveCount(0);
      await expect(page.locator('#app-titlebar #project-selector')).toHaveCount(0);
      await expect(page.locator('#reload-btn')).toHaveCount(0);
      await expect(page.locator('#version-chip')).toHaveCount(0);
      await expect(page.locator('#window-buttons')).toHaveCount(0);
      await expect(page.locator('#app-menus')).toHaveCount(0);
      await openView(page, 'list');
      await expect.poll(() => addressOf(page)).toMatch(/\/list(\?|$)/);
      await page.keyboard.press('Control+Shift+Digit1');
      await page.keyboard.press('Meta+Alt+Digit1');
      await expect.poll(() => addressOf(page)).toMatch(/\/list(\?|$)/);
      const strip = (await page.locator('#app-sidebar-top').boundingBox())!;
      const sidebar = (await page.locator('#app-sidebar').boundingBox())!;
      await page.mouse.click(sidebar.x + sidebar.width - 10, strip.y + 10);
      await expect.poll(() => tasksServer.windowCalls).toContain('start_dragging');

      tasksServer.windowShell = WINDOW_SHELLS.linux;
      tasksServer.windowCalls = [];
      await page.reload();
      await expect(page.locator('#window-buttons')).toBeVisible();
      await page.locator('#window-minimize').click();
      await page.locator('#window-close').click();
      expect(tasksServer.windowCalls).toEqual(['minimize', 'close_window']);
      await page.locator('#app-menus').getByRole('menuitem', { name: 'View' }).click();
      await page.getByRole('menuitemcheckbox', { name: /List/ }).click();
      await expect.poll(() => addressOf(page)).toMatch(/\/list(\?|$)/);
      await page.keyboard.press('Control+Alt+Digit1');
      await expect.poll(() => addressOf(page)).toMatch(/\/list(\?|$)/);
      await page.keyboard.press('Control+Shift+Digit1');
      await expect.poll(() => addressOf(page)).toMatch(/\/kanban(\?|$)/);

      tasksServer.windowShell = WINDOW_SHELLS.windows;
      await page.reload();
      await expect(page.locator('#app-menus')).toBeVisible();
      await expect(page.locator('#window-buttons')).toHaveCount(0);
      tasksServer.windowCalls = [];
      const title = (await page.locator('#app-titlebar-title').boundingBox())!;
      await page.mouse.click(title.x + 5, title.y + title.height / 2);
      await page.mouse.dblclick(title.x + 5, title.y + title.height / 2);
      const top = (await page.locator('#app-sidebar-top').boundingBox())!;
      await page.mouse.click(top.x + top.width - 10, top.y + 10);
      expect(tasksServer.windowCalls).toEqual([]);
      await page.locator('#app-menus').getByRole('menuitem', { name: 'View' }).click();
      await page.getByRole('menuitemcheckbox', { name: /List/ }).click();
      await expect.poll(() => addressOf(page)).toMatch(/\/list(\?|$)/);
      await page.keyboard.press('Control+Shift+Digit1');
      await expect.poll(() => addressOf(page)).toMatch(/\/kanban(\?|$)/);
    },
  );

  test('a switch of tab shows the project at once, its name steady; one shown before needs no load (T-525)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Minimal Project');
    tasksServer.use('standard');
    tasksServer.restoredTabs = {
      addresses: [`/projects/${tasksServer.projectId}/kanban`, '/projects/second/kanban'],
      active: 0,
    };
    await page.goto('/');
    const tabs = page.locator('#app-sidebar-open [role="tab"]');
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    await page.evaluate(() => {
      const w = window as unknown as { __labels: string[]; __empty: boolean };
      const open = document.querySelector('#app-sidebar-open')!;
      const labels = () =>
        [...open.querySelectorAll('.app-sidebar-name')].map((t) => (t.textContent ?? '').trim()).join(' | ');
      w.__labels = [labels()];
      w.__empty = false;
      new MutationObserver(() => {
        if (labels() !== w.__labels.at(-1)) w.__labels.push(labels());
        const first = document.querySelector('#dashboard-title')?.textContent?.startsWith('Standard Project - ');
        if (first && !document.querySelector('#kanban .kanban-card')) w.__empty = true;
      }).observe(document.body, { subtree: true, childList: true, characterData: true });
    });
    const seen = () =>
      page.evaluate(() => {
        const w = window as unknown as { __labels: string[]; __empty: boolean };
        return { __labels: w.__labels, __empty: w.__empty };
      });
    const titles = tasksServer.windowTitles.length;

    const asked = tasksServer.projectTaskRequests;
    await tabs.nth(1).click();
    await expect(page.locator('#dashboard-title')).toHaveText(/^Minimal Project - /);
    await expect.poll(() => tasksServer.projectTaskRequests).toBeGreaterThan(asked);
    await expect(page.locator('#kanban')).toContainText('To Do');
    const loads = tasksServer.projectTaskRequests;
    await tabs.nth(0).click();
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    expect((await seen()).__empty).toBe(false);
    await expect.poll(() => tasksServer.projectTaskRequests).toBeGreaterThan(loads);
    expect((await seen()).__labels).toEqual(['Standard Project - Tasks | Minimal Project - Tasks']);
    expect(tasksServer.windowTitles.slice(titles)).not.toContain('Task Dashboard');
  });

  test('tab-focused, a review’s title and decisions are in the title bar: Submit whole, Poke left of it, no Request changes beside it (CR-656)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    const header = {
      id: 'r2',
      reference: 'CR-2',
      number: 2,
      title: 'Trim the names',
      status: 'waiting',
      tasks: [],
      author: 'claude:a',
      reviewers: [],
      created: '2026-11-17T10:00:00Z',
      updated: '2026-11-17T10:00:00Z',
    };
    tasksServer
      .setReviews({ reviews: [{ review: header, branch: null, chains: 0, open: 0, needs_you: true }], you: 'Ana' })
      .setReview('CR-2', {
        review: header,
        summary: '',
        branch: null,
        rounds: [{ number: 1, kind: { kind: 'files' }, files: [], by: 'claude:a', at: '' }],
        chains: [],
        view: { round: 1, against: null, files: [] },
        needs_you: true,
        you: 'Ana',
      });
    await page.goto(`/projects/${tasksServer.projectId}/reviews/CR-2`);
    const bar = page.locator('#app-titlebar');
    const submit = bar.locator('#review-submit');
    await expect(submit).toBeVisible();
    await expect(bar.locator('#dashboard-title')).toHaveCount(0);
    await expect(bar.locator('#review-request-changes, #review-approve')).toHaveCount(0);
    await expect(submit).not.toHaveCSS('border-top-left-radius', '0px');
    const [a, b] = [(await submit.boundingBox())!, (await bar.boundingBox())!];
    expect(a.y).toBeGreaterThanOrEqual(b.y);
    expect(a.y + a.height).toBeLessThanOrEqual(b.y + b.height);
    expect(a.width).toBeGreaterThan(60);
    if (await bar.locator('#review-poke').count()) {
      const l = (await bar.locator('#review-poke').boundingBox())!;
      expect(a.x - (l.x + l.width)).toBeGreaterThanOrEqual(0);
      expect(a.x - (l.x + l.width)).toBeLessThanOrEqual(24);
    }
  });

  test('tab-focused, the Submit form opened from the title bar stays open until it is used @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    const header = {
      id: 'r2',
      reference: 'CR-2',
      number: 2,
      title: 'Trim the names',
      status: 'waiting',
      tasks: [],
      author: 'claude:a',
      reviewers: [],
      created: '2026-11-17T10:00:00Z',
      updated: '2026-11-17T10:00:00Z',
    };
    tasksServer
      .setReviews({ reviews: [{ review: header, branch: null, chains: 0, open: 0, needs_you: true }], you: 'Ana' })
      .setReview('CR-2', {
        review: header,
        summary: '',
        branch: null,
        rounds: [{ number: 1, kind: { kind: 'files' }, files: [], by: 'claude:a', at: '' }],
        chains: [],
        view: { round: 1, against: null, files: [] },
        needs_you: true,
        you: 'Ana',
      });
    await page.goto(`/projects/${tasksServer.projectId}/reviews/CR-2`);
    const bar = page.locator('#app-titlebar');
    await bar.locator('#review-submit').click();
    const form = page.locator('section.review-submit[aria-label="Submit"]');
    await expect(form).toBeVisible();
    await expect(bar.locator('section.review-submit')).toHaveCount(0);
    const drags = () => tasksServer.windowCalls.filter((c) => c === 'start_dragging').length;
    const dragsBefore = drags();
    await form.locator('.review-submit-title').click();
    await expect(form).toBeVisible();
    expect(drags()).toBe(dragsBefore);
    await page.waitForTimeout(300);
    await expect(form).toBeVisible();
    await page.locator('#review-summary-body').fill('Looks good');
    await expect(page.locator('#review-summary-body')).toHaveValue('Looks good');
    await expect(form).toBeVisible();
    tasksServer.setReview('CR-2', {
      review: { ...header, updated: '2026-11-17T11:00:00Z' },
      summary: '',
      branch: null,
      rounds: [{ number: 1, kind: { kind: 'files' }, files: [], by: 'claude:a', at: '' }],
      chains: [],
      view: { round: 1, against: null, files: [] },
      needs_you: true,
      you: 'Ana',
    });
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await page.waitForTimeout(500);
    await expect(form).toBeVisible();
    await expect(page.locator('#review-summary-body')).toHaveValue('Looks good');
    const box = (await form.boundingBox())!;
    const barBox = (await bar.boundingBox())!;
    expect(box.y).toBeGreaterThanOrEqual(barBox.y);
    expect(box.height).toBeGreaterThan(80);
    expect(
      await form.evaluate((el) => {
        const r = el.getBoundingClientRect();
        const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
        return !!hit && el.contains(hit);
      }),
    ).toBe(true);
    const toggleBox = (await bar.locator('#review-submit').boundingBox())!;
    expect(box.y).toBeGreaterThanOrEqual(toggleBox.y + toggleBox.height);
    expect(Math.abs(box.x + box.width - (toggleBox.x + toggleBox.width))).toBeLessThanOrEqual(2);
    await page.mouse.click(box.x - 40, box.y + box.height + 40);
    await expect(form).toHaveCount(0);
  });

  test('a frozen board tab: a card’s review link and a task page open in new tabs, shown; its own controls change it in place @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    const data = loadFixture('standard');
    Object.assign(
      data.tasks.find((t) => t.id === 'T-004')!,
      {
        status: 'in_review',
        code_reviews: [{ id: 'r2', ref: 'CR-2' }],
      },
    );
    tasksServer.use(data);
    const board = `/projects/${tasksServer.projectId}/kanban`;
    tasksServer.restoredTabs = { addresses: [board], active: 0 };
    await page.goto('/');
    await expect(page.locator('#panel-kanban')).toBeVisible();
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    const row = page.locator('.app-sidebar-tab:not(.app-sidebar-row)').first();
    await row.hover();
    await row.locator('.app-sidebar-tab-freeze').click();
    const flake = row.locator('.app-sidebar-tab-freeze');
    await expect(flake).toHaveAttribute('aria-pressed', 'true');
    await page.locator('#app-main').hover();
    await expect(flake).toBeVisible();
    await tasksServer.chooseMenu({ kind: 'view', id: 'list' });
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/projects/${tasksServer.projectId}/list`));
    await tasksServer.chooseMenu({ kind: 'view', id: 'kanban' });
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
    await expect(tabs).toHaveCount(1);
    await page.locator('.kanban-card[data-id="T-004"] .card-review .review-link').click();
    await expect(tabs).toHaveCount(2);
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/projects/${tasksServer.projectId}/reviews/CR-2`));
    await tabs.nth(0).click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await page.locator('#kanban .kanban-card[data-id="T-001"]').click();
    await expect(tabs).toHaveCount(3);
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/tasks/T-001`));
    await tabs.nth(0).click();
    await page.locator('.kanban-card[data-id="T-004"] .card-review .review-link').click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/projects/${tasksServer.projectId}/reviews/CR-2`));
    await expect(tabs).toHaveCount(3);
    await expect(tabs.nth(2)).toHaveAttribute('aria-selected', 'true');
    const panel = page.locator('#progress-panel');
    await tabs.nth(0).click();
    await page.locator('#progress-card').click();
    await panel.locator('.go-to-link[data-go="progress"]').click();
    await expect(tabs).toHaveCount(4);
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/projects/${tasksServer.projectId}/progress`));
    await tabs.nth(0).click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
    await tabs.nth(0).click();
    await tabs.nth(0).click({ button: 'right' });
    await page.locator('#app-context-menu [data-item="unfreeze"]').click();
    const before = await tabs.count();
    await page.keyboard.press('Escape');
    await page.locator('.kanban-card[data-id="T-004"] .card-review .review-link').click();
    await expect.poll(() => addressOf(page)).toMatch(/\/reviews\/CR-2/);
    await expect(tabs).toHaveCount(before);
    await tasksServer.chooseMenu({ kind: 'back' });
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
    await tabs.nth(0).click({ button: 'right' });
    await page.locator('#app-context-menu [data-item="freeze"]').click();
    await page.locator('#progress-card').click();
    await panel.locator('.go-to-link[data-go="active"]').click();
    await expect(page.locator('#kanban .kanban-card')).toHaveCount(1);
    await expect(tabs).toHaveCount(before);
    await expect(tabs.nth(0)).toHaveAttribute('aria-selected', 'true');
    await tasksServer.chooseMenu({ kind: 'view', id: 'project' });
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/projects/${tasksServer.projectId}/project`));
    await expect(tabs).toHaveCount(before + 1);
    const overview = addressOf(page);
    await tabs.nth(1).click({ button: 'right' });
    await page.locator('#app-context-menu [data-item="freeze"]').click();
    await page.locator('#project-statuses .vocab-link').first().click();
    await expect(tabs).toHaveCount(before + 2);
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/projects/${tasksServer.projectId}/list`));
    await tabs.nth(1).click();
    await expect.poll(() => addressOf(page)).toBe(overview);
  });

  test('Frozen tabs off: no snowflake or Freeze, a tab frozen before follows its links in place; a project row still keeps its tabs @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    const data = loadFixture('standard');
    Object.assign(
      data.tasks.find((t) => t.id === 'T-004')!,
      {
        status: 'in_review',
        code_reviews: [{ id: 'r2', ref: 'CR-2' }],
      },
    );
    tasksServer.use(data);
    const id = tasksServer.projectId;
    const board = `/projects/${id}/kanban`;
    tasksServer.restoredTabs = { addresses: [board], active: 0 };
    await page.addInitScript(
      ([key, address]) => {
        const kept = JSON.parse(localStorage.getItem(key) ?? '{}') as Record<string, unknown>;
        localStorage.setItem(key, JSON.stringify({ ...kept, frozenTabs: [address] }));
      },
      [PREFS_KEY, board],
    );
    await tasksServer.customize({ ...EVERYTHING, features: ALL_FEATURES.filter((f) => f.feature !== 'frozen_tabs') });
    await page.goto('/');
    await expect(page.locator('#panel-kanban')).toBeVisible();
    const open = page.locator('#app-sidebar-open [role="tab"]');
    await expect(open).toHaveCount(1);
    const row = page.locator('#app-sidebar-open .app-sidebar-tab').first();
    await row.hover();
    await expect(row.locator('.app-sidebar-tab-pin')).toBeVisible();
    await expect(row.locator('.app-sidebar-tab-freeze')).toHaveCount(0);
    await open.nth(0).click({ button: 'right' });
    const menu = page.locator('#app-context-menu');
    await expect(menu.locator('[data-item="pin"]')).toBeVisible();
    await expect(menu.locator('[data-item="freeze"], [data-item="unfreeze"]')).toHaveCount(0);
    await page.keyboard.press('Escape');
    await page.locator('.kanban-card[data-id="T-004"] .card-review .review-link').click();
    await expect.poll(() => addressOf(page)).toMatch(/\/reviews\/CR-2/);
    await expect(open).toHaveCount(1);
    const projectRow = page.locator(`#app-sidebar-projects .app-sidebar-row[data-row="${id}"]`);
    await projectRow.locator('[role="tab"]').click();
    await page.locator('#tab-list').click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/list`));
    await page.locator('#tab-kanban').click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
    await expect(open).toHaveCount(1);
    await page.locator('#kanban .kanban-card[data-id="T-001"]').click();
    await expect.poll(() => addressOf(page)).toMatch(/\/tasks\/T-001/);
    await expect(open).toHaveCount(2);
    await expect(projectRow).toHaveAttribute('data-address', new RegExp(`^${board}`));
  });

  test('tab-focused, two tabs of one project keep their own filters and search; the Progress popup’s link carries its filter @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    const id = tasksServer.projectId;
    tasksServer.restoredTabs = { addresses: [`/projects/${id}/kanban`, `/projects/${id}/list`], active: 0 };
    await page.goto('/');
    await expect(page.locator('#panel-kanban')).toBeVisible();
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    const chips = page.locator('.filter-chip');
    await page.locator('#task-search').fill('editor');
    await page.locator('#filters-toggle').click();
    await page.locator('.filter-btn[data-filter="type"][data-value="feature"]').click();
    await page.keyboard.press('Escape');
    await expect.poll(() => addressOf(page)).toMatch(/type=feature&q=editor/);
    await tabs.nth(1).click();
    await expect(page.locator('#panel-list')).toBeVisible();
    await expect(chips).toHaveCount(0);
    await expect(page.locator('#task-search')).toHaveValue('');
    await page.locator('#filters-toggle').click();
    await page.locator('.filter-btn[data-filter="type"][data-value="bugfix"]').click();
    await expect(chips).toHaveText(['Type: Bugfix']);
    await tabs.nth(0).click();
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await expect(chips).toHaveText(['Type: Feature']);
    await expect(page.locator('#task-search')).toHaveValue('editor');
    await page.locator('#progress-card').click();
    await page.locator('#progress-panel .go-to-link[data-go="active"]').click({ modifiers: ['ControlOrMeta'] });
    await expect(tabs).toHaveCount(3);
    await tabs.nth(1).click();
    await expect.poll(() => addressOf(page)).toMatch(/\/kanban\?sprint=all&status=in_progress/);
    await expect(chips).toHaveText(['Status: In Progress']);
    await tabs.nth(0).click();
    await expect(chips).toHaveText(['Type: Feature']);
  });

  test('Reopen Closed Tab brings back closed tabs in turn, where they were, with their Back', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    const id = tasksServer.projectId;
    tasksServer.restoredTabs = {
      addresses: [`/projects/${id}/kanban`, `/projects/${id}/list`, '/projects/second/kanban'],
      active: 1,
    };
    await page.goto('/');
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    const titles = () => tabs.evaluateAll((all) => all.map((t) => t.textContent?.replace(/\s+/g, ' ').trim() ?? ''));
    await expect(tabs).toHaveCount(3);
    await tasksServer.chooseMenu({ kind: 'view', id: 'kanban' });
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/kanban`));
    const before = await titles();
    await tasksServer.chooseMenu({ kind: 'close_tab' });
    await expect(tabs).toHaveCount(2);
    await tabs.nth(1).click();
    await tasksServer.chooseMenu({ kind: 'close_tab' });
    await expect(tabs).toHaveCount(1);
    await tasksServer.chooseMenu({ kind: 'reopen_closed_tab' });
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#dashboard-title')).toHaveText(/^Minimal Project - /);
    await tasksServer.chooseMenu({ kind: 'reopen_closed_tab' });
    await expect(tabs).toHaveCount(3);
    expect(await titles()).toEqual(before);
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/kanban`));
    await tasksServer.chooseMenu({ kind: 'back' });
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/list`));
    await tabs.nth(0).click({ button: 'right' });
    await page.locator('#app-context-menu [data-item="close-others"]').click();
    await expect(tabs).toHaveCount(1);
    await tasksServer.chooseMenu({ kind: 'reopen_closed_tab' });
    await tasksServer.chooseMenu({ kind: 'reopen_closed_tab' });
    await expect(tabs).toHaveCount(3);
    await tasksServer.chooseMenu({ kind: 'reopen_closed_tab' });
    await expect(tabs).toHaveCount(3);
  });

  test('the sidebar’s Clear closes every open tab, the pinned kept; Reopen Closed Tab brings them back (ATM-1267)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    const id = tasksServer.projectId;
    tasksServer.restoredTabs = {
      addresses: [`/projects/${id}/kanban`, `/projects/${id}/list`, '/projects/second/kanban'],
      active: 0,
      pinned: 1,
    };
    await page.goto('/');
    const names = (section: 'pinned' | 'open') => page.locator(`#app-sidebar-${section} .app-sidebar-name`);
    await expect(names('pinned')).toHaveCount(1);
    await expect(names('open')).toHaveCount(2);
    await page.locator('#app-sidebar-clear').click();
    await expect(names('open')).toHaveCount(0);
    await expect(names('pinned')).toHaveCount(1);
    await expect(page.locator('#app-sidebar-clear')).toHaveCount(0);
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/kanban`));
    await tasksServer.chooseMenu({ kind: 'reopen_closed_tab' });
    await tasksServer.chooseMenu({ kind: 'reopen_closed_tab' });
    await expect(names('open')).toHaveCount(2);
    await expect(page.locator('#app-sidebar-clear')).toBeVisible();
  });

  test('closing a review opened from the board goes back to the board, not the tab beside it; then to the one used before', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    const data = loadFixture('standard');
    Object.assign(
      data.tasks.find((t) => t.id === 'T-004')!,
      {
        status: 'in_review',
        code_reviews: [{ id: 'r2', ref: 'CR-2' }],
      },
    );
    tasksServer.use(data);
    const id = tasksServer.projectId;
    const board = `/projects/${id}/kanban`;
    tasksServer.restoredTabs = { addresses: [board, `/projects/${id}/list`, `/projects/${id}/timeline`], active: 0 };
    await page.goto('/');
    await expect(page.locator('#panel-kanban')).toBeVisible();
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    await expect(tabs).toHaveCount(3);
    await tabs.nth(0).click({ button: 'right' });
    await page.locator('#app-context-menu [data-item="freeze"]').click();
    await page.locator('.kanban-card[data-id="T-004"] .card-review .review-link').click();
    await expect(tabs).toHaveCount(4);
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/projects/${id}/reviews/CR-2`));
    const review = page.locator('.app-sidebar-tab:not(.app-sidebar-row)').nth(1);
    await review.hover();
    await review.locator('.app-sidebar-tab-close').click();
    await expect(tabs).toHaveCount(3);
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await tabs.nth(2).click();
    await tabs.nth(1).click();
    await tasksServer.chooseMenu({ kind: 'close_tab' });
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/projects/${id}/timeline`));
    await tasksServer.chooseMenu({ kind: 'close_tab' });
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
    await expect(tabs).toHaveCount(1);
  });

  test('every page has the status bar at the window’s bottom, a review’s too @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    const header = {
      id: 'r2',
      reference: 'CR-2',
      number: 2,
      title: 'Trim the names',
      status: 'waiting',
      tasks: [],
      author: 'claude:a',
      reviewers: [],
      created: '2026-11-17T10:00:00Z',
      updated: '2026-11-17T10:00:00Z',
    };
    tasksServer
      .setReviews({ reviews: [{ review: header, branch: null, chains: 0, open: 0, needs_you: true }], you: 'Ana' })
      .setReview('CR-2', {
        review: header,
        summary: '',
        branch: null,
        rounds: [{ number: 1, kind: { kind: 'files' }, files: [], by: 'claude:a', at: '' }],
        chains: [],
        view: { round: 1, against: null, files: [] },
        needs_you: true,
        you: 'Ana',
      });
    const id = tasksServer.projectId;
    for (const address of [
      `/projects/${id}/kanban`,
      `/projects/${id}/tasks/T-001`,
      '/workspaces',
      `/projects/${id}/reviews/CR-2`,
    ]) {
      await page.goto(address);
      const bar = page.locator('#status-bar');
      await expect(bar, address).toBeVisible();
      await expect(bar.locator('#footer-help'), address).toBeVisible();
      const [bottom, height] = await bar.evaluate((el) => [el.getBoundingClientRect().bottom, innerHeight]);
      expect(Math.abs(bottom - height), address).toBeLessThanOrEqual(1);
    }
    await expect(page.locator('#review-page')).toBeVisible();
    expect(await page.evaluate(() => document.scrollingElement!.scrollHeight - innerHeight)).toBeLessThanOrEqual(1);
  });

  test('tab-focused, a draft written on the page is counted on Submit, whose form opens @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    const header = {
      id: 'r2',
      reference: 'CR-2',
      number: 2,
      title: 'Trim the names',
      status: 'waiting',
      tasks: [],
      author: 'claude:a',
      reviewers: [],
      created: '2026-11-17T10:00:00Z',
      updated: '2026-11-17T10:00:00Z',
    };
    const reviewAt = (more: Record<string, unknown>) => ({
      review: header,
      summary: '',
      branch: null,
      rounds: [{ number: 1, kind: { kind: 'files' }, files: [], by: 'claude:a', at: '' }],
      chains: [],
      view: { round: 1, against: null, files: [] },
      needs_you: true,
      you: 'Ana',
      ...more,
    });
    tasksServer
      .setReviews({ reviews: [{ review: header, branch: null, chains: 0, open: 0, needs_you: true }], you: 'Ana' })
      .setReview('CR-2', reviewAt({ drafts: [] }));
    await page.goto(`/projects/${tasksServer.projectId}/reviews/CR-2`);
    const bar = page.locator('#app-titlebar');
    await expect(bar.locator('#review-submit')).toBeVisible();
    await expect(bar.locator('#review-pending')).toHaveCount(0);
    const draft = {
      id: 'd1',
      at: '2026-11-17T10:30:00Z',
      body: 'Later, maybe.',
      kind: 'comment',
      path: null,
      lines: null,
      side: 'new',
      quote: null,
      round: 1,
      placed: null,
      drifted: null,
    };
    tasksServer.setReview(
      'CR-2',
      reviewAt({
        drafts: [draft],
        can: { approve: { ok: false, why: 'CR-2 can’t be approved while comments would be open: your draft' } },
      }),
    );
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    const toggle = bar.locator('#review-submit');
    await expect(toggle.locator('#review-pending')).toHaveText('1');
    await toggle.click();
    const form = page.locator('section.review-submit[aria-label="Submit"]');
    await expect(form).toBeVisible();
    await page.waitForTimeout(300);
    await expect(form).toBeVisible();
    await expect(toggle).toHaveAttribute('aria-expanded', 'true');
    await page.locator('#review-summary-body').fill('Two notes.');
    await form.locator('[data-decision="request_changes"]').click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({
        method: 'submit_review_decision',
        path: 'CR-2',
        body: { decision: { decision: 'request_changes', body: 'Two notes.' } },
      });
  });

  test('a Submit form left open is there again on its tab, Settings opened in a tab of its own meanwhile', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    const header = {
      id: 'r2',
      reference: 'CR-2',
      number: 2,
      title: 'Trim the names',
      status: 'waiting',
      tasks: [],
      author: 'claude:a',
      reviewers: [],
      created: '2026-11-17T10:00:00Z',
      updated: '2026-11-17T10:00:00Z',
    };
    tasksServer
      .setReviews({ reviews: [{ review: header, branch: null, chains: 0, open: 0, needs_you: true }], you: 'Ana' })
      .setReview('CR-2', {
        review: header,
        summary: '',
        branch: null,
        rounds: [{ number: 1, kind: { kind: 'files' }, files: [], by: 'claude:a', at: '' }],
        chains: [],
        view: { round: 1, against: null, files: [] },
        needs_you: true,
        you: 'Ana',
      });
    tasksServer.link(`/projects/${tasksServer.projectId}/reviews/CR-2`);
    await page.goto('/');
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');

    await page.locator('#review-submit').click();
    await page.getByLabel('Summary').fill('Half written');
    await tasksServer.pushLink(`/projects/${tasksServer.projectId}/list`);
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#review-page')).toHaveCount(0);
    await tabs.nth(0).click();
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    await expect(page.getByLabel('Summary')).toHaveValue('Half written');

    await tabs.nth(1).click();
    await expect(page.locator('#review-page')).toHaveCount(0);
    await tasksServer.pushLink(`/projects/${tasksServer.projectId}/reviews/CR-2`);
    await expect(tabs).toHaveCount(2);
    await expect(tabs.nth(0)).toHaveAttribute('aria-selected', 'true');
    await expect(page.getByLabel('Summary')).toHaveValue('Half written');

    await tabs.nth(0).click({ button: 'right' });
    await page.locator('#app-context-menu [data-item="duplicate"]').click();
    await expect(tabs).toHaveCount(3);
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    await expect(page.getByLabel('Summary')).toHaveCount(0);

    await tasksServer.chooseMenu({ kind: 'settings' });
    await expect(tabs).toHaveCount(4);
    await expect(page.locator('#settings-page')).toBeVisible();
    await tabs.nth(0).click();
    await expect(page.locator('#settings-page')).toHaveCount(0);
    await expect(page.getByLabel('Summary')).toHaveValue('Half written');
  });

  async function scrolledReview(page: Page, tasksServer: TasksServer) {
    tasksServer.use('standard');
    await page.addInitScript(() => sessionStorage.setItem('atm-review-sidebars:r2', '[]'));
    const header = {
      id: 'r2',
      reference: 'CR-2',
      number: 2,
      title: 'Many files',
      status: 'waiting',
      tasks: [],
      author: 'claude:a',
      reviewers: [],
      created: '2026-11-17T10:00:00Z',
      updated: '2026-11-17T10:00:00Z',
    };
    const head = ['line 1', 'line 2', 'line 3'];
    const files = Array.from({ length: 40 }, (_, i) => {
      const path = `src/d${i % 4}/f${String(i).padStart(2, '0')}.rs`;
      const added = Array.from({ length: 30 }, (_, n) => `let value_${n} = ${n};`);
      const doc = (lines: string[]) =>
        projectDocument(path, lines.join('\n') + '\n', { kind: 'code', language: 'rust', line_offset: 1 });
      tasksServer.setRevisionDocument(`b${i}`, doc(head)).setRevisionDocument(`a${i}`, doc([...head, ...added]));
      return {
        path,
        old_path: path,
        status: 'modified',
        binary: false,
        patch:
          `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1,3 +1,33 @@\n line 1\n line 2\n line 3\n` +
          added.map((l) => `+${l}`).join('\n') +
          '\n',
        before: `b${i}`,
        after: `a${i}`,
      };
    });
    tasksServer
      .setReviews({ reviews: [{ review: header, branch: null, chains: 0, open: 0, needs_you: true }], you: 'Ana' })
      .setReview('CR-2', {
        review: header,
        summary: '',
        branch: null,
        rounds: [{ number: 1, kind: { kind: 'range' }, files: [], by: 'claude:a', at: '' }],
        chains: Array.from({ length: 30 }, (_, i) => ({
          id: `t${i}`,
          anchor: { round: 1, path: null, side: 'new', lines: null, quote: null },
          comments: [
            {
              id: `c${i}`,
              author: 'Ana',
              at: '2026-11-17T10:00:00Z',
              body: `Point ${i}: ${'a remark long enough to take a few lines in the threads. '.repeat(3)}`,
              resolved: false,
              replies: [],
            },
          ],
          placed: null,
          drifted: null,
        })),
        view: { round: 1, against: null, files },
        needs_you: true,
        you: 'Ana',
      });
    const reviewAddress = `/projects/${tasksServer.projectId}/reviews/CR-2`;
    const panes = {
      tree: page.locator('#review-page .review-files'),
      diffs: page.locator('.review-diffs'),
      threads: page.locator('#review-threads'),
    };
    const shown = async () => {
      await expect(page.locator('.review-file-card')).toHaveCount(40);
      await expect(panes.diffs.locator('.diff-line').first()).toBeVisible();
      await expect(panes.threads.locator('[data-comment="c29"]')).toBeAttached();
    };
    const scrollAll = async () => {
      for (const [name, steps] of [
        ['tree', 3],
        ['diffs', 12],
        ['threads', 4],
      ] as const) {
        const box = await panes[name].boundingBox();
        if (!box) throw new Error(`no ${name}`);
        await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
        for (let i = 0; i < steps; i++) await page.mouse.wheel(0, 300);
      }
    };
    const where = () =>
      page.evaluate(() => {
        const diffs = document.querySelector<HTMLElement>('.review-diffs')!;
        const top = diffs.getBoundingClientRect().top;
        const card = [...diffs.querySelectorAll<HTMLElement>('.review-file-card')].find(
          (c) => c.getBoundingClientRect().bottom > top + 1,
        );
        return {
          diffs: card ? `${card.dataset.file} ${Math.round(card.getBoundingClientRect().top - top)}` : '',
          tree: Math.round(document.querySelector('#review-page .review-files')!.scrollTop),
          threads: Math.round(document.querySelector('#review-threads')!.scrollTop),
        };
      });
    const settledWhere = async () => {
      let last = '';
      await expect
        .poll(async () => {
          const now = JSON.stringify(await where());
          const still = now === last;
          last = now;
          return still;
        })
        .toBe(true);
      return JSON.parse(last) as Awaited<ReturnType<typeof where>>;
    };
    type Where = Awaited<ReturnType<typeof where>>;
    const close = (at: Where, left: Where) => {
      const [file, offset] = at.diffs.split(' ');
      const [leftFile, leftOffset] = left.diffs.split(' ');
      return (
        file === leftFile &&
        Math.abs(Number(offset) - Number(leftOffset)) <= 2 &&
        Math.abs(at.tree - left.tree) <= 2 &&
        Math.abs(at.threads - left.threads) <= 2
      );
    };
    const whereLeft = (left: Where) => async () => {
      const at = await where();
      return close(at, left) ? left : at;
    };
    return { reviewAddress, shown, scrollAll, settledWhere, whereLeft };
  }

  const leftWhereItWas = (left: { diffs: string; tree: number; threads: number }) => {
    expect(left.diffs).not.toMatch(/f00\.rs /);
    expect(left.tree).toBeGreaterThan(0);
    expect(left.threads).toBeGreaterThan(0);
  };

  test('a review scrolled, left for another tab and shown again, is where it was left: its tree, diffs and threads (ATM-1373) @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    const review = await scrolledReview(page, tasksServer);
    tasksServer.link(review.reviewAddress);
    await page.goto('/');
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    await review.shown();
    await review.scrollAll();
    const left = await review.settledWhere();
    leftWhereItWas(left);

    await tasksServer.pushLink(`/projects/${tasksServer.projectId}/list`);
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#review-page')).toHaveCount(0);
    await tabs.nth(0).click();
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    await expect.poll(review.whereLeft(left)).toEqual(left);
  });

  test('on the canvas, a review scrolled, left for another tab and shown again, reads on at the line it was left at (ATM-1492) @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    await page.addInitScript(() => localStorage.setItem('atm-review-layout', JSON.stringify({ canvas: true })));
    const review = await scrolledReview(page, tasksServer);
    tasksServer.link(review.reviewAddress);
    await page.goto('/');
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    const pane = page.locator('.canvas-pane');
    await expect(pane.locator('canvas').first()).toBeVisible();
    const box = (await pane.boundingBox())!;
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    for (let i = 0; i < 12; i++) await page.mouse.wheel(0, 300);
    let left = '';
    await expect
      .poll(async () => {
        const now = (await pane.getAttribute('data-place')) ?? '';
        const still = now === left;
        left = now;
        return still;
      })
      .toBe(true);
    expect(left).not.toMatch(/^src\/d0\/f00\.rs#/);

    await tasksServer.pushLink(`/projects/${tasksServer.projectId}/list`);
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#review-page')).toHaveCount(0);
    await tabs.nth(0).click();
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    await expect(pane).toHaveAttribute('data-place', left);
  });

  test('two tabs on two tasks: an edit typed on one is open with its text when its tab is shown again, and not on the other (ATM-1491)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    const id = tasksServer.projectId;
    tasksServer.link(`/projects/${id}/tasks/T-005`);
    await page.goto('/');
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    await expect(page.locator('#task-page')).toHaveAttribute('data-task', 'T-005');
    await page.locator('#detail-edit').click();
    await page.locator('#edit-name').fill('Typed, not saved');

    await tasksServer.pushLink(`/projects/${id}/tasks/T-001`);
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#task-page')).toHaveAttribute('data-task', 'T-001');
    await expect(page.locator('#task-editor')).toHaveCount(0);
    await tabs.nth(0).click();
    await expect(page.locator('#task-page')).toHaveAttribute('data-task', 'T-005');
    await expect(page.locator('#edit-name')).toHaveValue('Typed, not saved');
  });

  test('a review left for another tab and shown again is as it was left: its threads’ filter, a file hidden, the find bar and its text (ATM-1491)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    const review = await scrolledReview(page, tasksServer);
    tasksServer.link(review.reviewAddress);
    await page.goto('/');
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    await review.shown();
    const filter = page.locator('#review-threads-heading .review-filter');
    await filter.getByRole('button', { name: /^Open/ }).click();
    await page.getByRole('button', { name: 'Hide src/d1/f01.rs' }).click();
    await page.keyboard.press(`${await commandKey(page)}+f`);
    const input = page.locator('#find-input');
    const diffs = await page.locator('.review-diffs').boundingBox();
    await page.mouse.move(diffs!.x + diffs!.width / 2, diffs!.y + diffs!.height / 2);
    await page.mouse.wheel(0, -100000);
    await expect.poll(async () => (await review.settledWhere()).diffs).toMatch(/^src\/d0\/f00\.rs /);
    await expect(page.locator('.review-file-card[data-file="src/d0/f00.rs"] .diff-line').first()).toBeVisible();
    await input.fill('value');
    for (let i = 0; i < 3; i++) await input.press('Enter');
    await expect(page.locator('#find-count')).toHaveText(/^4 of \d+/);
    const atMatch = await review.settledWhere();
    await page.mouse.wheel(0, 300);
    const left = await review.settledWhere();
    expect(left.diffs).not.toBe(atMatch.diffs);

    await tasksServer.pushLink(`/projects/${tasksServer.projectId}/list`);
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#review-page')).toHaveCount(0);
    await tabs.nth(0).click();
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    await expect(filter.getByRole('button', { name: /^Open/ })).toHaveAttribute('aria-pressed', 'true');
    await expect(page.getByRole('button', { name: 'Show src/d1/f01.rs' })).toHaveAttribute('aria-expanded', 'false');
    await expect(input).toHaveValue('value');
    await expect(page.locator('#find-count')).toHaveText(/^4 of \d+/);
    await expect.poll(review.whereLeft(left)).toEqual(left);
    await expect(input).not.toBeFocused();
    await input.press('Enter');
    await expect(page.locator('#find-count')).toHaveText(/^5 of \d+/);
  });

  test('in a browser, a review scrolled, left for the list and opened again, is where it was left (ATM-1373)', async ({
    page,
    tasksServer,
  }) => {
    const review = await scrolledReview(page, tasksServer);
    await page.goto(review.reviewAddress);
    await review.shown();
    await review.scrollAll();
    const left = await review.settledWhere();
    leftWhereItWas(left);

    await page.locator('.review-back').click();
    await expect(page.locator('#review-list')).toBeVisible();
    await expect(page.locator('#review-page')).toHaveCount(0);
    await page.locator('.review-row[data-review="CR-2"] .review-link').click();
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    await expect.poll(review.whereLeft(left)).toEqual(left);
  });

  for (const { decision, from, to } of [
    { decision: 'approve', from: 'waiting', to: 'approved' },
    { decision: 'request_changes', from: 'waiting', to: 'changes_requested' },
    { decision: 'close', from: 'live', to: 'closed' },
  ]) {
    test(`after ${decision.replace('_', ' ')} on a review opened from a card: one Back to the board`, async ({
      page,
      tasksServer,
    }) => {
      await tasksServer.asApp();
      const data = loadFixture('standard');
      Object.assign(
        data.tasks.find((t) => t.id === 'T-004')!,
        {
          status: 'in_review',
          code_reviews: [{ id: 'r2', ref: 'CR-2' }],
        },
      );
      tasksServer.use(data);
      const header = (status: string) => ({
        id: 'r2',
        reference: 'CR-2',
        number: 2,
        title: 'Trim the names',
        status,
        tasks: ['T-004'],
        author: 'claude:a',
        reviewers: [],
        created: '2026-11-17T10:00:00Z',
        updated: '2026-11-17T10:00:00Z',
      });
      const pageOf = (status: string) => ({
        review: header(status),
        summary: '',
        branch: null,
        rounds: [{ number: 1, kind: { kind: 'files' }, files: [], by: 'claude:a', at: '' }],
        chains: [],
        view: { round: 1, against: null, files: [] },
        needs_you: true,
        you: 'Ana',
      });
      tasksServer.setReview('CR-2', pageOf(from));
      tasksServer.link(`/projects/${tasksServer.projectId}/kanban`);
      await page.goto('/');
      await expect(page.locator('#panel-kanban')).toBeVisible();
      await page.locator('.kanban-card[data-id="T-004"] .card-review .review-link').click();
      await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
      await expect(page.locator('#review-turn')).toHaveAttribute('data-status', from);
      tasksServer.setReview('CR-2', pageOf(to));
      const made = tasksServer.reviewChanges.length;
      if (decision === 'approve') await decide(page, 'approve');
      else if (decision === 'request_changes') await decide(page, 'request_changes', 'Not this way.');
      else {
        await page.locator('#review-more').click();
        await page.locator('#review-more-menu [data-more="close"]').click();
        await page.locator('#review-summary-body').fill('Not this way.');
        await page.locator(`[data-decision="${decision}"]`).click();
      }
      await expect.poll(() => tasksServer.reviewChanges.length).toBeGreaterThan(made);
      await expect(page.locator('#review-turn')).toHaveAttribute('data-status', to);
      Object.assign(
        data.tasks.find((t) => t.id === 'T-004')!,
        { review_state: to },
      );
      tasksServer.use(data);
      await tasksServer.pushChange(tasksServer.projectId);
      await tasksServer.pushChange(null);
      await expect
        .poll(() => tasksServer.commands.filter((c) => c.command === 'project_tasks').length)
        .toBeGreaterThan(1);
      await page.locator('#app-back').click();
      await expect(page.locator('#panel-kanban')).toBeVisible();
      expect(addressOf(page).split('?')[0]).toBe(`/projects/${tasksServer.projectId}/kanban`);
    });
  }

  test('a review opens in its tab, labeled by it, under the window’s own title bar', async ({ page, tasksServer }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    const header = {
      id: 'r2',
      reference: 'CR-2',
      number: 2,
      title: 'Trim the names',
      status: 'waiting',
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
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.link(`/projects/${tasksServer.projectId}/reviews`);
    await page.goto('/');
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    await expect(page.locator('#review-list')).toBeVisible();
    await expect(tabs).toHaveCount(1);

    await page.locator('.review-row[data-review="CR-2"] .review-link').click();
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    await expect(tabs).toHaveCount(1);
    await expect(page.locator('.review-back')).toHaveCount(0);
    await page.locator('#app-back').click();
    await expect(page.locator('#review-list')).toBeVisible();

    await page.locator('.review-row[data-review="CR-2"] .review-link').click();
    await expect(page.locator('#app-sidebar-open .app-sidebar-name')).toHaveText(['Standard Project - CR-2']);
    await expect(page.locator('#app-titlebar')).toBeVisible();
    await page.locator('#app-titlebar-end #settings-btn').click();
    await page.locator('#settings-open').click();
    await page.locator('#settings-item-documents').click();
    await page.locator('#doc-size-slider').fill('3');
    await expect(page.locator('html')).toHaveAttribute('data-doc-size', 'large');
    expect(tasksServer.httpRequests).toEqual([]);
  });

  test('tabs are addresses (T-514): a link opens one, a click goes back, × closes, the menu steps', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    tasksServer.link(`/projects/${tasksServer.projectId}/list`);
    await page.goto('/');
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    await expect(tabs).toHaveCount(1);

    await tasksServer.pushLink('/projects/second/list');
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#dashboard-title')).toHaveText(/^Minimal Project - /);
    await expect(page.locator('#app-sidebar-open .app-sidebar-name').nth(0)).toContainText('Standard Project');
    await tabs.nth(0).click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${tasksServer.projectId}/list(\\?|$)`));
    await tasksServer.pushLink('/projects/second/kanban');
    await expect(tabs).toHaveCount(3);

    await tasksServer.chooseMenu({ kind: 'previous_tab' });
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    await tasksServer.chooseMenu({ kind: 'close_tab' });
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#dashboard-title')).toHaveText(/^Minimal Project - /);

    await tabs.nth(0).hover();
    await page.locator('#app-sidebar-open .app-sidebar-tab-close').nth(0).click();
    await expect(tabs).toHaveCount(1);
  });

  test('⌘-click and a middle click on a card or row open a tab in the background; ⇧⌘-click brings it forward', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.link(`/projects/${tasksServer.projectId}/kanban`);
    await page.goto('/');
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    await expect(page.locator('#panel-kanban')).toBeVisible();
    const card = page.locator('.kanban-card[data-id="T-004"] .card-link');
    await card.click({ button: 'middle' });
    await expect(tabs).toHaveCount(2);
    await expect(tabs.nth(0)).toHaveAttribute('aria-selected', 'true');
    const other = page.locator('.kanban-card[data-id="T-003"] .card-link');
    await other.click({ modifiers: ['ControlOrMeta', 'Shift'] });
    await expect(tabs).toHaveCount(3);
    await expect(tabs.nth(1)).toHaveAttribute('aria-selected', 'true');
    await expect.poll(() => addressOf(page)).toContain('T-003');
    await tabs.nth(0).click({ timeout: 5000 });
    await page.locator('#tab-list').click();
    const row = page.locator('.task-card[data-id="T-004"] a.task-name');
    await expect(row).toHaveAttribute('href', /T-004/);
    await row.click({ modifiers: ['ControlOrMeta'] });
    await expect(tabs).toHaveCount(3);
    await expect(tabs.nth(2)).toHaveAttribute('aria-selected', 'true');
    await expect.poll(() => addressOf(page)).toContain('T-004');
    await tabs.nth(0).click({ timeout: 5000 });
    await row.click();
    await expect.poll(() => addressOf(page)).toContain('T-004');
    await expect(tabs).toHaveCount(3);
    await expect(tabs.nth(0)).toHaveAttribute('aria-selected', 'true');
  });

  test('right-click menus: on a card, on selected text, on a tab, elsewhere; each item does what it says; a field keeps the system’s', async ({
    page,
    context,
    tasksServer,
  }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.link(`/projects/${tasksServer.projectId}/kanban`);
    await page.goto('/');
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    const menu = page.locator('#app-context-menu');
    const items = menu.locator('.app-context-item');
    const item = (id: string) => menu.locator(`[data-item="${id}"]`);
    await expect(page.locator('#panel-kanban')).toBeVisible();
    const card = page.locator('.kanban-card[data-id="T-004"]');

    await expect(page).toHaveURL(/[?&]sprint=active(&|$)/);
    await card.click({ button: 'right' });
    await expect(items).toHaveText(['Open', 'Open in New Tab', 'Open in New Window', 'Copy Link']);
    await item('copy-link').click();
    await expect(menu).toBeHidden();
    await expect
      .poll(() => page.evaluate(() => navigator.clipboard.readText()))
      .toBe(`atm://projects/${tasksServer.projectId}/tasks/T-004`);
    await card.click({ button: 'right' });
    await item('open-tab').click();
    await expect(tabs).toHaveCount(2);
    await expect(tabs.nth(0)).toHaveAttribute('aria-selected', 'true');
    await card.click({ button: 'right' });
    await item('open-window').click();
    await expect.poll(() => tasksServer.openedWindows.length).toBe(1);
    expect(tasksServer.openedWindows[0]).toContain('T-004');
    await card.click({ button: 'right' });
    await item('open').click();
    await expect(page.locator('#task-page')).toBeVisible();

    const description = page.locator('#task-page #detail-description');
    await expect(description).toHaveText(/\S/);
    await description.selectText();
    const selected = await page.evaluate(() => getSelection()?.toString() ?? '');
    expect(selected.trim()).not.toBe('');
    await description.click({ button: 'right' });
    await expect(items).toHaveText(['Copy', 'Back', 'Forward', 'Reload']);
    await item('copy').click();
    await expect(menu).toBeHidden();
    await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe(selected);
    await page.keyboard.press('Escape');

    await tabs.nth(0).click({ button: 'right' });
    await expect(items).toHaveText([
      'Pin',
      'Freeze',
      'Duplicate',
      'Move to New Window',
      'Copy Link',
      /^Add to workspace/,
      /^Move to workspace/,
      'Remove from default…',
      'Close',
      'Close Other Tabs',
    ]);
    await item('duplicate').click();
    await expect(tabs).toHaveCount(3);
    await tabs.nth(0).click({ button: 'right' });
    await item('close-others').click();
    await expect(tabs).toHaveCount(1);

    await tasksServer.chooseMenu({ kind: 'back' });
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await page.locator('#tab-list').click();
    await page.locator('#app-titlebar-end').click({ button: 'right' });
    await expect(items).toHaveText(['Back', 'Forward', 'Reload']);
    await expect(item('forward')).toHaveAttribute('data-disabled', '');
    await item('back').click();
    await expect(page.locator('#panel-kanban')).toBeVisible();

    await page.locator('#task-search').click({ button: 'right' });
    await expect(menu).toBeHidden();
  });

  test('Back and Forward walk the active tab’s own history; a switch of tab adds to neither; the page’s own stays put', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.link(`/projects/${tasksServer.projectId}/list`);
    await page.goto('/');
    await expect(page.locator('#panel-list')).toBeVisible();
    const depth = await page.evaluate(() => history.length);
    const at = () => addressOf(page).split('?')[0];
    const base = `/projects/${tasksServer.projectId}`;

    await page.locator('#tab-kanban').click();
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await page.locator('.kanban-card[data-id="T-004"] .card-title, .kanban-card[data-id="T-004"]').first().click();
    await expect(page.locator('#task-page')).toBeVisible();
    expect(await page.evaluate(() => history.length)).toBe(depth);

    await tasksServer.chooseMenu({ kind: 'back' });
    await expect(page.locator('#task-page')).toHaveCount(0);
    await expect.poll(at).toBe(`${base}/kanban`);
    await tasksServer.chooseMenu({ kind: 'back' });
    await expect.poll(at).toBe(`${base}/list`);
    await tasksServer.chooseMenu({ kind: 'back' });
    await expect.poll(at).toBe(`${base}/list`);
    await tasksServer.chooseMenu({ kind: 'forward' });
    await expect.poll(at).toBe(`${base}/kanban`);

    await tasksServer.pushLink('/board');
    await expect(page.locator('#dashboard-title')).toHaveText(/^All - /);
    await tasksServer.chooseMenu({ kind: 'back' });
    await expect(page.locator('#dashboard-title')).toHaveText(/^All - /);
    await page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)').nth(0).click();
    await expect.poll(at).toBe(`${base}/kanban`);
    await tasksServer.chooseMenu({ kind: 'back' });
    await expect.poll(at).toBe(`${base}/list`);
    await page.mouse.move(400, 300);
    await page.evaluate(() => window.dispatchEvent(new MouseEvent('mouseup', { button: 4, bubbles: true })));
    await expect.poll(at).toBe(`${base}/kanban`);
    await page.evaluate(() => window.dispatchEvent(new MouseEvent('mouseup', { button: 3, bubbles: true })));
    await expect.poll(at).toBe(`${base}/list`);
    expect(await page.evaluate(() => history.length)).toBe(depth);
  });

  test('the ‹ › arrows step through the tab’s history, disabled at its ends, follow the tab switched to, and list its entries', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.link(`/projects/${tasksServer.projectId}/list`);
    await page.goto('/');
    await expect(page.locator('#panel-list')).toBeVisible();
    const at = () => addressOf(page).split('?')[0];
    const base = `/projects/${tasksServer.projectId}`;
    const strip = page.locator('#app-sidebar-top');
    const backArrow = strip.locator('#app-back');
    const forwardArrow = strip.locator('#app-forward');
    expect(await strip.locator('button').evaluateAll((all) => all.map((b) => b.id))).toEqual([
      'app-sidebar-toggle',
      'app-back',
      'app-forward',
    ]);
    await strip.locator('#app-sidebar-toggle').click();
    expect(
      await page
        .locator('#app-titlebar')
        .locator('#app-sidebar-toggle, #app-back, #app-forward')
        .evaluateAll((all) => all.map((b) => b.id)),
    ).toEqual(['app-sidebar-toggle', 'app-back', 'app-forward']);
    await page.locator('#app-titlebar #app-sidebar-toggle').click();
    await expect(strip).toBeVisible();
    await expect(backArrow).toBeDisabled();
    await expect(forwardArrow).toBeDisabled();

    await page.locator('#tab-kanban').click();
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await page.locator('#tab-graph').click();
    await expect.poll(at).toBe(`${base}/graph`);
    await expect(backArrow).toBeEnabled();
    await expect(forwardArrow).toBeDisabled();

    await backArrow.click();
    await expect.poll(at).toBe(`${base}/kanban`);
    await expect(forwardArrow).toBeEnabled();
    await backArrow.click();
    await expect.poll(at).toBe(`${base}/list`);
    await expect(backArrow).toBeDisabled();
    await forwardArrow.click();
    await expect.poll(at).toBe(`${base}/kanban`);

    await forwardArrow.click({ button: 'right' });
    const ahead = page.locator('#app-forward-menu .app-history-menu-item');
    await expect(ahead).toHaveText(['Dependencies — Standard Project']);
    await ahead.first().click();
    await expect.poll(at).toBe(`${base}/graph`);
    await backArrow.click({ button: 'right' });
    const behind = page.locator('#app-back-menu .app-history-menu-item');
    await expect(behind).toHaveText(['Kanban — Standard Project', 'Task List — Standard Project']);
    await behind.nth(1).click();
    await expect.poll(at).toBe(`${base}/list`);
    await expect(backArrow).toBeDisabled();
    await expect(forwardArrow).toBeEnabled();

    const box = (await forwardArrow.boundingBox())!;
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.down();
    await expect(page.locator('#app-forward-menu')).toBeVisible();
    await page.mouse.up();
    await expect(page.locator('#app-forward-menu .app-history-menu-item')).toHaveCount(2);
    expect(at()).toBe(`${base}/list`);
    await page.keyboard.press('Escape');

    await tasksServer.pushLink('/board');
    await expect(page.locator('#dashboard-title')).toHaveText(/^All - /);
    await expect(backArrow).toBeDisabled();
    await expect(forwardArrow).toBeDisabled();
    await page.locator('#app-sidebar [role="tab"]:not(#app-sidebar-projects *)').nth(0).click();
    await expect.poll(at).toBe(`${base}/list`);
    await expect(forwardArrow).toBeEnabled();

    await page.locator('#app-sidebar-toggle').click();
    const bar = page.locator('#app-titlebar');
    await expect(bar.locator('#app-back + #app-forward')).toHaveCount(1);
    await expect(bar.locator('#app-sidebar-toggle + .app-history')).toHaveCount(1);
    await bar.locator('#app-forward').click();
    await expect.poll(at).toBe(`${base}/kanban`);
  });

  test(
    'the sidebar (ATM-807): Pinned and Open; a row shows its tab, × closes it, right-click pins it; no strip; its button and menu hide it',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp();
      tasksServer.addProject('second', 'minimal', 'Second Project');
      tasksServer.use('standard');
      await page.goto(`/projects/${tasksServer.projectId}/kanban`);
      const sidebar = page.locator('#app-sidebar');
      const pinned = page.locator('#app-sidebar-pinned [role="tab"]');
      const open = page.locator('#app-sidebar-open [role="tab"]');
      const names = (section: 'pinned' | 'open') => page.locator(`#app-sidebar-${section} .app-sidebar-name`);
      await expect.poll(() => tasksServer.menuState?.sidebar).toBe(true);
      await expect(page.locator('.title-bar-tab')).toHaveCount(0);
      await expect(page.locator('#app-titlebar-title #dashboard-title')).toHaveText('Standard Project - Tasks');
      await expect(page.locator('#app-main .view-tabs')).toBeVisible();
      await expect(page.locator('#in-tab-scope')).toHaveCount(0);
      await expect(names('open')).toHaveText(['Standard Project - Tasks']);
      await expect(open.first()).toHaveAttribute('aria-selected', 'true');
      await expect(page.locator('#app-sidebar-pinned-empty')).toBeVisible();

      await expect(page.locator('#app-sidebar-new')).toHaveCount(0);
      await tasksServer.pushLink('/projects/second/kanban');
      await expect(open).toHaveCount(2);
      await expect(names('open')).toHaveText(['Standard Project - Tasks', 'Minimal Project - Tasks']);
      await expect(open.nth(1)).toHaveAttribute('aria-selected', 'true');
      await open.nth(0).click();
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${tasksServer.projectId}/kanban`));
      await expect(page.locator('#dashboard-title')).toHaveText('Standard Project - Tasks');

      await open.nth(1).click({ button: 'right' });
      await page.locator('#app-context-menu [data-item="pin"]').click();
      await expect(names('pinned')).toHaveText(['Minimal Project - Tasks']);
      await expect(names('open')).toHaveText(['Standard Project - Tasks']);
      await expect(page.locator('#app-sidebar-pinned-empty')).toHaveCount(0);
      await pinned.first().click({ button: 'right' });
      await expect(page.locator('#app-context-menu [data-item="pin"]')).toHaveCount(0);
      await page.locator('#app-context-menu [data-item="unpin"]').click();
      await expect(pinned).toHaveCount(0);
      await expect(names('open')).toHaveText(['Minimal Project - Tasks', 'Standard Project - Tasks']);

      const pinOf = (section: 'pinned' | 'open', at: number) =>
        page.locator(`#app-sidebar-${section} .app-sidebar-tab`).nth(at).locator('.app-sidebar-tab-pin');
      await expect(pinOf('open', 0)).toBeHidden();
      await open.nth(0).hover();
      await expect(pinOf('open', 0)).toBeVisible();
      await pinOf('open', 0).click();
      await expect(names('pinned')).toHaveText(['Minimal Project - Tasks']);
      await expect(page.locator('#dashboard-title')).toHaveText('Standard Project - Tasks');
      await pinned.first().hover();
      await expect(pinOf('pinned', 0)).toHaveAttribute('aria-label', 'Unpin Minimal Project - Tasks');
      await pinOf('pinned', 0).click();
      await expect(pinned).toHaveCount(0);
      await expect(names('open')).toHaveText(['Minimal Project - Tasks', 'Standard Project - Tasks']);

      await open.nth(0).hover();
      await page.locator('#app-sidebar-open .app-sidebar-tab').nth(0).locator('.app-sidebar-tab-close').click();
      await expect(names('open')).toHaveText(['Standard Project - Tasks']);
      await expect(page.locator('#dashboard-title')).toHaveText('Standard Project - Tasks');

      const side = (await sidebar.boundingBox())!;
      expect(side.y).toBe(0);
      expect(Math.round(side.height)).toBe(page.viewportSize()!.height);
      await expect
        .poll(async () => Math.round((await page.locator('#app-titlebar').boundingBox())!.x))
        .toBe(Math.round(side.x + side.width));

      await page.locator('#app-sidebar-toggle').click();
      await expect(sidebar).toHaveCount(0);
      await expect.poll(() => tasksServer.menuState?.sidebar).toBe(false);
      await tasksServer.chooseMenu({ kind: 'toggle_sidebar' });
      await expect(sidebar).toBeVisible();
    },
  );

  test('the tab-focused sidebar’s rows drag within their section and between Pinned and Open (ATM-807) @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.link(`/projects/${tasksServer.projectId}/kanban`);
    await page.goto('/');
    await expect(page.locator('#app-sidebar')).toBeVisible();
    await tasksServer.pushLink(`/projects/${tasksServer.projectId}/list`);
    await tasksServer.pushLink(`/projects/${tasksServer.projectId}/progress`);
    const names = (section: 'pinned' | 'open') => page.locator(`#app-sidebar-${section} .app-sidebar-name`);
    const row = (name: string) => page.locator('.app-sidebar-tab', { hasText: name });
    await expect(names('open')).toHaveText([
      'Standard Project - Tasks',
      'Standard Project - Tasks',
      'Standard Project - Analysis',
    ]);
    await row('Analysis').dragTo(row('Tasks').first());
    await expect(names('open')).toHaveText([
      'Standard Project - Analysis',
      'Standard Project - Tasks',
      'Standard Project - Tasks',
    ]);
    await row('Analysis').dragTo(page.locator('#app-sidebar-pinned'));
    await expect(names('pinned')).toHaveText(['Standard Project - Analysis']);
    await expect(names('open')).toHaveCount(2);
    await row('Analysis').dragTo(page.locator('#app-sidebar-open .app-sidebar-tab').nth(1));
    await expect(names('pinned')).toHaveCount(0);
    await expect(names('open')).toHaveText([
      'Standard Project - Tasks',
      'Standard Project - Analysis',
      'Standard Project - Tasks',
    ]);
  });

  test('Settings ▸ Sidebar: grouped, each project’s tabs under its name, dragged within it only; the stripe off @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const id = tasksServer.projectId;
    tasksServer.link(`/projects/${id}/list`);
    await page.goto('/');
    await expect(page.locator('#app-sidebar')).toBeVisible();
    await tasksServer.pushLink('/projects/second/list');
    await tasksServer.pushLink(`/projects/${id}/progress`);
    await tasksServer.pushLink('/settings/sidebar');
    await page.locator('#sidebar-tabs-open-grouped').click();
    const shown = () =>
      page
        .locator('#app-sidebar-open > .app-sidebar-group, #app-sidebar-open > .app-sidebar-tab')
        .evaluateAll((all) =>
          all.map((el) =>
            el.classList.contains('app-sidebar-group')
              ? `[${(el as HTMLElement).dataset.group}]`
              : el.querySelector('.app-sidebar-name')!.firstChild!.textContent,
          ),
        );
    const first = [`[${id}]`, 'Tasks', 'Analysis', '[second]', 'Tasks', '[]', 'Settings'];
    await expect.poll(shown).toEqual(first);
    const header = (project: string) => page.locator(`#app-sidebar-open .app-sidebar-group[data-group="${project}"]`);
    await expect(header(id)).toHaveText('Standard Project');
    await expect(header('')).toHaveText('Other');
    const tab = (address: string) => page.locator(`#app-sidebar-open .app-sidebar-tab[data-address^="${address}"]`);
    await tab('/projects/second').dragTo(tab(`/projects/${id}/progress`));
    await expect.poll(shown).toEqual(first);
    await tab(`/projects/${id}/progress`).dragTo(tab(`/projects/${id}/list`));
    await expect.poll(shown).toEqual([`[${id}]`, 'Analysis', 'Tasks', '[second]', 'Tasks', '[]', 'Settings']);
    await page.locator('#sidebar-tabs-open-titled').click();
    await expect(page.locator('#app-sidebar-open .app-sidebar-group')).toHaveCount(0);
    await expect(page.locator('#app-sidebar-open .app-sidebar-name').first()).toHaveText('Standard Project - Analysis');
    await expect(page.locator('#app-sidebar-open .app-sidebar-tab-mark')).toHaveCount(3);
    await page.getByText('The project’s color at each tab’s edge').click();
    await expect(page.locator('#app-sidebar-open .app-sidebar-tab-mark')).toHaveCount(0);
  });

  test('grouped, more tabs than the sidebar has room for: every project header keeps its height, Open scrolls (ATM-1148) @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const id = tasksServer.projectId;
    await page.setViewportSize({ width: 1200, height: 500 });
    tasksServer.link(`/projects/${id}/list`);
    await page.goto('/');
    await expect(page.locator('#app-sidebar')).toBeVisible();
    await tasksServer.pushLink('/settings/sidebar');
    await page.locator('#sidebar-tabs-open-grouped').click();
    await tasksServer.pushLink('/projects/second/list');
    for (let i = 1; i <= 10; i++) {
      await tasksServer.pushLink(`/projects/${id}/tasks/T-${String(i).padStart(3, '0')}`);
    }
    await expect(page.locator('#app-sidebar-open .app-sidebar-group')).toHaveCount(3);
    const layout = await page.evaluate(() => {
      const open = document.querySelector('#app-sidebar-open')!;
      const headers = [...open.querySelectorAll<HTMLElement>('.app-sidebar-group')].map((h) => ({
        height: h.getBoundingClientRect().height,
        clipped: h.scrollHeight > h.clientHeight,
      }));
      const tabs = [...open.querySelectorAll<HTMLElement>('.app-sidebar-tab')].map(
        (t) => t.getBoundingClientRect().height,
      );
      return { headers, tabs, scrolls: open.scrollHeight > open.clientHeight };
    });
    expect(layout.scrolls).toBe(true);
    for (const header of layout.headers) {
      expect(header.height).toBeCloseTo(24, 0);
      expect(header.clipped).toBe(false);
    }
    for (const height of layout.tabs) expect(height).toBeCloseTo(layout.tabs[0], 0);
  });

  test('the sidebar’s Projects rows: each project then All Projects; a row keeps its project’s tabs, a page out of them opens a tab; ⌥↓ moves it @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const id = tasksServer.projectId;
    tasksServer.link(`/projects/second/list`);
    await page.goto('/');
    const rows = page.locator('#app-sidebar-projects .app-sidebar-row');
    const homes = () => rows.evaluateAll((all) => all.map((r) => (r as HTMLElement).dataset.row));
    await expect.poll(homes).toEqual([id, 'second', '*']);
    await expect(rows.last()).toHaveClass(/\ball\b/);
    await expect(rows.last().locator('.app-sidebar-name')).toHaveText('All Projects');
    const open = page.locator('#app-sidebar-open [role="tab"]');
    await expect(open).toHaveCount(1);
    await rows.nth(0).locator('[role="tab"]').click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}`));
    await expect(rows.nth(0)).toHaveClass(/current/);
    await page.locator('#tab-list').click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/list`));
    await page.locator('#tab-kanban').click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/kanban`));
    await expect(rows.nth(0)).toHaveClass(/current/);
    await expect(open).toHaveCount(1);
    await page.locator('#kanban .kanban-card').first().click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/tasks/`));
    await expect(open).toHaveCount(2);
    await expect(rows.nth(0)).not.toHaveClass(/current/);
    await expect(rows.nth(0)).toHaveAttribute('data-address', new RegExp(`^/projects/${id}/kanban`));
    const taskPage = addressOf(page);
    await rows.nth(0).locator('[role="tab"]').click();
    await page.locator('#kanban .kanban-card').first().click();
    await expect.poll(() => addressOf(page)).toBe(taskPage);
    await expect(open).toHaveCount(2);
    await rows.nth(0).locator('[role="tab"]').click({ button: 'right' });
    await page.locator('#app-context-menu [data-item="open-tab"]').click();
    await expect(open).toHaveCount(3);
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/kanban`));
    const copy = page.locator('#app-sidebar-open [role="tab"][aria-selected="true"]');
    await expect(copy).toHaveCount(1);
    await copy.click({ button: 'right' });
    await page.locator('#app-context-menu [data-item="close"]').click();
    await expect(open).toHaveCount(2);
    await expect(rows.nth(0).locator('.app-sidebar-tab-close')).toHaveCount(0);
    await rows.nth(0).locator('[role="tab"]').click({ button: 'right' });
    const menu = page.locator('#app-context-menu');
    await expect(menu.locator('[data-item="open-tab"]')).toBeVisible();
    await expect(menu.locator('[data-item="close"], [data-item="pin"], [data-item="freeze"]')).toHaveCount(0);
    await page.keyboard.press('Escape');
    await rows.nth(0).locator('[role="tab"]').focus();
    await page.keyboard.press('Alt+ArrowDown');
    await expect.poll(homes).toEqual(['second', id, '*']);
    expect(tasksServer.workspaceChanges.at(-1)).toMatchObject({
      method: 'move_workspace_project',
      path: `default/${id}`,
      body: { before: null },
    });
    await expect(page.locator('#app-sidebar-projects-moved')).toHaveText(/moved to the end$/);
  });

  test('switching projects in the sidebar: each shows its own tab, top to bottom and back; one not opened yet its first (ATM-1122)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.addProject('third', 'minimal', 'Third Project');
    tasksServer.addProject('fourth', 'minimal', 'Fourth Project');
    const id = tasksServer.projectId;
    await page.goto('/');
    const row = (home: string) =>
      page.locator(`#app-sidebar-projects .app-sidebar-row[data-row="${home}"] [role="tab"]`);
    const shown = page.locator('[id^="tab-"][aria-selected="true"]');
    const show = async (home: string, tab: string) => {
      await row(home).click();
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${home}(/|\\?|$)`));
      await expect(shown).toHaveAttribute('id', `tab-${tab}`);
    };
    const own: Record<string, string> = { [id]: 'list', second: 'inbox', third: 'timeline' };
    for (const home of [id, 'second', 'third']) {
      await show(home, 'kanban');
      await page.locator(`#tab-${own[home]}`).click();
      await expect(shown).toHaveAttribute('id', `tab-${own[home]}`);
    }
    for (const home of [id, 'second', 'third', 'third', 'second', id]) await show(home, own[home]);
    await show('second', 'inbox');
    await show('fourth', 'kanban');
  });

  test('after a restart, each project’s row starts on the tab it was last on, one never opened on its first (ATM-1074)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.addProject('third', 'minimal', 'Third Project');
    const id = tasksServer.projectId;
    const row = (home: string) =>
      page.locator(`#app-sidebar-projects .app-sidebar-row[data-row="${home}"] [role="tab"]`);
    const shown = page.locator('[id^="tab-"][aria-selected="true"]');
    const show = async (home: string, tab: string) => {
      await row(home).click();
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${home}(/|\\?|$)`));
      await expect(shown).toHaveAttribute('id', `tab-${tab}`);
    };
    await page.goto('/');
    await show(id, 'kanban');
    await page.locator('#tab-list').click();
    await show('second', 'kanban');
    await page.locator('#tab-inbox').click();
    await expect(shown).toHaveAttribute('id', 'tab-inbox');
    await page.evaluate(() => sessionStorage.clear());
    await page.goto('/');
    await show('second', 'inbox');
    await show(id, 'list');
    await show('third', 'kanban');
  });

  test('a narrow sidebar keeps its rows whole: titles cut short, × and badges in view; many pinned tabs scroll in half the height (ATM-807)', async ({
    page,
    tasksServer,
  }) => {
    await page.addInitScript((key) => localStorage.setItem(key, JSON.stringify({ sidebarWidth: 180 })), PREFS_KEY);
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.setViewportSize({ width: 1200, height: 600 });
    tasksServer.link(`/projects/${tasksServer.projectId}/kanban`);
    await page.goto('/');
    const sidebar = page.locator('#app-sidebar');
    await expect(sidebar).toBeVisible();
    expect((await sidebar.boundingBox())!.width).toBeLessThanOrEqual(181);
    for (let i = 0; i < 12; i++) await tasksServer.pushLink(`/projects/${tasksServer.projectId}/list`);
    await expect(page.locator('#app-sidebar-open [role="tab"]')).toHaveCount(13);
    const rows = await page.locator('#app-sidebar-open .app-sidebar-tab').evaluateAll((all) =>
      all.map((r) => {
        const row = r.getBoundingClientRect();
        const close = r.querySelector('.app-sidebar-tab-close')!.getBoundingClientRect();
        return row.right <= 181 && close.right <= row.right + 1;
      }),
    );
    expect(rows.every(Boolean)).toBe(true);
    for (let i = 0; i < 12; i++) {
      await page.locator('#app-sidebar-open [role="tab"]').nth(0).click({ button: 'right' });
      await page.keyboard.press('ArrowDown');
      await expect(page.locator('#app-context-menu [data-item="pin"][data-highlighted]')).toHaveCount(1);
      await page.keyboard.press('Enter');
    }
    await expect(page.locator('#app-sidebar-pinned [role="tab"]')).toHaveCount(12);
    const sizes = await page.evaluate(() => {
      const section = document.querySelector('#app-sidebar-pinned')!;
      const open = document.querySelector('#app-sidebar-open')!.getBoundingClientRect();
      return {
        pinned: section.getBoundingClientRect().height,
        scrolls: section.scrollHeight > section.clientHeight,
        openInView: open.top < innerHeight && open.height > 0,
        sidebar: document.querySelector('#app-sidebar')!.getBoundingClientRect().height,
      };
    });
    expect(sizes.pinned).toBeLessThanOrEqual(sizes.sidebar / 2 + 1);
    expect(sizes.scrolls).toBe(true);
    expect(sizes.openInView).toBe(true);
  });

  test('the sidebar is the window’s full height and the title bar only right of it; closed, the bar the whole width (T-535)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto('/');
    const sidebar = page.locator('#app-sidebar');
    const bar = page.locator('#app-titlebar');
    const box = async (l: ReturnType<typeof page.locator>) => (await l.boundingBox())!;
    await expect(sidebar).toBeVisible();
    const side = await box(sidebar);
    expect(side.y).toBe(0);
    const edge = Math.round(side.x + side.width);
    await expect.poll(async () => Math.round((await box(bar)).x)).toBe(edge);
    await expect(page.locator('#app-sidebar-top #app-sidebar-toggle')).toBeVisible();
    await expect(bar.locator('#app-sidebar-toggle')).toHaveCount(0);
    const strip = await box(page.locator('#app-sidebar-top'));
    expect(strip.height).toBe((await box(bar)).height);
    await page.mouse.click(side.x + side.width - 10, strip.y + 10);
    await expect.poll(() => tasksServer.windowCalls).toContain('start_dragging');
    await page.locator('#app-sidebar-toggle').click();
    await expect(sidebar).toHaveCount(0);
    await expect.poll(async () => Math.round((await box(bar)).x)).toBe(0);
    await expect(bar.locator('#app-sidebar-toggle')).toBeVisible();
    await page.locator('#app-sidebar-toggle').click();
    await expect(sidebar).toBeVisible();
    await expect.poll(async () => Math.round((await box(bar)).x)).toBe(edge);
  });

  test('tab-focused, the window never scrolls sideways: the title bar stays at its place, whatever is wider', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    const bar = page.locator('#app-titlebar');
    await expect(bar).toBeVisible();
    const at = (await bar.boundingBox())!.x;
    await page.evaluate(() => {
      const wide = (into: Element) => {
        const el = document.createElement('div');
        el.style.cssText = 'width: 4000px; height: 10px; flex: none';
        into.append(el);
      };
      wide(document.querySelector('#app-main')!);
      wide(document.querySelector('#app-titlebar-page')!);
    });
    const middle = page.viewportSize()!;
    await page.mouse.move(middle.width / 2, middle.height / 2);
    await page.mouse.wheel(600, 0);
    await page.evaluate(() => window.scrollBy(600, 0));
    expect(await page.evaluate(() => document.scrollingElement!.scrollLeft)).toBe(0);
    expect((await bar.boundingBox())!.x).toBe(at);
    const width = await page.evaluate(() => document.querySelector('#app-titlebar')!.scrollWidth);
    expect(width).toBeLessThanOrEqual(middle.width);
  });

  test(
    'tab-focused, a sheet or menu opened leaves the title bar at the window’s top, scrolled or not',
    {
      tag: '@webkit',
    },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp();
      tasksServer.use('standard');
      await page.goto(`/projects/${tasksServer.projectId}/list`);
      const bar = page.locator('#app-titlebar');
      await expect(bar).toBeVisible();
      for (const scrolled of [0, 200]) {
        await page.evaluate((y) => window.scrollTo(0, y), scrolled);
        await page.locator('#app-titlebar-end #settings-btn').click();
        await expect(page.locator('#settings-menu')).toBeVisible();
        expect((await bar.boundingBox())!.y, `scrolled ${scrolled}`).toBe(0);
        await page.keyboard.press('Escape');
        await expect(page.locator('#settings-menu')).toHaveCount(0);
        expect((await bar.boundingBox())!.y).toBe(0);
      }
    },
  );

  test('tab-focused: every tab’s content starts the same room under the title bar', async ({ page, tasksServer }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.setDocument(projectDocument('docs/design.md', '# The design\n'));
    const id = tasksServer.projectId;
    const gap = () =>
      page.evaluate(() => {
        const bar = document.querySelector('#app-titlebar')!.getBoundingClientRect().bottom;
        let top = Infinity;
        for (const el of document.querySelectorAll<HTMLElement>('#app-main *')) {
          const r = el.getBoundingClientRect();
          if (r.width === 0 || r.height === 0) continue;
          const s = getComputedStyle(el);
          if (s.visibility === 'hidden') continue;
          const boxed =
            parseFloat(s.borderTopWidth) > 0 ||
            (s.backgroundColor !== 'rgba(0, 0, 0, 0)' && s.backgroundColor !== 'transparent');
          const text = [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent!.trim());
          if (boxed || text || el.matches('header, img, svg, canvas, input')) top = Math.min(top, r.top);
        }
        return Math.round(top - bar);
      });
    const pages = [
      `/projects/${id}/project`,
      `/projects/${id}/kanban`,
      `/projects/${id}/timeline`,
      `/projects/${id}/reviews`,
      `/projects/${id}/documents`,
      `/projects/${id}/inbox`,
      `/projects/${id}/progress`,
      '/projects',
      '/board',
      '/timeline',
      '/reviews',
      '/progress',
    ];
    const gaps: Record<string, number> = {};
    for (const path of pages) {
      await page.goto(path);
      await expect(page.locator('#app-main')).toBeVisible();
      let last = NaN;
      await expect
        .poll(async () => {
          const now = await gap();
          const same = now === last;
          last = now;
          return same && Number.isFinite(now);
        })
        .toBe(true);
      gaps[path] = last;
    }
    console.log('content under the title bar (px):', JSON.stringify(gaps));
    expect(Object.keys(gaps)).toHaveLength(pages.length);
    const want = gaps[`/projects/${id}/kanban`];
    for (const [path, at] of Object.entries(gaps)) expect(Math.abs(at - want), path).toBeLessThanOrEqual(2);
  });

  test(
    'tab-focused: the Progress and Agents tabs switch their views, a project’s and All projects’',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp();
      tasksServer.use('standard');
      await page.goto(`/projects/${tasksServer.projectId}/progress`);
      await expect(page.locator('#panel-progress')).toBeVisible();
      await page.locator('#tab-agents').click();
      await expect.poll(() => addressOf(page)).toMatch(/\/agents(\?|$)/);
      await expect(page.locator('#tab-agents')).toHaveAttribute('aria-selected', 'true');
      await expect(page.locator('#panel-agents')).toBeVisible();
      await expect(page.locator('#panel-progress')).toBeHidden();
      await page.locator('#tab-progress').click();
      await expect(page.locator('#panel-progress')).toBeVisible();
      await page.goto('/progress');
      await page.locator('#overview-tab-agents').click();
      await expect.poll(() => addressOf(page)).toMatch(/\/agents(\?|$)/);
      await expect(page.locator('#overview-tab-agents')).toHaveAttribute('aria-selected', 'true');
      await expect(page.locator('#overview-agents')).toBeVisible();
    },
  );

  test('tab-focused: the title bar has the tasks’ search and counts on the task views only; a task’s or a document’s page its own title', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.setDocument(projectDocument('docs/design.md', '# The design\n'));
    const id = tasksServer.projectId;
    const bar = page.locator('#app-titlebar');
    await page.goto(`/projects/${id}/kanban`);
    await expect(bar.locator('#filters')).toBeVisible();
    await expect(bar.locator('#subtitle')).toContainText('tasks');
    await expect(page.locator('#app-main #tab-list')).toBeVisible();
    await expect(bar.locator('.view-tab')).toHaveCount(0);
    const key = (await page.locator('#kanban .kanban-card').first().getAttribute('data-id'))!;
    for (const view of ['timeline', 'project']) {
      await page.goto(`/projects/${id}/${view}`);
      await expect(bar.locator('#dashboard-title')).toBeVisible();
      await expect(bar.locator('#filters, #subtitle, #in-tab-trail')).toHaveCount(0);
    }
    await page.goto(`/projects/${id}/progress`);
    await expect(page.locator('#app-main #tab-agents')).toBeVisible();
    await page.goto(`/projects/${id}/tasks/${key}`);
    await expect(bar.locator('#detail-key')).toBeVisible();
    await expect(bar.locator('#dashboard-title, #filters, #subtitle')).toHaveCount(0);
    await expect(page.locator('#task-page .task-page-panel')).toHaveCSS('border-top-width', '0px');
    await page.goto(`/projects/${id}/documents/docs/design.md`);
    await expect(bar.locator('#doc-title')).toContainText('design');
    expect(await bar.locator('#doc-title').evaluate((e) => getComputedStyle(e, '::before').content)).toBe('"Doc: "');
    await expect(bar.locator('#dashboard-title, #filters, #subtitle')).toHaveCount(0);
    await expect(page.locator('#doc-page')).toHaveCSS('border-top-width', '0px');
  });

  test('hidden, the sidebar is a rail of icons beside the page; pointing at it shows the sidebar over the page; Show Sidebar pins it (ATM-771)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.link(`/projects/${tasksServer.projectId}/kanban`);
    await page.goto('/');
    await expect(page.locator('#kanban')).toBeVisible();
    await tasksServer.pushLink(`/projects/${tasksServer.projectId}/reviews`);
    const sidebar = page.locator('#app-sidebar');
    const rail = page.locator('#app-sidebar-rail');
    const bar = page.locator('#app-titlebar');
    const tabs = page.locator('#app-sidebar [role="tab"]:not(#app-sidebar-projects *)');
    const box = async (l: ReturnType<typeof page.locator>) => (await l.boundingBox())!;
    await tabs.nth(0).click();
    await expect(sidebar).toBeVisible();
    await expect(rail).toHaveCount(0);
    await page.locator('#app-sidebar-toggle').click();
    await expect(sidebar).toHaveCount(0);
    await expect(rail).toBeVisible();
    const strip = await box(rail);
    const barBox = await box(bar);
    expect([Math.round(strip.x), Math.round(strip.width), Math.round(strip.y)]).toEqual([0, 44, 0]);
    expect(Math.round(barBox.x)).toBe(0);
    expect(
      await page.evaluate(
        ([x, y]) => !!document.elementFromPoint(x, y)?.closest('#app-titlebar'),
        [22, barBox.height / 2],
      ),
    ).toBe(true);
    const main = await box(page.locator('#app-main'));
    expect(main.x).toBeGreaterThanOrEqual(strip.x + strip.width);
    const icons = rail.locator('.app-sidebar-rail-item:not(.app-sidebar-row)');
    await expect(icons).toHaveCount(2);
    await expect(icons.nth(0)).toHaveAttribute('aria-current', 'page');
    await expect(icons.nth(1)).toHaveAttribute('title', 'Standard Project - Code Reviews');
    await expect(page.locator('#tab-kanban')).toBeVisible();
    await icons.nth(0).hover();
    await expect(sidebar).toBeVisible();
    await expect(sidebar).toHaveClass(/peeking/);
    expect(Math.round((await box(sidebar)).x)).toBe(0);
    expect((await box(page.locator('#app-main'))).x).toBe(main.x);
    await tabs.nth(1).click();
    await expect.poll(() => addressOf(page)).toMatch(/\/reviews(\?|$)/);
    await page.mouse.move(600, 400);
    await expect(sidebar).toHaveCount(0);
    await expect(rail).toBeVisible();
    await icons.nth(0).click();
    await expect.poll(() => addressOf(page)).toMatch(/\/kanban(\?|$)/);
    await page.mouse.move(600, 400);
    await expect(sidebar).toHaveCount(0);
    await page.locator('#app-titlebar #app-sidebar-toggle').click();
    await expect(sidebar).toBeVisible();
    await expect(sidebar).not.toHaveClass(/peeking/);
    await expect(rail).toHaveCount(0);
    await page.mouse.move(600, 400);
    await expect(sidebar).toBeVisible();
  });

  test('showing or hiding the sidebar moves no row up or down; the rail’s rows are the sidebar’s @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    const id = tasksServer.projectId;
    const views = ['kanban', 'list', 'inbox', 'project', 'timeline', 'documents', 'progress', 'reviews', 'graph'];
    const addresses = [...views, ...views].map((v, i) => `/projects/${id}/${v}${i >= views.length ? '?q=x' : ''}`);
    tasksServer.restoredTabs = { addresses, active: 0, pinned: 2 };
    await page.setViewportSize({ width: 1200, height: 640 });
    await page.goto('/');
    await expect(page.locator('#app-sidebar')).toBeVisible();
    const tops = (nav: string) =>
      page.locator(nav).evaluate((el) => {
        const rows = [
          el.querySelectorAll('.app-sidebar-heading')[0],
          ...el.querySelectorAll('.app-sidebar-section.projects .app-sidebar-tab'),
          el.querySelectorAll('.app-sidebar-heading')[1],
          ...el.querySelectorAll('.app-sidebar-section.pinned .app-sidebar-tab'),
          el.querySelectorAll('.app-sidebar-heading')[2],
          ...el.querySelectorAll('.app-sidebar-section:not(.pinned, .projects) .app-sidebar-tab'),
        ];
        return rows.map((r) => Math.round(r!.getBoundingClientRect().top));
      });
    const shown = await tops('#app-sidebar');
    expect(shown).toHaveLength(4 + views.length * 2);
    await page.locator('#app-sidebar-toggle').click();
    const rail = page.locator('#app-sidebar-rail');
    await expect(rail).toBeVisible();
    expect(await tops('#app-sidebar-rail')).toEqual(shown);
    await expect(rail.locator('.app-sidebar-new')).toHaveCount(0);
    await expect(rail.locator('.app-sidebar-heading')).toHaveText(['Projects', 'P', 'O']);
    await expect(rail.locator('.app-sidebar-heading-hidden')).toBeHidden();
    const lettersOffTheRailsMiddle = await rail.evaluate((el) => {
      const box = el.getBoundingClientRect();
      const middle = box.left + box.width / 2;
      return [...el.querySelectorAll('h2.app-sidebar-heading > span')].map((s) => {
        const letter = s.getBoundingClientRect();
        return Math.round(Math.abs(letter.left + letter.width / 2 - middle));
      });
    });
    expect(lettersOffTheRailsMiddle).toHaveLength(2);
    for (const off of lettersOffTheRailsMiddle)
      expect(off, `P and O off the middle: ${lettersOffTheRailsMiddle}`).toBeLessThanOrEqual(1);
    await rail.locator('.app-sidebar-section:not(.pinned, .projects)').evaluate((el) => (el.scrollTop = 120));
    const scrolled = await tops('#app-sidebar-rail');
    const peek = page.locator('#app-sidebar.peeking');
    await expect(async () => {
      await page.mouse.move(600, 300);
      await rail.locator('.app-sidebar-heading').nth(0).hover();
      await expect(peek).toBeVisible({ timeout: 1000 });
    }).toPass();
    expect(await tops('#app-sidebar.peeking')).toEqual(scrolled);
  });

  test('the page draws its text in Inter, the font it carries, not only names it (ATM-1383)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto('/');
    await expect(page.locator('#app-sidebar')).toBeVisible();
    const inter = await page.evaluate(async () => {
      await document.fonts.load('13px Inter', 'Pinned');
      await document.fonts.ready;
      return [...document.fonts].filter((f) => f.family.replaceAll('"', '') === 'Inter').map((f) => f.status);
    });
    expect(inter).toEqual(['loaded']);
    const family = await page
      .locator('#app-sidebar-pinned-heading')
      .evaluate((el) => getComputedStyle(el).fontFamily.split(',')[0].replaceAll('"', '').trim());
    expect(family).toBe('Inter');
  });

  test('headings in Space Grotesk and keys in JetBrains Mono, the fonts it carries, drawn (ATM-1411)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    await expect(page.locator('.kanban-card-id').first()).toBeVisible();
    const loaded = await page.evaluate(async () => {
      await document.fonts.load('16px "Space Grotesk"', 'Kanban');
      await document.fonts.load('12px "JetBrains Mono"', 'T-001');
      await document.fonts.ready;
      return [...document.fonts]
        .filter((f) => ['Space Grotesk', 'JetBrains Mono'].includes(f.family.replaceAll('"', '')))
        .map((f) => [f.family.replaceAll('"', ''), f.status]);
    });
    expect(loaded).toEqual([
      ['Space Grotesk', 'loaded'],
      ['JetBrains Mono', 'loaded'],
    ]);
    const first = (selector: string) =>
      page
        .locator(selector)
        .first()
        .evaluate((el) => getComputedStyle(el).fontFamily.split(',')[0].replaceAll('"', '').trim());
    expect(await first('h1')).toBe('Space Grotesk');
    expect(await first('.kanban-card-id')).toBe('JetBrains Mono');
    expect(await first('#app-sidebar-pinned-heading')).toBe('Inter');
  });

  test('the sidebar takes its colors from the page’s: a custom Background or Text changes it (ATM-1383)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto('/');
    const sidebar = page.locator('#app-sidebar');
    await expect(sidebar).toBeVisible();
    const look = () =>
      sidebar.evaluate((el) => {
        const current = el.querySelector('.app-sidebar-tab.current');
        return [getComputedStyle(el).backgroundColor, current ? getComputedStyle(current).backgroundColor : null];
      });
    const [background, current] = await look();
    await page.evaluate(() => {
      const root = document.documentElement;
      root.style.setProperty('--bg', '#203040');
      root.style.setProperty('--surface', '#304050');
      root.style.setProperty('--text', '#ffeecc');
    });
    const [customBackground, customCurrent] = await look();
    expect(customBackground).not.toBe(background);
    if (current !== null) expect(customCurrent).not.toBe(current);
  });

  for (const theme of ['default', 'sticky-notes']) {
    test(`in the app, the board fits its tab and each column scrolls inside it, without a scrollbar (${theme}) @webkit`, async ({
      page,
      tasksServer,
    }) => {
      await tasksServer.asApp();
      tasksServer.use('kanban');
      for (const [width, height] of [
        [1280, 720],
        [1000, 615],
      ]) {
        await page.setViewportSize({ width, height });
        await page.goto(`/projects/${tasksServer.projectId}/kanban`);
        if (theme !== 'default') await page.evaluate((t) => (document.documentElement.dataset.theme = t), theme);
        const done = page.locator('.kanban-column[data-status="done"]');
        const showAll = done.getByRole('button', { name: /Show all/ });
        if (await showAll.count()) await showAll.click();
        const overflow = (selector: string) =>
          page.locator(selector).evaluate((el) => el.scrollHeight - el.clientHeight);
        await expect.poll(() => overflow('.kanban-board'), { message: `${width} × ${height}` }).toBeLessThanOrEqual(0);
        if (height >= 720) {
          expect(await overflow('#app-main')).toBeLessThanOrEqual(0);
          expect(await page.evaluate(() => document.documentElement.scrollHeight - innerHeight)).toBeLessThanOrEqual(0);
        }
        const cards = done.locator('.kanban-cards');
        expect(await cards.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
        expect(await cards.evaluate((el) => (el as HTMLElement).offsetWidth - el.clientWidth)).toBe(0);
      }
    });
  }

  test('a refused reorder says why in the status bar, not the sidebar; the bar stays one line, a cut part titled whole (ATM-1093) @webkit', async ({
    page,
    tasksServer,
  }) => {
    await page.setViewportSize({ width: 900, height: 700 });
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const why =
      'build-box: the link to the remote was lost while moving the project, so the order is as it was before; try again once the machine is back';
    tasksServer.workspaceRefusal = why;
    await page.goto('/');
    const bar = page.locator('#status-bar');
    await expect(bar).toBeVisible();
    const oneLine = (await bar.boundingBox())!.height;
    await page.locator(`#app-sidebar-projects [data-row="${tasksServer.projectId}"] [role="tab"]`).focus();
    await page.keyboard.press('Alt+ArrowDown');
    const notice = page.locator('#status-bar #workspace-notice');
    await expect(notice).toHaveText(why);
    await expect(page.locator('#app-sidebar [role="alert"]')).toHaveCount(0);
    expect((await bar.boundingBox())!.height).toBe(oneLine);
    await expect(notice).toHaveAttribute('title', why);
    await expect(page.locator('#status-bar .footer-copyright')).toHaveAttribute('title', /© \d{4} Hakan Serce/);
    const links = page.locator('#status-bar .footer-links');
    expect(await links.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
  });

  test('the web’s footer stays one line when narrow: the brand and the copyright cut short, titled whole (ATM-1093)', async ({
    page,
    tasksServer,
  }) => {
    await page.setViewportSize({ width: 560, height: 700 });
    tasksServer.use('standard');
    await page.goto('/');
    const footer = page.locator('#site-footer');
    await expect(footer).toBeVisible();
    const lineHeight = await footer.evaluate((el) => parseFloat(getComputedStyle(el).lineHeight) || 20);
    const box = (await footer.boundingBox())!;
    const padding = await footer.evaluate(
      (el) => parseFloat(getComputedStyle(el).paddingTop) + parseFloat(getComputedStyle(el).paddingBottom),
    );
    expect(box.height).toBeLessThan(padding + lineHeight * 1.6);
    await expect(page.locator('#site-footer .footer-copyright')).toHaveAttribute('title', /© \d{4} Hakan Serce/);
    expect(await page.locator('#site-footer .footer-links').evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(
      true,
    );
  });

  test('the status bar (T-516): up to date, the agents at work, the copyright, the version and the links', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto('/');
    const bar = page.locator('#status-bar');
    await expect(bar.locator('#status-live')).toHaveText('Up to date');
    for (const link of ['#footer-version', '#footer-github', '#footer-help', '#footer-about', '.footer-copyright'])
      await expect(bar.locator(link), link).toBeVisible();
    await expect(page.locator('#site-footer')).toHaveCount(0);
    await bar.locator('#footer-version').click();
    await expect(page.locator('#whats-new-overlay')).toHaveClass(/open/);
    await page.keyboard.press('Escape');
    await bar.locator('#footer-about').click();
    await expect(page.locator('#settings-about')).toBeVisible();
  });

  test('the status bar has the sync line of a project with a sync status (ATM-1215), from the app’s command', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.syncing({
      state: 'offline',
      last_success: null,
      last_failure: { at: new Date().toISOString(), message: 'could not reach the remote' },
      writes: 'empty',
    });
    await page.goto('/');
    const line = page.locator('#status-bar #sync-line');
    await expect(line).toHaveText('Offline');
    await expect(line).toHaveAttribute('title', /could not reach the remote\nNever synced\./);
  });

  test('Connect your agents (T-458): opening it only reads the status; a click connects, saying what it wrote where', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto('/');
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    await tasksServer.chooseMenu({ kind: 'connect_agents' });
    const harness = page.locator('.agents-harness[data-harness="claude"]');
    await expect(harness.locator('.agents-harness-state')).toHaveText('Not connected');
    expect(tasksServer.agentCalls).toEqual(['agents_status']);

    await harness.locator('.agents-connect').click();
    await expect(page.locator('#agents-result li')).toHaveText([
      '/Users/me/.claude/skills/atm-do-task (installed, linked)',
      '/Users/me/.claude/skills/atm-serve (installed, linked)',
    ]);
    await expect(harness.locator('.agents-harness-state')).toHaveText('Connected');
    await expect(harness.locator('.agents-connect')).toHaveText('Connect Claude Code again');
    expect(tasksServer.agentCalls).toEqual(['agents_status', 'connect_agents claude', 'agents_status']);
  });

  test('Connect your agents (T-413): the shared folder names the tools found here, and a tool that lists the skills twice', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto('/');
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    await tasksServer.chooseMenu({ kind: 'connect_agents' });
    const shared = page.locator('.agents-harness[data-harness="agents"]');
    await expect(shared.locator('.agents-harness-tools')).toHaveText('Found here: Codex, Cursor');
    await expect(page.locator('.agents-harness[data-harness="claude"] .agents-harness-tools')).toHaveCount(0);
    await expect(shared.locator('.agents-harness-twice')).toHaveCount(0);

    await shared.locator('.agents-connect').click();
    await expect(shared.locator('.agents-harness-state')).toHaveText('Connected');
    await expect(shared.locator('.agents-harness-twice')).toHaveCount(0);
    await page.locator('.agents-harness[data-harness="claude"] .agents-connect').click();
    await expect(shared.locator('.agents-harness-twice')).toHaveText(
      "Cursor also reads another folder atm is in, so it lists atm's skills twice.",
    );
  });

  test('windows come back with their tabs (T-518): the active one shown, a start link in a new tab; changes are kept', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    const first = `/projects/${tasksServer.projectId}/kanban`;
    tasksServer.restoredTabs = { addresses: [first, '/projects/second/list'], active: 1 };
    tasksServer.link('/board');
    await page.goto('/');
    const open = page.locator('#app-sidebar-open .app-sidebar-tab');
    await expect(open).toHaveCount(3);
    await expect.poll(() => addressOf(page)).toMatch(/^\/board(\?|$)/);
    await expect(open.nth(0)).toContainText('Standard Project');
    await expect(open.nth(1)).toContainText(/(Second|Minimal) Project/);
    await expect
      .poll(() => tasksServer.savedTabs)
      .toEqual({
        addresses: [first, '/projects/second/list', '/board'],
        active: 2,
        pinned: 0,
        open_close_on_quit: true,
        workspace: 'default',
        active_pinned: null,
      });
    await open.nth(0).locator('[role="tab"]').click();
    await expect.poll(() => tasksServer.savedTabs?.active).toBe(0);
  });

  test('tabs come back pinned; the app is told its open tabs close on quit (ATM-808)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    const board = `/projects/${tasksServer.projectId}/kanban`;
    const reviews = `/projects/${tasksServer.projectId}/reviews`;
    tasksServer.pins = { default: [board] };
    tasksServer.restoredTabs = { addresses: [reviews], active: 0, workspace: 'default' };
    await page.goto('/');
    await expect(page.locator('#app-sidebar-pinned .app-sidebar-name')).toHaveText(['Standard Project - Tasks']);
    await expect(page.locator('#app-sidebar-open .app-sidebar-name')).toHaveText(['Standard Project - Code Reviews']);
    await expect.poll(() => tasksServer.savedTabs).toMatchObject({ addresses: [reviews], open_close_on_quit: true });
  });

  test('a workspace switch shows its own tabs and comes back to the first ones as they were; pins are shared', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.workspaces(['work']);
    const board = `/projects/${tasksServer.projectId}/kanban`;
    tasksServer.restoredTabs = { addresses: [board], active: 0, workspace: 'default' };
    await page.goto('/');
    const open = page.locator('#app-sidebar-open .app-sidebar-name');
    await expect(open).toHaveText(['Standard Project - Tasks']);
    await expect(page.locator('#workspace-selector')).toHaveCount(0);
    await page.locator('.sidebar-workspace[data-id="work"]').click();
    await expect.poll(() => addressOf(page)).toMatch(/^\/w\/work\/projects/);
    await expect(open).not.toHaveText(['Standard Project - Tasks']);
    await tasksServer.chooseMenu({ kind: 'workspace', id: 'default' });
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
    await expect(open).toHaveText(['Standard Project - Tasks']);
    await tasksServer.pinsChangedElsewhere('default', [`/projects/${tasksServer.projectId}/reviews`]);
    await expect(page.locator('#app-sidebar-pinned .app-sidebar-name')).toHaveText(['Standard Project - Code Reviews']);
    await expect.poll(() => tasksServer.savedTabs?.addresses.length).toBe(2);
    await expect.poll(() => tasksServer.savedTabs?.workspace).toBe('default');
  });

  test('a workspace switched back to after a restart shows the page it showed, not All Projects', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.workspaces(['work']);
    const graph = `/projects/${tasksServer.projectId}/graph`;
    tasksServer.restoredTabs = { addresses: [graph], active: 0, workspace: 'default' };
    await page.goto('/');
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${graph}`));
    const row = page.locator('#sidebar-workspaces');
    await row.locator('.sidebar-workspace[data-id="work"]').click();
    await expect.poll(() => addressOf(page)).toMatch(/^\/w\/work\/projects/);
    tasksServer.restoredTabs = { addresses: ['/w/work/projects'], active: 0, workspace: 'work' };
    await page.evaluate(() => sessionStorage.clear());
    await page.reload();
    await expect(row.locator('.sidebar-workspace.current')).toHaveAttribute('data-id', 'work');
    await row.locator('.sidebar-workspace[data-id="default"]').click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${graph}`));
  });

  test(
    'tab-focused, the sidebar’s workspace switcher: a click, a sideways swipe, its right-click menu (ATM-843)',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp();
      tasksServer.use('standard');
      tasksServer.workspaces(['work']);
      const board = `/projects/${tasksServer.projectId}/kanban`;
      tasksServer.restoredTabs = { addresses: [board], active: 0, workspace: 'default' };
      await page.goto('/');
      const row = page.locator('#sidebar-workspaces');
      await expect(row.locator('.sidebar-workspace[data-id]')).toHaveCount(2);
      await expect(row.locator('.sidebar-workspace.current')).toHaveAttribute('data-id', 'default');
      await expect(page.locator('#sidebar-workspace-caption')).toContainText('default ·');
      await row.locator('.sidebar-workspace[data-id="work"]').click();
      await expect.poll(() => addressOf(page)).toMatch(/^\/w\/work\/projects/);
      await expect(row.locator('.sidebar-workspace.current')).toHaveAttribute('data-id', 'work');
      await page.locator('#app-sidebar-open').hover();
      await page.mouse.wheel(-120, 0);
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
      await expect(row.locator('.sidebar-workspace.current')).toHaveAttribute('data-id', 'default');
      await row.locator('.sidebar-workspace[data-id="default"]').click({ button: 'right' });
      const menu = page.locator('#app-context-menu');
      await expect(menu.locator('.app-context-item')).toHaveText(['Edit workspace…', 'Move left', 'Move right']);
      await expect(menu.locator('[data-item="left"]')).toHaveAttribute('data-disabled', '');
      const look = (item: ReturnType<typeof menu.locator>) =>
        item.evaluate((el) => [getComputedStyle(el).fontSize, Math.round(el.getBoundingClientRect().height)]);
      const workspaceLook = await look(menu.locator('[data-item="edit"]'));
      await page.keyboard.press('Escape');
      await page.locator('#app-sidebar [role="tab"]:not(#app-sidebar-projects *)').first().click({ button: 'right' });
      await expect(menu.locator('[data-item="close"]')).toBeVisible();
      expect(workspaceLook).toEqual(await look(menu.locator('[data-item="close"]')));
      await page.keyboard.press('Escape');
      await row.locator('.sidebar-workspace[data-id="work"]').click({ button: 'right' });
      await menu.locator('[data-item="delete"]').click();
      await expect.poll(() => addressOf(page)).toMatch(/\/workspaces\?w=work&delete$/);
      await expect(page.locator('#workspace-delete-dialog-panel')).toContainText('Delete work?');
      await page.locator('#sidebar-workspace-new').click();
      await expect.poll(() => addressOf(page)).toMatch(/\/workspaces\?draft$/);
    },
  );

  test(
    'tab-focused, an icon picked on the Workspaces screen shows in the sidebar’s switcher, the other workspaces dimmed',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp();
      tasksServer.use('standard');
      tasksServer.workspaces(['work']);
      tasksServer.workspaceLooks.set('work', { name: 'Work', color: 'blue' });
      tasksServer.restoredTabs = { addresses: ['/workspaces?w=work'], active: 0, workspace: 'default' };
      await page.goto('/');
      await page.locator('#workspace-look-trigger').click();
      const menu = page.locator('#workspace-look-menu');
      await expect(menu.locator('.workspace-icon-choice')).toHaveCount(107);
      const blue = await menu.locator('[data-icon="rocket"]').evaluate((el) => getComputedStyle(el).color);
      await menu.locator('[data-icon="rocket"]').click();
      await expect
        .poll(() => tasksServer.workspaceChanges.at(-1))
        .toMatchObject({
          method: 'edit_workspace',
          path: 'work',
          body: { icon: 'rocket' },
        });
      await page.keyboard.press('Escape');
      const row = page.locator('#sidebar-workspaces');
      const work = row.locator('.sidebar-workspace[data-id="work"] .workspace-mark');
      await expect(work).toHaveAttribute('data-icon', 'rocket');
      await expect(work.locator('svg')).toBeVisible();
      expect(await work.evaluate((el) => getComputedStyle(el).color)).toBe(blue);
      const opacity = (id: string) =>
        row
          .locator(`.sidebar-workspace[data-id="${id}"] .workspace-mark`)
          .evaluate((el) => Number(getComputedStyle(el).opacity));
      await expect.poll(() => opacity('work')).toBeLessThan(0.7);
      expect(await opacity('default')).toBe(1);
      await row.locator('.sidebar-workspace[data-id="work"]').hover();
      await expect.poll(() => opacity('work')).toBe(1);
    },
  );

  test('the ⋯ menu of the workspaces that don’t fit is in the menus’ size, as anything shown over the page is (ATM-1362)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.workspaces(Array.from({ length: 12 }, (_, n) => `space-${n + 1}`));
    await page.goto('/');
    await page.locator('#sidebar-workspace-more').click();
    const menu = page.locator('#sidebar-workspace-more-menu');
    await expect(menu.locator('.workspace-option').first()).toBeVisible();
    const size = (part: Locator) => part.evaluate((el) => getComputedStyle(el).fontSize);
    expect(await size(menu.locator('.workspace-option-name').first())).toBe('12px');
    expect(await size(menu.locator('.workspace-option-count').first())).toBe('11px');
    const beside = await page.evaluate(() => {
      const shown = document.createElement('div');
      shown.textContent = 'shown over the page';
      document.body.append(shown);
      const fontSize = getComputedStyle(shown).fontSize;
      shown.remove();
      return fontSize;
    });
    expect(beside, 'anything put beside the app’s root').toBe('12px');
    expect(await size(page.locator('.app-root')), 'the app’s own text keeps its base').toBe('16px');
  });

  test(
    'a project’s right-click: Add to workspace ▸, Move to ▸, Remove from… (ATM-845)',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp();
      tasksServer.use('standard');
      tasksServer.workspaces(['work']);
      await page.goto('/');
      const row = page.locator(
        `#app-sidebar-projects .app-sidebar-row[data-row="${tasksServer.projectId}"] [role="tab"]`,
      );
      await row.click({ button: 'right' });
      const menu = page.locator('#app-context-menu');
      await expect(menu.locator('.app-context-item')).toHaveText([
        'Open in New Tab',
        'Copy Link',
        /Add to workspace/,
        /Move to workspace/,
        'Remove from default…',
      ]);
      await menu.locator('[data-item="add-to"]').hover();
      const sub = page.locator('[data-menu="add-to"]');
      await expect(sub.locator('.app-context-item')).toHaveText(['work', 'New workspace…']);
      await sub.locator('[data-item="add-work"]').click();
      await expect
        .poll(() => tasksServer.workspaceChanges.map((c) => [c.method, c.path]))
        .toEqual([['add_workspace_project', `work/${tasksServer.projectId}`]]);
      await expect(page.locator('#workspace-notice')).toHaveCount(0);
      await row.click({ button: 'right' });
      await menu.locator('[data-item="remove"]').click();
      await expect.poll(() => addressOf(page)).toBe(`/workspaces?w=default&remove=${tasksServer.projectId}`);
      await expect(
        page.locator(`#workspace-projects li[data-id="${tasksServer.projectId}"] #workspace-remove-panel`),
      ).toBeVisible();
    },
  );

  test('the app starts on its active tab at once: nothing of the root or the hidden tabs loaded or shown first (ATM-776)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    const first = `/projects/${tasksServer.projectId}/kanban`;
    tasksServer.restoredTabs = {
      addresses: [first, '/board', '/projects/second/list', `/projects/${tasksServer.projectId}/reviews`],
      active: 2,
    };
    await page.addInitScript(() => {
      const w = window as unknown as { __shown: string[] };
      w.__shown = [];
      const look = () => {
        const title = document.querySelector('#dashboard-title')?.textContent?.trim() ?? '';
        if (title && title !== w.__shown.at(-1)) w.__shown.push(title);
      };
      new MutationObserver(look).observe(document, { subtree: true, childList: true, characterData: true });
    });
    await page.goto('/');
    await expect(page.locator('#dashboard-title')).toHaveText(/^(Second|Minimal) Project - Tasks/);
    await expect(page.locator('#app-sidebar-open .app-sidebar-tab')).toHaveCount(4);
    await page.waitForTimeout(500);
    const shown = await page.evaluate(() => (window as unknown as { __shown: string[] }).__shown);
    expect(
      shown.every((t) => /^(second|Second Project|Minimal Project) - Tasks/.test(t)),
      shown.join(' | '),
    ).toBe(true);
    const loads = tasksServer.commands.filter((c) =>
      ['project_tasks', 'project_stats', 'claims', 'worktrees', 'project_reviews', 'project_review', 'search'].includes(
        c.command,
      ),
    );
    expect(
      loads.filter((c) => c.project !== 'second'),
      JSON.stringify(tasksServer.commands),
    ).toEqual([]);
    expect(loads.map((c) => c.command).sort()).toEqual(['claims', 'project_stats', 'project_tasks', 'project_tasks']);
    await expect(page.locator('#app-sidebar-open .app-sidebar-tab').nth(0)).toContainText('Standard Project');
    await expect(page.locator('#app-sidebar-open .app-sidebar-tab').nth(3)).toContainText('Standard Project');
  });

  test('the app starts on a review tab at once: no project page is drawn before it, and the list is asked once (ATM-776)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    const header = {
      id: 'r2',
      reference: 'CR-2',
      number: 2,
      title: 'Trim the names',
      status: 'waiting',
      tasks: [],
      author: 'claude:a',
      reviewers: [],
      created: '2026-11-17T10:00:00Z',
      updated: '2026-11-17T10:00:00Z',
    };
    tasksServer
      .setReviews({ reviews: [{ review: header, branch: null, chains: 0, open: 0, needs_you: true }], you: 'Ana' })
      .setReview('CR-2', {
        review: header,
        summary: '',
        branch: null,
        rounds: [{ number: 1, kind: { kind: 'files' }, files: [], by: 'claude:a', at: '' }],
        chains: [],
        view: { round: 1, against: null, files: [] },
        needs_you: true,
        you: 'Ana',
      });
    tasksServer.restoredTabs = {
      addresses: [
        `/projects/${tasksServer.projectId}/kanban`,
        '/board',
        `/projects/${tasksServer.projectId}/reviews/CR-2`,
      ],
      active: 2,
    };
    await page.addInitScript(() => {
      const w = window as unknown as { __drawn: string[] };
      w.__drawn = [];
      const pages = ['#graph-section', '#projects-overview', '#landing', '#review-page'];
      new MutationObserver(() => {
        for (const p of pages) if (document.querySelector(p) && !w.__drawn.includes(p)) w.__drawn.push(p);
      }).observe(document, { subtree: true, childList: true });
    });
    await page.goto('/');
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    await page.waitForTimeout(300);
    expect(await page.evaluate(() => (window as unknown as { __drawn: string[] }).__drawn)).toEqual(['#review-page']);
    expect(tasksServer.commands.filter((c) => c.command === 'list_projects')).toHaveLength(1);
  });

  test('the app’s first start draws nothing until atm has listed the projects: no tab named by an ID, no page guessed (ATM-776)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    tasksServer.restoredTabs = {
      addresses: ['/projects/second/list', `/projects/${tasksServer.projectId}/kanban`],
      active: 1,
    };
    let answer = () => {};
    tasksServer.listProjectsHeld = new Promise<void>((resolve) => (answer = resolve));
    await page.goto('/');
    await expect.poll(() => tasksServer.commands.some((c) => c.command === 'list_projects')).toBe(true);
    await page.waitForTimeout(300);
    await expect(page.locator('#app-titlebar')).toHaveCount(0);
    await expect(page.locator('#app-main')).toHaveCount(0);
    answer();
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await expect(page.locator('#app-sidebar-open .app-sidebar-tab').nth(0)).toContainText(
      /(Second|Minimal) Project - Tasks/,
    );
  });

  test('the app starts from the projects it kept: the right tabs and page at once, its tasks asked before the list (ATM-776)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    const tabs = { addresses: ['/projects/second/list', `/projects/${tasksServer.projectId}/kanban`], active: 1 };
    tasksServer.restoredTabs = tabs;
    await page.goto('/');
    await expect(page.locator('#panel-kanban .kanban-card').first()).toBeVisible();

    tasksServer.restoredTabs = tabs;
    tasksServer.commands = [];
    tasksServer.reloads = [];
    let answer = () => {};
    tasksServer.listProjectsHeld = new Promise<void>((resolve) => (answer = resolve));
    await page.addInitScript(() => {
      const w = window as unknown as { __titles: string[] };
      w.__titles = [];
      new MutationObserver(() => {
        for (const t of document.querySelectorAll('#app-sidebar-open .app-sidebar-tab'))
          if (t.textContent && !w.__titles.includes(t.textContent.trim())) w.__titles.push(t.textContent.trim());
      }).observe(document, { subtree: true, childList: true, characterData: true });
    });
    await page.goto('/');
    await expect(page.locator('#panel-kanban .kanban-card').first()).toBeVisible();
    const tabTitles = page.locator('#app-sidebar-open .app-sidebar-tab');
    await expect(tabTitles.nth(0)).toContainText(/(Second|Minimal) Project - Tasks/);
    await expect(tabTitles.nth(1)).toContainText('Standard Project - Tasks');
    const asked = tasksServer.commands.map((c) => c.command);
    expect(asked.indexOf('project_tasks')).toBeGreaterThanOrEqual(0);
    expect(asked.indexOf('project_tasks')).toBeLessThan(asked.indexOf('list_projects'));
    answer();
    await expect.poll(() => tasksServer.reloads.find((r) => r.command === 'list_projects')?.body).toBe(false);
    const titles = await page.evaluate(() => (window as unknown as { __titles: string[] }).__titles);
    expect(
      titles.filter((t) => /\bsecond - |\bfixture - /.test(t)),
      titles.join(' | '),
    ).toEqual([]);
  });

  test('a switch to a project not shown before shows its board without waiting for the project list (ATM-777)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    tasksServer.restoredTabs = {
      addresses: [`/projects/${tasksServer.projectId}/kanban`, '/projects/second/kanban'],
      active: 0,
    };
    await page.goto('/');
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    let answer = () => {};
    tasksServer.listProjectsHeld = new Promise<void>((resolve) => (answer = resolve));
    await page.locator('#app-sidebar-open .app-sidebar-tab [role="tab"]').nth(1).click();
    await expect(page.locator('#dashboard-title')).toHaveText(/^(Second|Minimal) Project - Tasks/);
    await expect(page.locator('#kanban .kanban-card')).toHaveCount(1);
    await expect.poll(() => tasksServer.commands.filter((c) => c.project === 'second').length).toBeGreaterThan(0);
    answer();
  });

  test('Reload (ATM-584) loads the window again through the app, back at its tabs and the one it showed', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    const list = `/projects/${tasksServer.projectId}/list`;
    tasksServer.restoredTabs = { addresses: ['/board', list, '/projects/second/kanban'], active: 1 };
    const atList = new RegExp(`^${list}(\\?|$)`);
    await page.goto('/');
    await expect(page.locator('#app-sidebar-open .app-sidebar-tab')).toHaveCount(3);
    await expect.poll(() => addressOf(page)).toMatch(atList);
    await expect.poll(() => tasksServer.savedTabs?.active).toBe(1);

    await page.evaluate(() => ((window as unknown as { beforeReload: boolean }).beforeReload = true));
    await tasksServer.chooseMenu({ kind: 'reload' });
    await expect.poll(() => tasksServer.windowCalls).toContain('reload_window');
    await expect
      .poll(() =>
        page.evaluate(() => (window as unknown as { beforeReload?: boolean }).beforeReload ?? false).catch(() => true),
      )
      .toBe(false);
    await page.waitForLoadState('load');
    await expect(page.locator('#app-sidebar-open .app-sidebar-tab')).toHaveCount(3);
    await expect.poll(() => addressOf(page)).toMatch(atList);
    await expect(page.locator('.task-card').first()).toBeVisible();
    await expect(page.locator('#app-sidebar-open .app-sidebar-tab').nth(2)).toContainText(/(Second|Minimal) Project/);
  });

  test('/new shows the first project’s row, in its place; no New Tab anywhere (ATM-961)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.restoredTabs = { addresses: ['/new'], active: 0, workspace: 'default' };
    await page.goto('/');
    const id = tasksServer.projectId;
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}`));
    await expect(page.locator(`#app-sidebar-projects .app-sidebar-row[data-row="${id}"]`)).toHaveClass(/current/);
    await expect(page.locator('#app-sidebar-open [role="tab"]')).toHaveCount(0);
    await expect(page.locator('#app-sidebar-new, #app-tab-new, #new-tab-scopes')).toHaveCount(0);
  });

  test('⌘1 to ⌘8 show the sidebar’s entries in order, rows then tabs; ⌘9 the last; with ⌥ or ⇧ nothing (ATM-961, ATM-1319)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const id = tasksServer.projectId;
    tasksServer.link(`/projects/${id}/kanban`);
    await page.goto('/');
    const row = (home: string) => page.locator(`#app-sidebar-projects .app-sidebar-row[data-row="${home}"]`);
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    await page.keyboard.press('ControlOrMeta+2');
    await expect.poll(() => addressOf(page)).toMatch(/^\/projects\/second/);
    await expect(row('second')).toHaveClass(/current/);
    await page.keyboard.press('ControlOrMeta+3');
    await expect.poll(() => addressOf(page)).toMatch(/^\/projects(\?|$)/);
    await expect(row('*')).toHaveClass(/current/);
    await page.keyboard.press('ControlOrMeta+Shift+1');
    await expect(row('*')).toHaveClass(/current/);
    await page.keyboard.press('ControlOrMeta+1');
    await expect(row(id)).toHaveClass(/current/);

    await page.locator('#kanban .kanban-card').first().click();
    const open = page.locator('#app-sidebar-open [role="tab"]');
    await expect(open).toHaveCount(2);
    await page.keyboard.press('ControlOrMeta+1');
    await expect(row(id)).toHaveClass(/current/);
    await page.keyboard.press('ControlOrMeta+4');
    await expect(open.first()).toHaveAttribute('aria-selected', 'true');
    await page.keyboard.press('ControlOrMeta+5');
    await expect(open.last()).toHaveAttribute('aria-selected', 'true');
    await page.keyboard.press('ControlOrMeta+2');
    await expect(row('second')).toHaveClass(/current/);
    await page.keyboard.press('ControlOrMeta+9');
    await expect(open.last()).toHaveAttribute('aria-selected', 'true');
    await page.keyboard.press('ControlOrMeta+6');
    await expect(open.last()).toHaveAttribute('aria-selected', 'true');
  });

  test('Ctrl held shows each sidebar entry’s number, Ctrl+Shift the tab bar’s; another key or a release hides them (ATM-1321)', async ({
    page,
    tasksServer,
  }) => {
    await page.clock.install();
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.link(`/projects/${tasksServer.projectId}/kanban`);
    await page.goto('/');
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    const entryKeys = page.locator('#app-sidebar .app-sidebar-key');
    const tabKeys = page.locator('.view-tab-key');

    await page.keyboard.down('Control');
    await page.clock.runFor(300);
    await expect(entryKeys).toHaveCount(0);
    await page.clock.runFor(100);
    await expect(entryKeys).toHaveText(['1', '2', '3', '4']);
    await expect(tabKeys).toHaveCount(0);
    await page.keyboard.down('Shift');
    await expect(entryKeys).toHaveCount(0);
    await expect(tabKeys.first()).toHaveText('1');
    await expect(page.locator('#tab-list .view-tab-key')).toHaveText('2');
    await page.keyboard.up('Shift');
    await page.keyboard.up('Control');
    await expect(tabKeys).toHaveCount(0);

    await page.keyboard.down('Control');
    await page.clock.runFor(200);
    await page.keyboard.press('KeyC');
    await page.clock.runFor(400);
    await expect(entryKeys).toHaveCount(0);
    await page.keyboard.up('Control');
    await page.keyboard.down('Alt');
    await page.clock.runFor(400);
    await expect(entryKeys).toHaveCount(0);
    await page.keyboard.up('Alt');
  });

  for (const reducedMotion of ['reduce', 'no-preference'] as const) {
    test.describe(`reduced motion: ${reducedMotion}`, () => {
      test.use({ reducedMotion });

      test('Close Tab on a project’s row keeps it and shows its number, blinking unless motion is reduced (ATM-1323)', async ({
        page,
        tasksServer,
      }) => {
        await page.clock.install();
        await tasksServer.asApp();
        tasksServer.use('standard');
        const id = tasksServer.projectId;
        tasksServer.link(`/projects/${id}/kanban`);
        await page.goto('/');
        const row = page.locator(`#app-sidebar-projects .app-sidebar-row[data-row="${id}"]`);
        await row.locator('.app-sidebar-tab-select').click();
        await expect(row).toHaveClass(/current/);
        await tasksServer.chooseMenu({ kind: 'close_tab' });
        const key = row.locator('.app-sidebar-key.blink');
        await expect(key).toHaveText('1');
        const animation = await key.evaluate((el) => getComputedStyle(el).animationName);
        if (reducedMotion === 'reduce') expect(animation).toBe('none');
        else expect(animation).toMatch(/app-sidebar-key-blink/);
        await expect(row).toHaveClass(/current/);
        await page.clock.runFor(800);
        await expect(row.locator('.app-sidebar-key')).toHaveCount(0);
      });
    });
  }

  test('? lists the keys: the app’s own, then the menus’ as the app has them; not while typing in a box (ATM-1322)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto('/');
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    const list = page.locator('#keys-panel');
    await page.keyboard.press('Shift+Slash');
    await expect(list).toBeVisible();
    const rows = list.locator('#keys-app tr');
    await expect(rows.first()).toContainText('Ctrl+1 to Ctrl+8');
    await expect(list.getByRole('row', { name: /Reload/ })).toContainText('Ctrl+R');
    await expect(rows.last()).toContainText('This list');
    await expect(list.locator('#keys-page')).toHaveCount(0);
    await page.keyboard.press('Escape');
    await expect(list).toBeHidden();
    await page.locator('#task-search').click();
    await page.keyboard.press('Shift+Slash');
    await expect(page.locator('#task-search')).toHaveValue('?');
    await expect(list).toBeHidden();
  });

  test('in a browser, ? lists the keys the browser leaves the page (ATM-1322)', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard');
    await page.keyboard.press('Shift+Slash');
    await expect(page.locator('#keys-app tr')).toHaveCount(4);
    await expect(page.locator('#keys-panel h4')).toHaveText(['On every page']);
  });

  test('in a browser, Ctrl+Shift held shows the tab bar’s numbers and Ctrl+Shift and a number selects a tab; Ctrl held shows nothing (ATM-1321)', async ({
    page,
    tasksServer,
  }) => {
    await page.clock.install();
    await openDashboard(page, tasksServer, 'standard');
    await page.keyboard.down('Control');
    await page.clock.runFor(400);
    await expect(page.locator('.app-sidebar-key')).toHaveCount(0);
    await page.keyboard.down('Shift');
    await page.clock.runFor(400);
    await expect(page.locator('#tab-kanban .view-tab-key')).toHaveText('1');
    await expect(page.locator('#tab-graph .view-tab-key')).toHaveText('3');
    await page.keyboard.press('Digit3');
    await expect.poll(() => addressOf(page)).toMatch(/\/graph(\?|$)/);
    await page.keyboard.up('Shift');
    await page.keyboard.up('Control');
    await expect(page.locator('.view-tab-key')).toHaveCount(0);
  });

  test('a window’s tabs from before the update: a project’s home tab is its row now; the rest stay open; once (ATM-961)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ upgraded: false });
    tasksServer.use('standard');
    const id = tasksServer.projectId;
    tasksServer.restoredTabs = { addresses: [`/projects/${id}/kanban`, `/projects/${id}/tasks/T-004`], active: 0 };
    await page.goto('/');
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    await expect(page.locator(`#app-sidebar-projects .app-sidebar-row[data-row="${id}"]`)).toHaveClass(/current/);
    await expect(page.locator('#app-sidebar-open .app-sidebar-name')).toHaveCount(1);
    await expect(page.locator('#app-sidebar-open .app-sidebar-name')).toContainText('T-004');
    await expect
      .poll(() => page.evaluate((key) => JSON.parse(localStorage.getItem(key) ?? '{}').rowsUpgraded, PREFS_KEY))
      .toEqual(['default']);
  });

  test('Try minimal: offered once to an earlier version’s user; tried, then switched back to everything (ATM-961)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.customizationKept = false;
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    const offer = page.locator('#try-minimal');
    await expect(offer).toBeVisible();
    await expect(offer.locator('.try-minimal-preview')).toHaveCount(2);
    await expect.poll(() => tasksServer.customizationKept).toBe(true);
    const views = page.locator('#app-main .view-tabs .view-tab');
    const everything = await views.count();
    await page.locator('#try-minimal-yes').click();
    await expect(page.locator('#try-minimal-tried')).toBeVisible();
    await expect.poll(() => views.count()).toBeLessThan(everything);
    await page.locator('#try-minimal-back').click();
    await expect(page.locator('#try-minimal-tried')).toHaveCount(0);
    await expect(views).toHaveCount(everything);
    await page.reload();
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    await expect(offer).toHaveCount(0);
  });

  test('what needs you (T-518, T-520): the page tells the app its workspace; the badge and notifications, off in Settings', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    const every = { review: true, code_reviews: true, blocked: true, together: true, active_sprint_only: true };
    await expect
      .poll(() => tasksServer.needsYouCalls.at(-1))
      .toEqual({ workspace: 'default', choice: every, badge: true, notify: true });
    await tasksServer.chooseMenu({ kind: 'settings' });
    await page.locator('#settings-item-general').click();
    await page.locator('label:has(#needs-you-badge-check)').click();
    await expect
      .poll(() => tasksServer.needsYouCalls.at(-1))
      .toEqual({ workspace: 'default', choice: every, badge: false, notify: true });
    await page.locator('label:has(#needs-you-notify-check)').click();
    await expect
      .poll(() => tasksServer.needsYouCalls.at(-1))
      .toEqual({ workspace: 'default', choice: every, badge: false, notify: false });
    await page.locator('label:has(#notify-kind-blocked)').click();
    await page.locator('#notify-scope-all').click();
    await expect
      .poll(() => tasksServer.needsYouCalls.at(-1))
      .toEqual({
        workspace: 'default',
        choice: { ...every, blocked: false, active_sprint_only: false },
        badge: false,
        notify: false,
      });
  });

  test('what needs you, as Settings counts it (ATM-1094): on the title bar and a project’s row, of the active sprint or every one', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    const data = {
      meta: { project: 'Counted', sprints: [{ id: 'Now', state: 'active' }, { id: 'Later' }] },
      tasks: [
        { id: 'T-1', name: 'Reviewed', type: 'feature', status: 'in_review', sprint: 'Now' },
        { id: 'T-2', name: 'Asked', type: 'feature', status: 'blocked', waiting_on: 'user', sprint: 'Later' },
        { id: 'T-3', name: 'Together', type: 'feature', status: 'todo', with: 'user', sprint: 'Later' },
      ],
    };
    tasksServer.use(data).withOwnSummary(atmSummaryOf(data));
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    const titleCount = page.locator('#app-titlebar-count');
    const rowCount = page.locator(`#app-sidebar-projects [data-row="${tasksServer.projectId}"] .app-sidebar-badge`);
    await expect(titleCount).toHaveText('1');
    await expect(rowCount).toHaveAttribute('title', '1 waiting for you');
    await expect.poll(() => page.title()).toMatch(/^\(1\) /);

    await tasksServer.chooseMenu({ kind: 'settings' });
    await page.locator('#settings-item-general').click();
    await page.locator('#notify-scope-all').click();
    await expect(titleCount).toHaveText('3');
    await expect(rowCount).toHaveAttribute('title', '3 waiting for you');
    await page.locator('#notify-scope-active').click();
    await page.locator('label:has(#notify-kind-review)').click();
    await expect(titleCount).toHaveCount(0);
    await expect(rowCount).toHaveCount(0);
    await expect.poll(() => page.title()).not.toMatch(/^\(/);
    await page.locator('#notify-scope-all').click();
    await expect(titleCount).toHaveText('2');
    await expect(rowCount).toHaveAttribute('title', '2 waiting for you');
    await page.locator('label:has(#needs-you-title-check)').click();
    await expect(titleCount).toHaveCount(0);
    await expect(rowCount).toHaveAttribute('title', '2 waiting for you');
    await page.locator('label:has(#needs-you-tab-check)').click();
    await expect(rowCount).toHaveCount(0);
    await page.reload();
    await expect(page.locator('#settings-page')).toBeVisible();
    await expect(page.locator('#notify-scope-all')).toHaveAttribute('aria-checked', 'true');
    await expect(page.locator('#notify-kind-review')).not.toBeChecked();
    await expect(page.locator('#needs-you-title-check')).not.toBeChecked();
    await expect(page.locator('#needs-you-tab-check')).not.toBeChecked();
  });

  test('deep links (T-459): the one the app was started with opens its page; a later one too; anything else is ignored', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    tasksServer.link('/projects/second/list');
    await page.goto('/');
    await expect(page.locator('#dashboard-title')).toHaveText(/^Minimal Project - /);
    await expect.poll(() => addressOf(page)).toMatch(/^\/projects\/second\/list(\?|$)/);

    await tasksServer.pushLink(`/projects/${tasksServer.projectId}/kanban`);
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    await tasksServer.pushLink('/api/projects');
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${tasksServer.projectId}/kanban(\\?|$)`));
    expect(tasksServer.httpRequests).toEqual([]);
  });

  test('it reacts to the app’s changes instead of polling (T-506): no refresh settings, a change reloads the board', async ({
    page,
    tasksServer,
  }) => {
    await page.clock.install();
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const data = loadFixture('standard');
    const task = data.tasks[0] as { id: string; name: string };
    tasksServer.use(data);
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    const card = page.locator(`#kanban .kanban-card[data-id="${task.id}"]`);
    await expect(card).toContainText(task.name);

    await expect(page.locator('#reload-btn .refresh-state')).toHaveCount(0);
    await page.locator('#settings-btn').click();
    await expect(page.locator('#settings-menu')).toBeVisible();
    await expect(page.locator('#last-loaded')).toHaveCount(0);
    await page.keyboard.press('Escape');

    await expect
      .poll(() => [...tasksServer.subscriptions.values()].map((s) => `${s.workspace}/${s.project}`).sort())
      .toEqual([`default/${tasksServer.projectId}`, 'default/null']);

    tasksServer.use({ ...data, tasks: [{ ...task, name: 'Renamed by an agent' }, ...data.tasks.slice(1)] });
    await page.clock.runFor(30_000);
    await expect(card).toContainText(task.name);
    await tasksServer.pushChange(tasksServer.projectId);
    await expect(card).toContainText('Renamed by an agent');

    tasksServer.use({ ...data, tasks: [{ ...task, name: 'Renamed while away' }, ...data.tasks.slice(1)] });
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect(card).toContainText('Renamed while away');

    await tasksServer.pushLink('/projects/second/kanban');
    await expect(page.locator('#dashboard-title')).toHaveText(/^Minimal Project - /);
    await expect
      .poll(() => [...tasksServer.subscriptions.values()].map((s) => `${s.workspace}/${s.project}`).sort())
      .toEqual(['default/null', 'default/second']);
    expect(tasksServer.httpRequests).toEqual([]);
  });

  test('a reload with nothing new carries no body; a change carries the new answer (ATM-768)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    const data = loadFixture('standard');
    const task = data.tasks[0] as { id: string; name: string };
    tasksServer.use(data);
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    const card = page.locator(`#kanban .kanban-card[data-id="${task.id}"]`);
    await expect(card).toContainText(task.name);
    await expect.poll(() => tasksServer.subscriptions.size).toBeGreaterThan(0);
    const tasksLoads = () => tasksServer.reloads.filter((r) => r.command === 'project_tasks');
    expect(tasksLoads()[0]).toEqual({ command: 'project_tasks', body: true });

    const before = tasksServer.reloads.length;
    await tasksServer.pushChange(tasksServer.projectId);
    await expect.poll(() => tasksServer.reloads.slice(before).some((r) => r.command === 'project_tasks')).toBe(true);
    expect(tasksServer.reloads.slice(before).filter((r) => r.body && r.command !== 'claims')).toEqual([]);
    await expect(card).toContainText(task.name);

    tasksServer.use({ ...data, tasks: [{ ...task, name: 'Renamed by an agent' }, ...data.tasks.slice(1)] });
    const changed = tasksServer.reloads.length;
    await tasksServer.pushChange(tasksServer.projectId);
    await expect(card).toContainText('Renamed by an agent');
    expect(tasksServer.reloads.slice(changed)).toContainEqual({ command: 'project_tasks', body: true });
    expect(tasksServer.httpRequests).toEqual([]);
  });

  test('a newer version of the app is offered, installed only on the click; a failure says why; Not now lasts (T-483)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.update = { version: '9.9.9', current_version: '0.34.0', notes: '- One thing.\n- Another.' };
    tasksServer.updateFails = 'the signature does not verify';
    await page.goto('/');
    const bar = page.locator('#app-update');
    await expect(bar.locator('.update-message')).toHaveText('atm 9.9.9 is ready');
    await expect(bar.locator('.update-message')).toHaveAttribute('title', 'You have 0.34.0');
    await bar.getByRole('button', { name: 'What’s new' }).click();
    await expect(bar.locator('#update-notes')).toHaveText('- One thing.\n- Another.');
    expect(tasksServer.updateCalls).toEqual(['check_update']);

    await page.locator('#app-update-install').click();
    await expect(bar.locator('.app-update-error')).toHaveText('Couldn’t install it: the signature does not verify');
    await expect(page.locator('#app-update-install')).toHaveText('Try again');
    expect(tasksServer.updateCalls).toEqual(['check_update', 'install_update']);

    await bar.getByRole('button', { name: 'Not now' }).click();
    await expect(bar).toHaveCount(0);
    await page.reload();
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    await expect.poll(() => tasksServer.updateCalls.filter((c) => c === 'check_update').length).toBe(2);
    await expect(bar).toHaveCount(0);

    await tasksServer.chooseMenu({ kind: 'check_for_updates' });
    await expect(bar.locator('.update-message')).toHaveText('atm 9.9.9 is ready');
    tasksServer.update = null;
    await tasksServer.chooseMenu({ kind: 'check_for_updates' });
    await expect(bar).toHaveCount(0);
    const answer = page.locator('#update-answer');
    await expect(answer).toHaveText('atm 0.34.0 is up to date');
    await answer.getByRole('button', { name: 'Close' }).click();
    await expect(answer).toHaveCount(0);
    tasksServer.updateCheckFails = 'the latest release couldn’t be read: offline';
    await tasksServer.chooseMenu({ kind: 'check_for_updates' });
    await expect(answer).toHaveText('Couldn’t check for updates: the latest release couldn’t be read: offline');
  });

  test('tab-focused, the app’s update is one line at the bottom, inside the window, above the status bar @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.update = { version: '9.9.9', current_version: '0.47.0', notes: null };
    await page.goto('/');
    const bar = page.locator('#app-update');
    await expect(bar.locator('.update-message')).toHaveText('atm 9.9.9 is ready');
    await expect(bar.locator('#app-update-install')).toHaveText('Update');
    const box = (await bar.boundingBox())!;
    const pill = (await bar.locator('#app-update-install').boundingBox())!;
    const status = (await page.locator('.status-bar').boundingBox())!;
    const viewport = page.viewportSize()!;
    expect(box.height).toBeLessThan(pill.height * 2);
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
    expect(box.y + box.height).toBeLessThanOrEqual(status.y);
  });

  test('the install shows its download’s progress, then restarts; an app still there offers Restart now (T-526)', async ({
    page,
    tasksServer,
  }) => {
    await page.clock.install();
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.update = { version: '9.9.9', current_version: '0.36.0', notes: null };
    const MB = 1024 * 1024;
    tasksServer.updateProgress = [
      { step: 'downloading', downloaded: MB / 4, total: 4 * MB },
      { step: 'downloading', downloaded: MB, total: 4 * MB },
    ];
    let finish = () => {};
    tasksServer.updateInstallHeld = new Promise<void>((resolve) => (finish = resolve));
    await page.goto('/');
    const bar = page.locator('#app-update');
    await expect(bar.locator('.update-message')).toHaveText('atm 9.9.9 is ready');

    await page.locator('#app-update-install').click();
    await expect(bar.locator('#app-update-step')).toHaveText('Downloading… 1.0 of 4.0 MB');
    await expect(bar.locator('.app-update-progress')).toHaveAttribute('value', String(MB));
    await expect(bar.locator('.app-update-progress')).toHaveAttribute('max', String(4 * MB));
    await expect(page.locator('#app-update-install')).toHaveCount(0);
    await expect(bar.getByRole('button', { name: 'Not now' })).toBeDisabled();

    finish();
    await expect(bar.locator('#app-update-step')).toHaveText('Restarting…');
    await expect.poll(() => tasksServer.updateCalls).toEqual(['check_update', 'install_update', 'restart_app']);
    await expect(bar.locator('.app-update-progress')).toHaveCount(0);

    await page.clock.runFor(10_000);
    await expect(bar.locator('.update-message')).toHaveText('atm 9.9.9 is installed');
    await page.locator('#app-update-restart').click();
    await expect(bar.locator('#app-update-step')).toHaveText('Restarting…');
    await expect
      .poll(() => tasksServer.updateCalls)
      .toEqual(['check_update', 'install_update', 'restart_app', 'restart_app']);
  });

  test('a Mermaid diagram draws in the app: the frames and the pack’s module from the bundle’s origin CompMD’s plugin gives (ADR-006)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    const modules: string[] = [];
    const frames: string[] = [];
    page.on('request', (r) => {
      const url = r.url();
      if (url.includes('/compmd/packs/')) modules.push(r.frame() === page.mainFrame() ? 'page' : 'frame');
      if (/\/compmd\/frames\/[0-9a-f]{16}\/strict\.html$/.test(url)) frames.push(url);
    });
    await page.goto('/');
    await expect(page.locator('#dashboard-title')).not.toBeEmpty();
    await tasksServer.chooseMenu({ kind: 'help' });
    await expect(page.locator('#help-topic')).toBeVisible();
    await page.getByRole('button', { name: 'The task details' }).click();
    const svg = page.frameLocator('#help-topic iframe').locator('svg').first();
    await expect(svg).toBeVisible({ timeout: 15_000 });
    await expect(svg).toContainText('In progress');
    expect(frames.length).toBeGreaterThan(0);
    expect(frames.every((url) => url.startsWith(page.url().split('/').slice(0, 3).join('/') + '/assets/compmd/'))).toBe(
      true,
    );
    expect(modules.length).toBeGreaterThan(0);
    expect(modules.every((by) => by === 'frame')).toBe(true);
    expect(tasksServer.httpRequests).toEqual([]);
  });

  test('the app’s freeze, run in every frame as WebView2 runs it, freezes the page only and the diagram draws (ATM-1016)', async ({
    page,
    tasksServer,
  }) => {
    await page.addInitScript({ path: fileURLToPath(new URL('../../../app/src-tauri/src/freeze.js', import.meta.url)) });
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto('/');
    await expect(page.locator('#dashboard-title')).not.toBeEmpty();
    await tasksServer.chooseMenu({ kind: 'help' });
    await expect(page.locator('#help-topic')).toBeVisible();
    await page.getByRole('button', { name: 'The task details' }).click();
    const svg = page.frameLocator('#help-topic iframe').locator('svg').first();
    await expect(svg).toBeVisible({ timeout: 15_000 });
    await expect(svg).toContainText('In progress');
    expect(await page.evaluate(() => Object.isFrozen(Object.prototype))).toBe(true);
    const frame = page.frames().find((f) => /\/strict\.html$/.test(f.url()));
    expect(frame, 'CompMD’s strict frame').toBeDefined();
    expect(await frame?.evaluate(() => Object.isFrozen(Object.prototype))).toBe(false);
  });

  test('external links open in the user’s browser through the app’s open_url; links within the page stay (T-551)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    const data = loadFixture('v4');
    data.meta = { ...data.meta, repository: 'https://github.com/acme/demo' };
    const task = data.tasks.find((t) => t.id === 'T-003')!;
    task.description = 'See [the reset docs](https://docs.example/reset) and [the endpoint](#heading).';
    tasksServer.use(data);
    await page.goto(`/projects/${tasksServer.projectId}/list?task=T-003`);
    const commit = page.locator('#detail-commit a.repo-ref');
    const href = (await commit.getAttribute('href'))!;
    expect(href).toMatch(/^https:\/\/github\.com\/acme\/demo\/commit\/0f1e2d3/);
    await commit.click();
    await expect.poll(() => tasksServer.openedUrls).toEqual([href]);
    const description = page.locator('#detail-overlay');
    await description.getByRole('link', { name: 'the reset docs' }).click();
    await expect.poll(() => tasksServer.openedUrls.at(-1)).toBe('https://docs.example/reset');
    await description.getByRole('link', { name: 'the endpoint' }).click();
    expect(addressOf(page)).toContain('task=T-003');
    expect(tasksServer.openedUrls).toHaveLength(2);
    await page.keyboard.press('Escape');

    await tasksServer.chooseMenu({ kind: 'about' });
    const source = page.locator('#settings-about .about-facts a').first();
    const repository = (await source.getAttribute('href'))!;
    expect(repository).toMatch(/^https:\/\//);
    await source.click();
    await expect.poll(() => tasksServer.openedUrls.at(-1)).toBe(repository);
    await tasksServer.chooseMenu({ kind: 'compmd' });
    await expect.poll(() => tasksServer.openedUrls.at(-1)).toBe('https://compmd.dev/');
    expect(tasksServer.openedUrls).toHaveLength(4);
  });

  test('in the browser an external link stays a new tab’s, and no app command is called (T-551)', async ({
    page,
    tasksServer,
  }) => {
    const data = loadFixture('v4');
    data.meta = { ...data.meta, repository: 'https://github.com/acme/demo' };
    tasksServer.use(data);
    await page.goto(`/projects/${tasksServer.projectId}/list?task=T-003`);
    const commit = page.locator('#detail-commit a.repo-ref');
    await expect(commit).toHaveAttribute('target', '_blank');
    await expect(commit).toHaveAttribute('rel', 'noopener noreferrer');
    await page.keyboard.press('Escape');
    await page.locator('#footer-about').click();
    const source = page.locator('#settings-about .about-facts a').first();
    await expect(source).toHaveAttribute('target', '_blank');
    await expect(source).toHaveAttribute('rel', 'noopener noreferrer');
    expect(tasksServer.openedUrls).toEqual([]);
  });

  test('in the browser there is no button: the dialog gives the command instead', async ({ page, tasksServer }) => {
    tasksServer.use('standard');
    await page.goto('/?agents');
    await expect(page.locator('#footer-agents')).toHaveCount(0);
    await expect(page.locator('#agents-panel .agents-intro')).toContainText('atm agents install');
    await expect(page.locator('#agents-panel .agents-connect')).toHaveCount(0);
  });

  test('a project’s logo comes through the app too, as a data: URL the page’s CSP allows', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.logo(
      'second',
      '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8"/></svg>',
    );
    tasksServer.use('standard');
    await page.goto('/projects');
    const logo = page.locator('.project-card[data-id="second"] .project-logo img');
    await expect(logo).toHaveAttribute('src', /^data:image\/svg\+xml;base64,/);
    expect(tasksServer.httpRequests).toEqual([]);
  });
});
