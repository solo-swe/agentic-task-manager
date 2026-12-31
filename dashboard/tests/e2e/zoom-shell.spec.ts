import type { Page } from '@playwright/test';
import {
  addressOf,
  ALL_FEATURES,
  decide,
  EVERYTHING,
  expect,
  loadFixture,
  projectDocument,
  test,
  type TasksServer,
  WINDOW_SHELLS,
} from './helpers';
import { ReviewFake } from './review-fake';

const ZOOM = {
  ...EVERYTHING,
  features: ALL_FEATURES.map((f) => (f.feature === 'zoom_shell' ? { ...f, on: true } : f)),
};

async function inTheApp(tasksServer: TasksServer, zoom = true) {
  await tasksServer.asApp();
  if (zoom) await tasksServer.customize(ZOOM);
  tasksServer.use('standard');
}

const pathOf = (page: Page) => addressOf(page).split('?')[0];
const crumbs = (page: Page) => page.locator('#crumb-bar .crumb');
const crumb = (page: Page, level: string) => page.locator(`#crumb-bar a.crumb[data-level="${level}"]`);
const tabNames = (page: Page) =>
  page.locator('#tab-strip [role="tab"]').evaluateAll((tabs) => tabs.map((t) => t.ariaLabel));

const reviewPage = (status: string) => ({
  review: {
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
  },
  summary: '',
  branch: null,
  rounds: [{ number: 1, kind: { kind: 'files' }, files: [], by: 'claude:a', at: '' }],
  chains: [],
  view: { round: 1, against: null, files: [] },
  needs_you: true,
  you: 'Ana',
});

test.describe('the zoom shell (ATM-1398, docs/zoom-shell-design.md)', () => {
  test('from a Kanban: the crumbs in place of the sidebar and tabs; each opens its level, a tile and a card what they name', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/kanban`);
    await expect(crumbs(page)).toHaveText(['atm', 'Standard Project', 'Kanban']);
    await expect(page.locator('#app-sidebar')).toHaveCount(0);
    await expect(page.locator('#tab-kanban')).toHaveCount(0);
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await expect(page.locator('#app-titlebar #crumb-bar')).toHaveCount(0);
    await expect(page.locator('#app-titlebar #tab-strip [role="tab"][aria-selected="true"]')).toHaveAccessibleName(
      'Kanban · Standard Project',
    );
    const title = (await page.locator('#app-titlebar').boundingBox())!;
    const bar = (await page.locator('#toolbar').boundingBox())!;
    expect(bar.y).toBeCloseTo(title.y + title.height, 0);
    expect(bar.width).toBeCloseTo(title.width, 0);
    const pinned = await page.locator('#toolbar').evaluate((el) => getComputedStyle(el).position);
    expect(pinned).toBe('sticky');

    await crumb(page, 'project').click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}`);
    await expect(page.locator('#project-level .level-tile[data-view="kanban"]')).toBeVisible();
    await page.locator('#project-level .level-tile[data-view="list"]').click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}/list`);
    await expect(crumbs(page)).toHaveText(['atm', 'Standard Project', 'Task List']);

    await crumb(page, 'workspace').click();
    await expect.poll(() => pathOf(page)).toBe('/projects');
    await expect(page.locator('#workspace-level #workspace-level-all')).toBeVisible();
    await page.locator('#workspace-level .workspace-level-card.project[data-id="second"]').click();
    await expect.poll(() => pathOf(page)).toBe('/projects/second');
    await expect(crumbs(page)).toHaveText(['atm', 'Minimal Project']);
  });

  test('the zoom between levels (ATM-1421): none with motion reduced, the page at once; asked for in and out otherwise', async ({
    page,
    tasksServer,
  }) => {
    await page.addInitScript(() => {
      const zooms: (string | undefined)[] = [];
      Object.assign(window, { zooms });
      const start = document.startViewTransition?.bind(document);
      if (!start) return;
      document.startViewTransition = ((update: ViewTransitionUpdateCallback) => {
        zooms.push(document.documentElement.dataset.zoom);
        return start(update);
      }) as typeof document.startViewTransition;
    });
    const zooms = () => page.evaluate(() => (window as unknown as { zooms: string[] }).zooms);
    await inTheApp(tasksServer);
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/kanban`);
    await crumb(page, 'project').click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}`);
    await expect(page.locator('#project-level')).toBeVisible();
    expect(await zooms()).toEqual([]);

    await page.emulateMedia({ reducedMotion: 'no-preference' });
    await page.locator('#project-level .level-tile[data-view="list"]').click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}/list`);
    await crumb(page, 'project').click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}`);
    await page.keyboard.press('Backspace');
    await expect.poll(() => pathOf(page)).toBe('/projects');
    expect(await zooms()).toEqual(['in', 'out', 'out']);
    await expect(page.locator('html[data-zoom]')).toHaveCount(0);
  });

  test('All projects’ Overview tile zooms in, to an address of its own (ATM-1409)', async ({ page, tasksServer }) => {
    await inTheApp(tasksServer);
    tasksServer.addProject('second', 'minimal', 'Second Project');
    await page.goto('/all');
    await page.locator('#project-level .level-tile[data-view="projects"]').click();
    await expect.poll(() => pathOf(page)).toBe('/all/projects');
    await expect(crumbs(page)).toHaveText(['atm', 'All projects', 'Overview']);
    await expect(page.locator('#workspace-level')).toHaveCount(0);
    await expect(page.locator('#overview-panel .project-card[data-id="second"]')).toBeVisible();
    await crumb(page, 'project').click();
    await expect.poll(() => pathOf(page)).toBe('/all');
  });

  test('the project switcher (ATM-1413): over the page’s bottom, the view kept; not on the workspace’s page', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/list`);
    const switcher = page.locator('#project-switcher');
    await expect(switcher.locator('.switcher-entry[data-number]')).toHaveCount(3);
    await expect(switcher.locator('[aria-current="page"]')).toHaveAttribute('data-number', '1');
    await page.screenshot({ path: test.info().outputPath('switcher.png') });
    const box = (await switcher.boundingBox())!;
    const viewport = page.viewportSize()!;
    expect(Math.abs(box.x + box.width / 2 - viewport.width / 2)).toBeLessThan(2);
    expect(box.y + box.height).toBeLessThan(viewport.height - 24);
    await switcher.locator('[data-number="2"]').click();
    await expect.poll(() => pathOf(page)).toBe('/projects/second/list');
    await switcher.locator('[data-number="0"]').click();
    await expect.poll(() => pathOf(page)).toBe('/list');
    await page.keyboard.press('Control+Digit1');
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}/list`);
    await page.keyboard.press('Control+Digit0');
    await expect.poll(() => pathOf(page)).toBe('/list');
    await crumb(page, 'workspace').click();
    await expect.poll(() => pathOf(page)).toBe('/projects');
    await expect(switcher).toHaveCount(0);
  });

  test(
    'the project switcher dragged along the bottom, then docked in the bar, kept over a reload (ATM-1420)',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await inTheApp(tasksServer);
      tasksServer.addProject('second', 'minimal', 'Second Project');
      await page.goto(`/projects/${tasksServer.projectId}/list`);
      const switcher = page.locator('#project-switcher');
      const viewport = page.viewportSize()!;
      const grip = (await page.locator('#project-switcher-grip').boundingBox())!;
      const before = (await switcher.boundingBox())!;
      await page.mouse.move(grip.x + grip.width / 2, grip.y + grip.height / 2);
      await page.mouse.down();
      await page.mouse.move(grip.x + grip.width / 2 + 1, grip.y + grip.height / 2);
      await page.mouse.up();
      expect((await switcher.boundingBox())!.x).toBeCloseTo(before.x, 0);
      await page.mouse.down();
      await page.mouse.move(grip.x + grip.width / 2 - 200, grip.y, { steps: 4 });
      await page.mouse.up();
      const box = (await switcher.boundingBox())!;
      expect(box.x).toBeCloseTo(before.x - 200, -1);
      await page.locator('#project-switcher-dock').click();
      await expect(page.locator('#toolbar #project-switcher.docked')).toBeVisible();
      await page.screenshot({
        path: test.info().outputPath('docked.png'),
        clip: { x: viewport.width - 400, y: 40, width: 400, height: 30 },
      });
      const bar = (await page.locator('#toolbar').boundingBox())!;
      const docked = (await switcher.boundingBox())!;
      expect(docked.x + docked.width).toBeLessThanOrEqual(Math.min(bar.x + bar.width, viewport.width));
      expect(docked.y).toBeGreaterThanOrEqual(bar.y);
      expect(docked.y + docked.height).toBeLessThanOrEqual(bar.y + bar.height);
      await page.reload();
      await expect(page.locator('#toolbar #project-switcher.docked')).toBeVisible();
      await switcher.locator('[data-number="2"]').click();
      await expect.poll(() => pathOf(page)).toBe('/projects/second/list');
      await page.locator('#project-switcher-dock').click();
      await expect(page.locator('#project-switcher:not(.docked)')).toBeVisible();
    },
  );

  test('the ⋯ in the toolbar (ATM-1449): inside the row, top and bottom, and it opens the menu', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    const settings = page.locator('#toolbar-end #settings-btn');
    await expect(settings).toBeVisible();
    await expect(page.locator('#app-titlebar #settings-btn')).toHaveCount(0);
    const bar = (await page.locator('#toolbar').boundingBox())!;
    const box = (await settings.boundingBox())!;
    expect(box.y).toBeGreaterThanOrEqual(bar.y);
    expect(box.y + box.height).toBeLessThanOrEqual(bar.y + bar.height);
    await settings.click();
    await expect(page.locator('#settings-menu')).toBeVisible();
  });

  test('pins are pinned tabs (ATM-1452): none in the toolbar, nor the open tabs stack; Pin on a tab’s menu makes it an icon at the strip’s start', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/reviews/CR-2`);
    await expect(page.locator('#toolbar #crumb-bar')).toBeVisible();
    await expect(page.locator('#crumb-pins, #crumb-pin-add, #open-tabs')).toHaveCount(0);
    const shown = page.locator('#tab-strip .strip-tab:has([aria-selected="true"])');
    await shown.click({ button: 'right' });
    await page.locator('#app-context-menu [data-item="pin"]').click();
    await expect(page.locator('#tab-strip .strip-tab.pinned')).toHaveCount(1);
    await expect(page.locator('#tab-strip .strip-tab.pinned .strip-tab-title')).toHaveCount(0);
  });

  test('queue mode (ATM-1418): the one count and the controls in the toolbar, each stop in turn, the switcher hidden, back where it started', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    const data = loadFixture('v4');
    data.tasks = data.tasks.map((t) => (t.id === 'T-005' || t.id === 'T-006' ? { ...t, waiting_on: 'user' } : t));
    tasksServer.use(data);
    tasksServer.withAtmSummary();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/list`);
    const start = page.locator('#toolbar-end #queue-start');
    await expect(start).toHaveText('Needs you · 3');
    await expect(page.locator('#project-switcher .switcher-count, #app-titlebar-count')).toHaveCount(0);
    const total = 3;
    await start.click();
    const bar = page.locator('#toolbar-end #queue-bar');
    await expect(bar).toContainText(`1 of ${total}`);
    await expect.poll(() => pathOf(page)).not.toBe(`/projects/${id}/list`);
    await expect(page.locator('#project-switcher')).toHaveCount(0);
    await expect(start).toHaveCount(0);
    const first = pathOf(page);
    await page.locator('#queue-skip').click();
    await expect(bar).toContainText(`2 of ${total}`);
    await expect.poll(() => pathOf(page)).not.toBe(first);
    for (let n = 2; n <= total; n++) await page.locator('#queue-skip').click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}/list`);
    await expect(bar).toHaveCount(0);
    await expect(page.locator('#project-switcher')).toBeVisible();
  });

  for (const how of ['the Back button', 'Back from the menu, its key Cmd or Ctrl and [']) {
    test(`queue mode ends when the window goes back, by ${how} (ATM-1464): out of the walk, where Back went`, async ({
      page,
      tasksServer,
    }) => {
      await inTheApp(tasksServer);
      const data = loadFixture('v4');
      data.tasks = data.tasks.map((t) => (t.id === 'T-005' || t.id === 'T-006' ? { ...t, waiting_on: 'user' } : t));
      tasksServer.use(data);
      tasksServer.withAtmSummary();
      const id = tasksServer.projectId;
      await page.goto(`/projects/${id}/list`);
      await expect.poll(() => tasksServer.menuState?.zoom_shell).toBe(true);
      const start = page.locator('#toolbar-end #queue-start');
      await start.click();
      const bar = page.locator('#queue-bar');
      await expect(bar).toContainText('1 of');
      const first = pathOf(page);
      await page.locator('#queue-skip').click();
      await expect(bar).toContainText('2 of');
      await expect.poll(() => pathOf(page)).not.toBe(first);
      if (how === 'the Back button') await page.locator('#app-back').click();
      else await tasksServer.chooseMenu({ kind: 'back' });
      await expect.poll(() => pathOf(page)).toBe(first);
      await expect(bar).toHaveCount(0);
      await expect(start).toBeVisible();
    });
  }

  test('queue mode ends with its tab: Close Tab mid-walk shows the tab left of it, out of the walk (CR-651)', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    const data = loadFixture('v4');
    data.tasks = data.tasks.map((t) => (t.id === 'T-005' ? { ...t, waiting_on: 'user' } : t));
    tasksServer.use(data);
    tasksServer.withAtmSummary();
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/list`);
    await expect.poll(() => tasksServer.menuState?.zoom_shell).toBe(true);
    await tasksServer.chooseMenu({ kind: 'new_tab' });
    await expect.poll(() => pathOf(page)).toBe('/workspaces');
    const start = page.locator('#toolbar-end #queue-start');
    await start.click();
    await expect(page.locator('#queue-bar')).toBeVisible();
    await tasksServer.chooseMenu({ kind: 'close_tab' });
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}/list`);
    await expect(page.locator('#queue-bar')).toHaveCount(0);
    await expect(start).toBeVisible();
  });

  test('a task’s and a review’s page: the item’s crumb, the view’s the way back (the only project’s, so no crumb of its own)', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/tasks/T-001`);
    await expect(crumbs(page)).toHaveText(['atm', 'Kanban', 'T-001']);
    await crumb(page, 'view').click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}/kanban`);

    await page.goto(`/projects/${id}/reviews/CR-2`);
    await expect(crumbs(page)).toHaveText(['atm', 'Code Reviews', 'CR-2']);
    await crumb(page, 'view').click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}/reviews`);

    tasksServer.setDocument(projectDocument('docs/design.md', '# The design\n\nOne part.\n'));
    await page.goto(`/projects/${id}/documents/docs/design.md`);
    await expect(crumbs(page)).toHaveText(['atm', 'Documents', 'The design']);
  });

  test('a review’s head in its page (ATM-1450): not in the title bar, no way back of its own, approved from there', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    const id = tasksServer.projectId;
    tasksServer.setReview('CR-2', reviewPage('waiting'));
    await page.goto(`/projects/${id}/reviews/CR-2`);
    const head = page.locator('#review-page .review-top .review-title-row');
    await expect(head.locator('.review-ref')).toHaveText('CR-2');
    await expect(page.locator('#app-titlebar .review-title-row')).toHaveCount(0);
    await expect(page.locator('#review-page .review-back')).toHaveCount(0);
    const look = (selector: string) =>
      head.locator(selector).evaluate((el) => {
        const style = getComputedStyle(el);
        return `${style.fontSize} ${style.fontFamily}`;
      });
    expect(await look('.review-ref')).toBe(await look('.review-name'));
    await page.keyboard.press('Control+Digit0');
    expect(pathOf(page)).toBe(`/projects/${id}/reviews/CR-2`);
    const crumbsEnd = (await page.locator('#toolbar').boundingBox())!;
    const top = (await head.boundingBox())!;
    expect(Math.abs(top.y - (crumbsEnd.y + crumbsEnd.height))).toBeLessThanOrEqual(1);
    tasksServer.setReview('CR-2', reviewPage('approved'));
    const made = tasksServer.reviewChanges.length;
    await decide(page, 'approve', '', head);
    await expect.poll(() => tasksServer.reviewChanges.length).toBeGreaterThan(made);
    await expect(page.locator('#review-turn')).toHaveAttribute('data-status', 'approved');
  });

  test('a task’s and a document’s head in their pages (ATM-1451), not in the title bar', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/tasks/T-001`);
    await expect(page.locator('#task-page .detail-head #detail-key')).toContainText('T-001');
    await expect(page.locator('#app-titlebar .detail-head')).toHaveCount(0);

    tasksServer.setDocument(projectDocument('docs/design.md', '# The design\n\nOne part.\n'));
    await page.goto(`/projects/${id}/documents/docs/design.md`);
    await expect(page.locator('#doc-page .doc-titlebar #doc-title')).toHaveText('The design');
    await expect(page.locator('#app-titlebar .doc-titlebar')).toHaveCount(0);
  });

  test('a document’s page (ATM-1462): the crumb its title as drawn, its data filled in; its head whole, the page to the window’s edges, nothing cut off', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    const id = tasksServer.projectId;
    const title = 'The design of the zoom shell';
    tasksServer.setDocument(
      projectDocument('docs/design.md', `---\ntitle: ${title}\n---\n# {{md.doc.title}}\n\nOne part.\n`),
    );
    await page.goto(`/projects/${id}/documents/docs/design.md`);
    await expect(page.locator('#doc-page #doc-title')).toHaveText(title);
    await expect(page.locator('#crumb-bar .crumb').last()).toHaveText(title);
    await expect(page.locator('#crumb-bar')).not.toContainText('{{');
    const seen = await page.evaluate(() => {
      const shown = (el: Element) => {
        const r = el.getBoundingClientRect();
        const at = document.elementFromPoint(r.left + 1, r.top + r.height / 2);
        return !!at && (el === at || el.contains(at));
      };
      const viewer = document.querySelector('#doc-page')!.getBoundingClientRect();
      return {
        title: shown(document.querySelector('#doc-title')!),
        path: shown(document.querySelector('.doc-path')!),
        edges: [Math.round(viewer.left), Math.round(innerWidth - viewer.right)],
        leftEdge: document.elementFromPoint(2, viewer.top + 40)?.closest('#doc-page') !== null,
      };
    });
    expect(seen).toEqual({ title: true, path: true, edges: [0, 0], leftEdge: true });
  });

  test('search, Filters and the counts only where they apply (ATM-1443): each in its screen’s own bar, a task view’s counts in the status bar', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/kanban`);
    await expect(page.locator('#scope-bar #task-search')).toBeVisible();
    await expect(page.locator('#scope-bar #filters-toggle')).toBeVisible();
    await expect(page.locator('#app-titlebar #task-search')).toHaveCount(0);
    await expect(page.locator('#app-titlebar #attention-count')).toHaveCount(0);
    await expect(page.locator('#status-counts')).toContainText('tasks');

    await crumb(page, 'project').click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}`);
    await expect(page.locator('#project-level')).toBeVisible();
    await expect(page.locator('#task-search')).toBeHidden();
    await expect(page.locator('#filters-toggle')).toBeHidden();
    await expect(page.locator('#status-counts')).toHaveCount(0);

    await page.goto(`/projects/${id}/reviews`);
    await expect(page.locator('#review-list .review-filters .review-search')).toBeVisible();
    await expect(page.locator('#filters-toggle')).toBeHidden();
    await expect(page.locator('#status-counts')).toHaveCount(0);

    tasksServer.setDocument(projectDocument('docs/design.md', '# The design\n\nOne part.\n'));
    await page.goto(`/projects/${id}/documents`);
    await expect(page.locator('#documents-page .review-search')).toBeVisible();
    await expect(page.locator('#filters-toggle')).toBeHidden();
  });

  test('one project (ATM-1411): its page is the top, no workspace shown; Add another project opens Add project, Done its page again', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    const id = tasksServer.projectId;
    await page.goto('/projects');
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}`);
    await expect(page.locator('#workspace-level')).toHaveCount(0);
    await expect(crumbs(page)).toHaveText(['atm']);
    await page.keyboard.press('Backspace');
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}`);
    await page.locator('#project-level-add').click();
    await expect.poll(() => addressOf(page)).toBe('/projects');
    await expect(page.locator('#workspace-level-edit')).toHaveText('Done');
    await page.locator('#workspace-level-edit').click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}`);
    await expect(page.locator('#project-level .level-tile[data-view="kanban"]')).toBeVisible();
  });

  test('views walked through the crumb’s menu are one Back step each, the back list each once, under its button (found trying the app, ATM-1411)', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/kanban`);
    for (const view of ['list', 'graph', 'reviews']) {
      await page.locator('#crumb-siblings').click();
      await page.locator(`#crumb-siblings-menu [data-view="${view}"]`).click();
      await expect.poll(() => pathOf(page)).toBe(`/projects/${id}/${view}`);
    }
    const back = page.locator('#app-back');
    const box = (await back.boundingBox())!;
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.down();
    const menu = page.locator('#app-back-menu');
    await expect(menu).toBeVisible();
    await page.mouse.up();
    await expect(menu.locator('.app-history-menu-item')).toHaveText([
      'Dependencies — Standard Project',
      'Task List — Standard Project',
      'Kanban — Standard Project',
    ]);
    expect((await menu.boundingBox())!.y).toBeGreaterThanOrEqual(box.y + box.height - 1);
    await page.keyboard.press('Escape');
    await back.click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}/graph`);
    await back.click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}/list`);
  });

  test('the atm mark’s menu (ATM-1411): Add a project and New workspace from any page, Settings', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    const id = tasksServer.projectId;
    const choose = async (action: string) => {
      await page.locator('#crumb-mark-more').click();
      await page.locator(`#crumb-mark-menu [data-action="${action}"]`).click();
    };
    await page.goto(`/projects/${id}/kanban`);
    await choose('new-workspace');
    await expect.poll(() => addressOf(page)).toBe('/workspaces?draft');
    await page.goto(`/projects/${id}/kanban`);
    await choose('add-project');
    await expect(page.locator('#workspace-level-edit')).toHaveText('Done');
    await choose('settings');
    await expect.poll(() => pathOf(page)).toMatch(/^\/settings/);
  });

  test('a review’s file in view: a crumb after the review’s, its tree unfolding from the bar (ATM-1422); no switcher on an item’s page, its view’s has one (CR-651)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    await tasksServer.customize(ZOOM);
    tasksServer.addProject('second', 'minimal', 'Second Project');
    await new ReviewFake(page, tasksServer).open('?file=src/app.rs', { realClock: true });
    await expect(page.locator('#project-switcher')).toHaveCount(0);
    const fileCrumb = page.locator('#crumb-file');
    await expect(fileCrumb).toHaveText('app.rs');
    await fileCrumb.click();
    const menu = page.locator('#crumb-files-menu');
    await expect(menu.locator('.crumb-tree-file.current')).toHaveAttribute('data-file', 'src/app.rs');
    const other = menu.locator('.crumb-tree-file:not(.current)').first();
    const path = (await other.getAttribute('data-file'))!;
    await other.click();
    await expect(menu).toHaveCount(0);
    await expect(fileCrumb).toHaveText(path.split('/').at(-1)!);
    await expect.poll(() => addressOf(page)).toContain(`file=${encodeURIComponent(path).replace(/%2F/g, '/')}`);
    await crumb(page, 'view').click();
    await expect(page.locator('#project-switcher .switcher-entry[data-number]')).toHaveCount(3);
  });

  test('no project: the mark alone and Add your first project', async ({ page, tasksServer }) => {
    await inTheApp(tasksServer);
    tasksServer.noProjects();
    await page.goto('/');
    await expect(crumbs(page)).toHaveText(['atm']);
    await expect(page.locator('#workspace-level-first')).toContainText('Add your first project');
  });

  test('several workspaces: the mark opens Workspaces, its cards alone, a card the workspace’s page', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    tasksServer.workspaces(['work']);
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/kanban`);
    await expect(crumbs(page)).toHaveText(['atm', 'default', 'Standard Project', 'Kanban']);
    await crumb(page, 'workspaces').click();
    await expect.poll(() => pathOf(page)).toBe('/workspaces');
    await expect(page.locator('#workspaces-level-grid .workspaces-level-card')).toHaveCount(2);
    await expect(page.locator('#workspaces-page')).toHaveCount(0);
    await page.locator('.workspaces-level-card[data-id="work"]').click();
    await expect.poll(() => pathOf(page)).toBe('/w/work/projects');
  });

  test('the levels by keys (ATM-1429): arriving on the first card, or the tile last shown, the arrows moving, Enter opening', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}`);
    await expect(page.locator('#project-level .level-tile').first()).toBeFocused();
    await page.keyboard.press('ArrowRight');
    const view = await page.locator('#project-level .level-tile:focus').getAttribute('data-view');
    await page.keyboard.press('Enter');
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}/${view}`);
    await page.keyboard.press('Backspace');
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}`);
    await expect(page.locator(`#project-level .level-tile.last[data-view="${view}"]`)).toBeFocused();
    await page.keyboard.press('Home');
    await expect(page.locator('#project-level .level-tile').first()).toBeFocused();

    await page.goto('/projects');
    await expect(page.locator('#workspace-level-all')).toBeFocused();
    const clip = (await page.locator('#app-main').boundingBox())!;
    const first = (await page.locator('#workspace-level-all').boundingBox())!;
    expect(first.x - clip.x).toBeGreaterThanOrEqual(4);
    await page.keyboard.press('ArrowRight');
    const card = await page.locator('#workspace-level .workspace-level-card.project:focus').getAttribute('data-id');
    await page.keyboard.press('Enter');
    await expect.poll(() => pathOf(page)).toBe(`/projects/${card}`);
  });

  test('the workspaces by keys (ATM-1429): arriving on the active one, the arrows moving, Enter opening', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    tasksServer.workspaces(['work']);
    await page.goto('/workspaces');
    await expect(page.locator('.workspaces-level-card.active')).toBeFocused();
    await page.keyboard.press('End');
    await expect(page.locator('.workspaces-level-card[data-id="work"]')).toBeFocused();
    await page.keyboard.press('Enter');
    await expect.poll(() => pathOf(page)).toBe('/w/work/projects');
  });

  test('Backspace goes up a level at a time, not at the top; Back and Forward walk the levels', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/tasks/T-001`);
    await expect(crumbs(page)).toHaveCount(4);
    for (const up of [`/projects/${id}/kanban`, `/projects/${id}`, '/projects']) {
      await page.keyboard.press('Backspace');
      await expect.poll(() => pathOf(page)).toBe(up);
    }
    await page.keyboard.press('Backspace');
    await expect.poll(() => pathOf(page)).toBe('/projects');

    await page.locator('#app-back').click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}`);
    await expect(page.locator('#project-level')).toBeVisible();
    await expect(page.locator('#app-forward')).toBeEnabled();
    expect(addressOf(page)).toBe(`/projects/${id}`);
    await page.locator('#app-forward').click();
    await expect.poll(() => pathOf(page)).toBe('/projects');
    await expect(page.locator('#workspace-level')).toBeVisible();
  });

  test('the tab strip in the title bar (ATM-1448): + opens Workspaces after the tab shown, a click shows a tab, × closes it', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/kanban`);
    const names = () => tabNames(page);
    await expect.poll(names).toEqual(['Kanban · Standard Project']);
    await page.locator('#tab-strip-new').click();
    await expect.poll(() => pathOf(page)).toBe('/workspaces');
    await expect.poll(names).toEqual(['Kanban · Standard Project', 'Workspaces']);
    await expect(page.locator('#tab-strip [role="tab"][aria-selected="true"]')).toHaveAccessibleName('Workspaces');

    await page.locator('#tab-strip [role="tab"]').first().click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}/kanban`);
    await page.locator('#tab-strip .strip-tab').nth(1).hover();
    await page.locator('#tab-strip .strip-tab').nth(1).locator('.strip-tab-close').click();
    await expect.poll(names).toEqual(['Kanban · Standard Project']);
    await expect(page.locator('#app-titlebar #app-titlebar-page')).toHaveCount(0);
  });

  test(
    '+ sits right after the last tab, however long its title (ATM-1461)',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await inTheApp(tasksServer);
      tasksServer.addProject('long', 'minimal', 'A Project Whose Name Runs Far Longer Than Any Tab Is Wide');
      await page.goto('/projects/long/kanban');
      await expect.poll(() => tabNames(page)).toHaveLength(1);
      const gap = async () => {
        const tab = (await page.locator('#tab-strip .strip-tab').last().boundingBox())!;
        const plus = (await page.locator('#tab-strip-new').boundingBox())!;
        return plus.x - (tab.x + tab.width);
      };
      await expect.poll(gap).toBeLessThanOrEqual(8);
      await page.locator('#tab-strip-new').click();
      await expect.poll(() => tabNames(page)).toHaveLength(2);
      await expect.poll(gap).toBeLessThanOrEqual(8);
      await expect(page.getByRole('tablist', { name: 'Tabs' }).getByRole('button', { name: 'New tab' })).toHaveCount(0);

      for (let opened = 3; opened <= 16; opened++) {
        await page.locator('#tab-strip-new').click();
        await expect.poll(() => tabNames(page)).toHaveLength(opened);
      }
      const strip = page.locator('#tab-strip .tab-strip');
      expect(await strip.evaluate((s) => s.scrollWidth > s.clientWidth)).toBe(true);
      await expect.poll(gap, { message: 'the tab just opened, shown in full: not under +' }).toBeGreaterThanOrEqual(0);
    },
  );

  test('every tab is kept over a restart (ATM-1461): the app told not to close them on quit; they come back in order, the one shown shown', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/kanban`);
    const names = () => tabNames(page);
    await expect.poll(names).toEqual(['Kanban · Standard Project']);
    await page.locator('#tab-strip-new').click();
    await expect.poll(names).toEqual(['Kanban · Standard Project', 'Workspaces']);
    await expect
      .poll(() => tasksServer.savedTabs)
      .toMatchObject({
        addresses: [`/projects/${id}/kanban?sprint=active`, '/workspaces'],
        active: 1,
        open_close_on_quit: false,
      });

    tasksServer.restoredTabs = tasksServer.savedTabs;
    await page.evaluate(() => sessionStorage.clear());
    await page.goto('/');
    await expect.poll(names).toEqual(['Kanban · Standard Project', 'Workspaces']);
    await expect(page.locator('#tab-strip [role="tab"][aria-selected="true"]')).toHaveAccessibleName('Workspaces');
  });

  test('tabs by keys and menus (ATM-1453): New Tab on Workspaces, Close Tab, Reopen Closed Tab with its history; no tab by Ctrl and a number (CR-651)', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/kanban`);
    const names = () => tabNames(page);
    await expect.poll(() => tasksServer.menuState?.zoom_shell).toBe(true);

    await tasksServer.chooseMenu({ kind: 'new_tab' });
    await expect.poll(() => pathOf(page)).toBe('/workspaces');
    await page.locator('.workspaces-level-card').first().click();
    await expect.poll(() => pathOf(page)).toBe('/projects');
    await expect.poll(names).toEqual(['Kanban · Standard Project', 'default']);

    await tasksServer.chooseMenu({ kind: 'close_tab' });
    await expect.poll(names).toEqual(['Kanban · Standard Project']);
    await tasksServer.chooseMenu({ kind: 'reopen_closed_tab' });
    await expect.poll(names).toEqual(['Kanban · Standard Project', 'default']);
    await page.locator('#app-back').click();
    await expect.poll(() => pathOf(page)).toBe('/workspaces');

    const shown = page.locator('#tab-strip [role="tab"][aria-selected="true"]');
    await expect(shown).toHaveAccessibleName('Workspaces');
    await page.keyboard.press('Control+1');
    await page.keyboard.press('Control+9');
    await expect(shown).toHaveAccessibleName('Workspaces');
    expect(pathOf(page)).toBe('/workspaces');
  });

  test('a tab opened by ⌘-click after the one shown, closed by ⌘W and reopened with its history (ATM-1455)', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/kanban`);
    const tabs = page.locator('#tab-strip [role="tab"]');
    await page.locator('#tab-strip-new').click();
    await expect.poll(() => tabNames(page)).toEqual(['Kanban · Standard Project', 'Standard Project']);
    await tabs.first().click();
    await page
      .locator('.kanban-card[data-id="T-001"] a')
      .first()
      .click({ modifiers: ['ControlOrMeta'] });
    await expect(tabs).toHaveCount(3);
    await expect(tabs.first()).toHaveAttribute('aria-selected', 'true');
    await expect(tabs.last()).toHaveAccessibleName('Standard Project');
    await expect(page.locator('#detail-overlay')).not.toHaveClass(/open/);

    await tabs.nth(1).click();
    await expect.poll(() => addressOf(page)).toContain('T-001');
    const opened = addressOf(page);
    await crumb(page, 'project').click();
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}`);
    await tasksServer.chooseMenu({ kind: 'close_tab' });
    await expect(tabs).toHaveCount(2);
    await tasksServer.chooseMenu({ kind: 'reopen_closed_tab' });
    await expect(tabs).toHaveCount(3);
    await expect.poll(() => pathOf(page)).toBe(`/projects/${id}`);
    await page.locator('#app-back').click();
    await expect.poll(() => addressOf(page)).toBe(opened);
  });

  test('a tab pinned and unpinned from its menu (ATM-1455): an icon at the strip’s start, then a tab with its title and × again', async ({
    page,
    tasksServer,
  }) => {
    await inTheApp(tasksServer);
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/kanban`);
    await page.locator('#tab-strip-new').click();
    const last = page.locator('#tab-strip .strip-tab').last();
    await last.click({ button: 'right' });
    await page.locator('#app-context-menu [data-item="pin"]').click();
    const first = page.locator('#tab-strip .strip-tab').first();
    await expect(first).toHaveClass(/pinned/);
    await expect(first.locator('.strip-tab-title, .strip-tab-close')).toHaveCount(0);

    await first.click({ button: 'right' });
    await page.locator('#app-context-menu [data-item="unpin"]').click();
    await expect(page.locator('#tab-strip .strip-tab.pinned')).toHaveCount(0);
    await expect(page.locator('#tab-strip .strip-tab .strip-tab-title')).toHaveCount(2);
  });

  test(
    'tabs reordered by dragging (ATM-1455): a tab dropped before another moves there, and a click after it still shows it',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await inTheApp(tasksServer);
      tasksServer.addProject('second', 'minimal', 'Second Project');
      const id = tasksServer.projectId;
      await page.goto(`/projects/${id}/kanban`);
      await page.locator('#tab-strip-new').click();
      const names = () => tabNames(page);
      await expect.poll(names).toEqual(['Kanban · Standard Project', 'Workspaces']);
      const [from, to] = [page.locator('#tab-strip .strip-tab').nth(1), page.locator('#tab-strip .strip-tab').first()];
      const [a, b] = [(await from.boundingBox())!, (await to.boundingBox())!];
      await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2);
      await page.mouse.down();
      await page.mouse.move(b.x + 4, b.y + b.height / 2, { steps: 8 });
      await page.mouse.up();
      await expect.poll(names).toEqual(['Workspaces', 'Kanban · Standard Project']);
      await page.locator('#tab-strip [role="tab"]').nth(1).click();
      await expect.poll(() => pathOf(page)).toBe(`/projects/${id}/kanban`);
    },
  );

  for (const { name, shell, parts } of [
    { name: 'macOS', shell: WINDOW_SHELLS.macos, parts: ['tab-strip'] },
    { name: 'Linux', shell: WINDOW_SHELLS.linux, parts: ['app-menus', 'tab-strip', 'window-buttons'] },
    { name: 'Windows', shell: WINDOW_SHELLS.windows, parts: ['app-menus', 'tab-strip'] },
  ]) {
    test(`nothing of a screen’s in row 1 on ${name} (ATM-1455): on every screen, ${parts.join(', ')} alone`, async ({
      page,
      tasksServer,
    }) => {
      await inTheApp(tasksServer);
      tasksServer.windowShell = shell;
      tasksServer.addProject('second', 'minimal', 'Second Project');
      const id = tasksServer.projectId;
      tasksServer.setDocument(projectDocument('docs/design.md', '# The design\n\nOne part.\n'));
      tasksServer.setReview('CR-2', reviewPage('waiting'));
      const screens = [
        { address: '/workspaces', shown: '.workspaces-level-card' },
        { address: '/projects', shown: '#workspace-level' },
        { address: `/projects/${id}`, shown: '#project-level' },
        { address: `/projects/${id}/kanban`, shown: '#kanban .kanban-card' },
        { address: `/projects/${id}/list`, shown: '#panel-list .task-card' },
        { address: `/projects/${id}/reviews`, shown: '#review-list' },
        { address: `/projects/${id}/reviews/CR-2`, shown: '#review-page .review-title-row .review-ref' },
        { address: `/projects/${id}/tasks/T-001`, shown: '#task-page .detail-head #detail-key' },
        { address: `/projects/${id}/documents`, shown: '#documents-page' },
        { address: `/projects/${id}/documents/docs/design.md`, shown: '#doc-page #doc-title' },
        { address: '/settings', shown: '#settings-look' },
      ];
      const row = () =>
        page.locator('#app-titlebar').evaluate((bar) => [...bar.children].map((part) => part.id || part.className));
      for (const { address, shown } of screens) {
        await page.goto(address);
        await expect(page.locator(shown).first(), address).toBeVisible();
        await expect.poll(row, { message: address }).toEqual(parts);
      }
    });
  }

  test('with the switch off: the sidebar and the tabs as before, no crumbs', async ({ page, tasksServer }) => {
    await inTheApp(tasksServer, false);
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    await expect(page.locator('#app-sidebar')).toBeVisible();
    await expect(page.locator('#tab-kanban')).toBeVisible();
    await expect(page.locator('#crumb-bar')).toHaveCount(0);
  });
});
