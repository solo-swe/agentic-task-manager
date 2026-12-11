// The dashboard in the atm app (T-457): the same page, its data from the app's commands over Tauri's IPC (mocked here
// as `@tauri-apps/api/mocks` does, backed by the fixture's data), never from HTTP.
import { addressOf, expect, loadFixture, openView, projectDocument, test } from './helpers';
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
    // Two projects: the page opens on the overview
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

    await tasksServer.chooseMenu({ kind: 'show_list' });
    await expect.poll(() => addressOf(page)).toMatch(/\/list(\?|$)/);
    await expect.poll(() => tasksServer.menuState?.view).toBe('list');

    await tasksServer.chooseMenu({ kind: 'toggle_filters' });
    await expect(page.locator('.filter-panel')).toBeVisible();
    await expect.poll(() => tasksServer.menuState?.filters).toBe(true);
    await page.keyboard.press('Escape');
    await expect.poll(() => tasksServer.menuState?.filters).toBe(false);

    await tasksServer.chooseMenu({ kind: 'about' });
    await expect(page.locator('#about-overlay')).toHaveClass(/open/);
  });

  test('Settings is a sheet (T-517): from the menu’s Settings… and the ⋯, with the badge’s switch', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    // No popup in the app: the sheet only
    await expect(page.locator('#settings-menu')).toHaveCount(0);

    await tasksServer.chooseMenu({ kind: 'settings' });
    await expect(page.locator('#settings-overlay')).toHaveClass(/open/);
    const sheet = page.locator('#settings-sheet');
    await expect(sheet.locator('#mode-control')).toBeVisible();
    await expect(sheet.locator('#theme-select')).toBeVisible();
    await expect(sheet.locator('#doc-style-select')).toBeVisible();
    // The badge's switch, remembered
    const badge = sheet.locator('#needs-you-badge-check');
    await expect(badge).toBeChecked();
    await sheet.locator('label:has(#needs-you-badge-check)').click();
    await expect(badge).not.toBeChecked();
    expect(await page.evaluate(() => JSON.parse(localStorage.getItem('atm-dashboard') ?? '{}').needsYouBadge)).toBe(
      false,
    );
    // A setting applies at once
    await sheet.locator('[data-mode="dark"]').click();
    await expect(page.locator('html')).toHaveAttribute('data-mode', 'dark');
    await page.keyboard.press('Escape');
    await expect(page.locator('#settings-overlay')).not.toHaveClass(/open/);

    // The title bar's ⋯ opens it too
    await page.locator('#settings-btn').click();
    await expect(page.locator('#settings-overlay')).toHaveClass(/open/);
    await page.keyboard.press('Escape');
    await expect(page.locator('#settings-overlay')).not.toHaveClass(/open/);
  });

  // ATM-803 (docs/tab-focused-layout-design.md §3): the app's layout, Project-focused by default, applied at once and
  // kept; the web has no such choice
  test('the layout setting: Project-focused by default; Tab-focused applies at once and is kept', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: null });
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    const html = page.locator('html');
    await expect(html).toHaveAttribute('data-layout', 'project');

    await tasksServer.chooseMenu({ kind: 'settings' });
    const sheet = page.locator('#settings-sheet');
    const choices = sheet.locator('#layout-control');
    await expect(choices.locator('.layout-name')).toHaveText(['Project-focused', 'Tab-focused']);
    await expect(choices.locator('input[value="project"]')).toBeChecked();
    await choices.locator('[data-layout="tab"]').click();
    await expect(choices.locator('input[value="tab"]')).toBeChecked();
    await expect(html).toHaveAttribute('data-layout', 'tab');
    expect(await page.evaluate(() => JSON.parse(localStorage.getItem('atm-dashboard') ?? '{}').layout)).toBe('tab');
    // The page it was on stays
    await expect(page).toHaveURL(new RegExp(`/projects/${tasksServer.projectId}/kanban`));
    await page.keyboard.press('Escape');

    // A reload (the app restores its kept tabs, whatever the page): the choice is kept
    await page.reload();
    await expect(html).toHaveAttribute('data-layout', 'tab');
    await page.locator('#settings-btn').click();
    await expect(page.locator('#settings-overlay')).toHaveClass(/open/);
    await expect(page.locator('#settings-sheet #layout-control input[value="tab"]')).toBeChecked();
    await page.locator('#settings-sheet #layout-control [data-layout="project"]').click();
    await expect(html).toHaveAttribute('data-layout', 'project');
  });

  // ATM-804 (docs/tab-focused-layout-design.md §4): project-focused is the webapp's page in each tab. In WebKit too:
  // the tab's line and the item tabs are laid out anew
  test(
    'project-focused: no sidebar; the item tabs, the tab’s project with its chevron; + opens All projects',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp({ layout: 'project' });
      tasksServer.use('standard');
      // A second project: the chooser offers All Projects (ATM-904)
      tasksServer.addProject('second', 'minimal', 'Second Project');
      await page.goto(`/projects/${tasksServer.projectId}/kanban`);
      await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
      // No sidebar, rail or toggle
      for (const id of ['#app-sidebar', '#app-sidebar-rail', '#app-sidebar-toggle'])
        await expect(page.locator(id), id).toHaveCount(0);
      // The project's views as one row of tabs (ATM-902), Kanban chosen; a click opens another, in this tab
      await expect(page.locator('.view-tabs .view-tab')).toHaveText([
        'Kanban',
        'Task List',
        'Dependencies',
        'Overview',
        'Inbox',
        'Code Reviews',
        'Documents',
        'Timeline',
        'Progress',
        'Agents',
      ]);
      await expect(page.locator('#tab-kanban')).toHaveAttribute('aria-selected', 'true');
      await page.locator('#tab-progress').click();
      await expect(page).toHaveURL(new RegExp(`/projects/${tasksServer.projectId}/progress`));
      // The tab's project, with the chevron: All projects chosen there changes this tab
      await expect(page.locator('#in-tab-scope-name')).toHaveText('Standard Project');
      const strip = page.locator('.title-bar-tab');
      await expect(strip).toHaveCount(1);
      await page.locator('#in-tab-scope #project-selector').click();
      await page.locator('#project-option-overview').click();
      await expect(page).toHaveURL(/\/projects$/);
      await expect(strip).toHaveCount(1);
      await expect(page.locator('#in-tab-scope-name')).toHaveText('All projects');
      await expect(page.locator('.view-tabs .view-tab')).toHaveText([
        'Overview',
        'Kanban',
        'Task List',
        'Code Reviews',
        'Timeline',
        'Progress',
        'Agents',
      ]);
      // + (and ⌘T, File ▸ New Tab): a tab on All projects' Overview, not the chooser, at the end of the strip
      await page.locator('#in-tab-scope #project-selector').click();
      await page.locator(`#project-option-${tasksServer.projectId}`).click();
      await expect(page).toHaveURL(new RegExp(`/projects/${tasksServer.projectId}(\\?|$)`));
      await page.locator('#app-tab-new').click();
      await expect(strip).toHaveCount(2);
      await expect(page).toHaveURL(/\/projects$/);
      await expect(page.locator('#dashboard-title')).toHaveText('All - Overview');
      await tasksServer.chooseMenu({ kind: 'new_tab' });
      await expect(strip).toHaveCount(3);
      await expect(page).toHaveURL(/\/projects$/);
      // View ▸ Show Sidebar does nothing: there is none
      await tasksServer.chooseMenu({ kind: 'toggle_sidebar' });
      await expect(page.locator('#app-sidebar')).toHaveCount(0);
    },
  );

  test('switching layouts redraws the window: the sidebar, or the tab’s chevron; the page’s tabs in both (ATM-902)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'project' });
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    await expect(page.locator('.view-tabs')).toBeVisible();
    await tasksServer.chooseMenu({ kind: 'settings' });
    await page.locator('#settings-sheet #layout-control [data-layout="tab"]').click();
    await page.keyboard.press('Escape');
    await expect(page.locator('#app-sidebar')).toBeVisible();
    await expect(page.locator('.view-tabs')).toBeVisible();
    await expect(page.locator('#in-tab-scope')).toHaveCount(0);
    // The same page, in the same tab
    await expect(page).toHaveURL(new RegExp(`/projects/${tasksServer.projectId}/kanban`));
    await expect(page.locator('#app-sidebar [role="tab"]:not(#app-sidebar-projects *)')).toHaveCount(1);
    await expect(page.locator('.title-bar-tab')).toHaveCount(0);
    await tasksServer.chooseMenu({ kind: 'settings' });
    await page.locator('#settings-sheet #layout-control [data-layout="project"]').click();
    await page.keyboard.press('Escape');
    await expect(page.locator('#app-sidebar')).toHaveCount(0);
    await expect(page.locator('.view-tabs')).toBeVisible();
    await expect(page.locator('#in-tab-scope-name')).toHaveText('Standard Project');
  });

  // ATM-809 (docs/tab-focused-layout-design.md §5.2, §8.2): tab-focused, a click opens a page in the tab, as a link in
  // a browser; project-focused, the details and the viewer over the page, as the webapp
  for (const layout of ['tab', 'project'] as const) {
    test(`${layout}-focused: a card and a document open ${layout === 'tab' ? 'their own page in the tab' : 'over the page'}; Back returns to the board (ATM-809)`, async ({
      page,
      tasksServer,
    }) => {
      await tasksServer.asApp({ layout });
      tasksServer.setDocument(projectDocument('docs/design.md', '# The design\n'));
      tasksServer.use('standard');
      tasksServer.link(`/projects/${tasksServer.projectId}/kanban`);
      await page.goto('/');
      const card = page.locator('#kanban .kanban-card').first();
      const id = (await card.getAttribute('data-id'))!;
      await card.click();
      if (layout === 'tab') {
        await expect(page.locator('#task-page')).toBeVisible();
        await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/tasks/${id}$`));
        await expect(page.locator('#detail-overlay')).not.toHaveClass(/open/);
      } else {
        await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
        await expect.poll(() => addressOf(page)).toContain(`task=${id}`);
        await expect(page.locator('#task-page')).toHaveCount(0);
      }
      await tasksServer.chooseMenu({ kind: 'back' });
      await expect(page.locator('#kanban')).toBeVisible();
      await expect(page.locator('#detail-overlay')).not.toHaveClass(/open/);

      // A document from the Documents page (a link while the app runs: a tab of its own)
      await tasksServer.pushLink(`/projects/${tasksServer.projectId}/documents`);
      await page.locator('[data-folder="docs"]').click();
      await page.locator('[data-path="docs/design.md"]').click();
      if (layout === 'tab') {
        await expect(page.locator('#doc-page')).toBeVisible();
        await expect.poll(() => addressOf(page)).toMatch(/\/documents\/docs\/design\.md$/);
        await expect(page.locator('#doc-viewer')).toHaveCount(0);
      } else {
        await expect(page.locator('#doc-viewer')).toBeVisible();
        await expect.poll(() => addressOf(page)).toContain('doc=docs');
      }
      await tasksServer.chooseMenu({ kind: 'back' });
      await expect(page.locator('#documents-list')).toBeVisible();
      await expect(page.locator('#doc-page, #doc-viewer')).toHaveCount(0);
    });
  }

  test('the web has no layout setting, and is project-focused whatever the app chose', async ({
    page,
    tasksServer,
  }) => {
    await page.addInitScript(() => localStorage.setItem('atm-dashboard', JSON.stringify({ layout: 'tab' })));
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('data-layout', 'project');
    await page.locator('#settings-btn').click();
    await expect(page.locator('#theme-select')).toBeVisible();
    await expect(page.locator('#layout-control')).toHaveCount(0);
  });

  // In WebKit too, the app's engine on macOS: the tab chooser's list was clipped by the tabs' strip (ATM-684)
  test(
    'the title bar (T-513): on macOS the system’s buttons and menu bar; elsewhere the page draws them',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp();
      tasksServer.use('standard');
      await page.goto('/');
      // One row: the tab, labeled with the project's name, and a +; the page's header, its subtitle, Filters and the
      // charts are inside the tab, under it, without a second title
      // Its title: the scope and the item, the Overview the landing page opens on (ATM-754)
      await expect(page.locator('#app-titlebar .title-bar-tab.selected #dashboard-title')).toHaveText(
        'Standard Project - Overview',
      );
      await expect(page.locator('#dashboard-title')).toHaveCount(1);
      await expect(page.locator('#app-tab-new')).toBeVisible();
      await expect(page.locator('#app-titlebar [role="tab"]')).toHaveCount(1);
      await expect(page.locator('#app-titlebar .view-tab')).toHaveCount(0);
      // No project chooser in the tab's label (ATM-753): project-focused, it is on the tab's line, under the bar
      // (ATM-804); no reload button or version chip
      await expect(page.locator('#app-titlebar #project-selector')).toHaveCount(0);
      await expect(page.locator('#in-tab-scope #project-selector')).toBeVisible();
      // Search and Filters inside the tab, on the subtitle's line, before it; not in the title bar
      await expect(page.locator('.topbar.in-tab .in-tab-row #filters')).toBeVisible();
      await expect(page.locator('#app-titlebar #filters')).toHaveCount(0);
      expect(
        await page.evaluate(() => {
          const box = (s: string) => document.querySelector(s)!.getBoundingClientRect();
          const filters = box('.in-tab-row #filters');
          const subtitle = box('.in-tab-row #subtitle');
          return (
            filters.right <= subtitle.left &&
            Math.abs(filters.top + filters.height / 2 - (subtitle.top + subtitle.height / 2)) < 4
          );
        }),
      ).toBe(true);
      // The Filters button is its icon (its name stays for screen readers), and its popup opens inside the window
      await expect(page.locator('#filters-toggle')).toHaveAccessibleName(/Filters/);
      expect(
        await page.locator('#filters-toggle .filters-label').evaluate((e) => e.getBoundingClientRect().width),
      ).toBe(1);
      await page.locator('#filters-toggle').click();
      await expect(page.locator('.filter-panel')).toBeVisible();
      expect(
        await page.locator('.filter-panel').evaluate((e) => e.getBoundingClientRect().left),
      ).toBeGreaterThanOrEqual(0);
      await page.keyboard.press('Escape');
      await expect(page.locator('.topbar.in-tab #subtitle')).toContainText('tasks');
      await expect(page.locator('#reload-btn')).toHaveCount(0);
      await expect(page.locator('#version-chip')).toHaveCount(0);
      await expect(page.locator('#window-buttons')).toHaveCount(0);
      await expect(page.locator('#app-menus')).toHaveCount(0);
      await openView(page, 'list');
      await expect.poll(() => addressOf(page)).toMatch(/\/list(\?|$)/);
      // A drag on the bar's free space moves the window; a double click maximizes it
      // The bar's free space: just past the +
      const free = await page.evaluate(
        () => document.querySelector('#app-tab-new')!.getBoundingClientRect().right + 16,
      );
      await page.locator('#app-titlebar').click({ position: { x: free, y: 10 } });
      await page.locator('#app-titlebar').dblclick({ position: { x: free, y: 10 } });
      expect(tasksServer.windowCalls).toContain('start_dragging');
      expect(tasksServer.windowCalls).toContain('toggle_maximize');

      // Windows and Linux: the page's window buttons and its menus
      tasksServer.windowShell = { system_menu_bar: false, system_window_buttons: false };
      tasksServer.windowCalls = [];
      await page.reload();
      await expect(page.locator('#window-buttons')).toBeVisible();
      await page.locator('#window-minimize').click();
      await page.locator('#window-close').click();
      expect(tasksServer.windowCalls).toEqual(['minimize', 'close_window']);
      await page.locator('#app-menus').getByRole('menuitem', { name: 'View' }).click();
      await page.getByRole('menuitemcheckbox', { name: /List/ }).click();
      await expect.poll(() => addressOf(page)).toMatch(/\/list(\?|$)/);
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
    const tabs = page.locator('.title-bar-tab [role="tab"]');
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    // What the switches show: the tabs' labels whenever they change, and whether the board was ever empty
    await page.evaluate(() => {
      const w = window as unknown as { __labels: string[]; __empty: boolean };
      const strip = document.querySelector('.title-bar-tabs')!;
      const labels = () =>
        [...strip.querySelectorAll('.title-bar-tab')]
          .map((t) => (t.textContent ?? '').replace(/[×\s]+/g, ' ').trim())
          .join(' | ');
      w.__labels = [labels()];
      w.__empty = false;
      new MutationObserver(() => {
        if (labels() !== w.__labels.at(-1)) w.__labels.push(labels());
        // The first project's board (the minimal one's is empty in its active sprint, as it should be)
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

    // A project not shown yet: loaded; its tab keeps its name (the workspace's, then its own: the same here)
    const asked = tasksServer.projectTaskRequests;
    await tabs.nth(1).click();
    await expect(page.locator('#dashboard-title')).toHaveText(/^Minimal Project - /);
    await expect.poll(() => tasksServer.projectTaskRequests).toBeGreaterThan(asked);
    await expect(page.locator('#kanban')).toContainText('To Do');
    // Back to the first: shown from what was kept, before any answer, so its board is never empty
    const loads = tasksServer.projectTaskRequests;
    await tabs.nth(0).click();
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    expect((await seen()).__empty).toBe(false);
    // Its load still asks (a change since would show), and finds nothing new
    await expect.poll(() => tasksServer.projectTaskRequests).toBeGreaterThan(loads);
    // The labels never changed, and the window's title went only to each project's name: never "Task Dashboard"
    expect((await seen()).__labels).toEqual(['Standard Project - Tasks | Minimal Project - Tasks']);
    expect(tasksServer.windowTitles.slice(titles)).not.toContain('Task Dashboard');
  });

  test('more tabs than fit scroll in their own strip, with ‹ ›; the window buttons and the page stay put (ATM-605)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.windowShell = { system_menu_bar: true, system_window_buttons: false };
    tasksServer.use('standard');
    const board = `/projects/${tasksServer.projectId}/kanban`;
    tasksServer.restoredTabs = { addresses: Array.from({ length: 12 }, () => board), active: 11 };
    await page.setViewportSize({ width: 1000, height: 700 });
    await page.goto('/');
    await expect(page.locator('.title-bar-tab [role="tab"]')).toHaveCount(12);
    const scroller = page.locator('.title-bar-tabs-scroller');
    const left = page.getByRole('button', { name: 'Tabs to the left' });
    const right = page.getByRole('button', { name: 'Tabs to the right' });
    const state = () =>
      page.evaluate(() => {
        const bar = document.querySelector('#app-titlebar')!;
        const strip = document.querySelector('.title-bar-tabs-scroller')!;
        const buttons = document.querySelector('#window-buttons')!.getBoundingClientRect();
        return {
          barFits: bar.scrollWidth <= bar.clientWidth,
          buttonsIn: buttons.right <= window.innerWidth && buttons.left > 0,
          pageX: document.scrollingElement!.scrollLeft,
          pageY: document.scrollingElement!.scrollTop,
          strip: strip.scrollLeft,
        };
      });
    // The last tab, active, is in view: the strip at its end, only ‹ to press; the bar fits the window
    await expect(left).toBeEnabled();
    await expect(right).toBeDisabled();
    const atEnd = await state();
    expect(atEnd).toMatchObject({ barFits: true, buttonsIn: true, pageX: 0 });
    expect(atEnd.strip).toBeGreaterThan(0);
    // The wheel over the strip scrolls it, and only it
    await scroller.hover();
    await page.mouse.wheel(0, -400);
    await expect.poll(async () => (await state()).strip).toBeLessThan(atEnd.strip);
    expect(await state()).toMatchObject({ pageX: 0, pageY: atEnd.pageY, buttonsIn: true });
    // ‹ to the start, then › away from it
    await page.mouse.wheel(0, -10_000);
    await expect(left).toBeDisabled();
    await expect.poll(async () => (await state()).strip).toBe(0);
    await right.click();
    await expect.poll(async () => (await state()).strip).toBeGreaterThan(0);
    await expect(left).toBeEnabled();
    // Scrolled to the end, then the last tabs closed one by one (ATM-639): while the rest overflow, the strip keeps its
    // room, the last tab at its end; once they fit (two, here), all of them shown, unscrolled, and no arrows
    await scroller.hover();
    await page.mouse.wheel(0, 10_000);
    await expect(right).toBeDisabled();
    const room = await scroller.evaluate((el) => el.clientWidth);
    const geometry = () =>
      scroller.evaluate((el) => ({
        width: el.clientWidth,
        scrolled: el.scrollLeft,
        fits: el.scrollWidth <= el.clientWidth + 1,
        gap: Math.round(el.getBoundingClientRect().right - el.lastElementChild!.getBoundingClientRect().right),
      }));
    for (let open = 11; open >= 2; open--) {
      const tab = page.locator('.title-bar-tab').last();
      await tab.hover();
      await tab.locator('.title-bar-tab-close').click();
      await expect(page.locator('.title-bar-tab')).toHaveCount(open);
      if (open > 2) expect(await geometry(), `${open} tabs`).toMatchObject({ width: room, fits: false, gap: 0 });
    }
    await expect(left).toHaveCount(0);
    await expect(right).toHaveCount(0);
    expect(await geometry()).toMatchObject({ fits: true, scrolled: 0 });
    // Fewer tabs, all fitting: no arrows
    tasksServer.restoredTabs = { addresses: [board, board], active: 0 };
    await page.reload();
    await expect(page.locator('.title-bar-tab [role="tab"]')).toHaveCount(2);
    await expect(left).toHaveCount(0);
    await expect(right).toHaveCount(0);
    await expect(page.locator('#app-tab-more')).toHaveCount(0);
  });

  // ATM-688 (Hakan): the bar's line runs under every tab but the selected one, which joins the page under it. The tab
  // covers the line's pixel with the page's background; the tabs' scroller (ATM-605) clipped that pixel away
  test('the selected tab has no line under it; the others do', { tag: '@webkit' }, async ({ page, tasksServer }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    const board = `/projects/${tasksServer.projectId}/kanban`;
    tasksServer.restoredTabs = { addresses: [board, board, board], active: 1 };
    await page.goto('/');
    await expect(page.locator('.title-bar-tab [role="tab"]')).toHaveCount(3);
    const seen = await page.evaluate(() => {
      const bar = document.querySelector('#app-titlebar')!.getBoundingClientRect();
      const strip = document.querySelector('.title-bar-tabs-scroller')!.getBoundingClientRect();
      const tabs = [...document.querySelectorAll<HTMLElement>('.title-bar-tab')];
      const page = getComputedStyle(document.body).getPropertyValue('--bg');
      return {
        // The strip holds the line's row (it is the bar's last pixel)
        stripReachesLine: strip.bottom >= bar.bottom - 0.5,
        tabs: tabs.map((t) => ({
          selected: t.classList.contains('selected'),
          coversLine: t.getBoundingClientRect().bottom >= bar.bottom - 0.5,
          background: getComputedStyle(t).backgroundColor,
        })),
        page,
      };
    });
    expect(seen.stripReachesLine).toBe(true);
    const selected = seen.tabs.find((t) => t.selected)!;
    const others = seen.tabs.filter((t) => !t.selected);
    // The selected tab reaches over the line, opaque; the others leave it showing through
    expect(selected.coversLine).toBe(true);
    expect(selected.background).not.toBe('rgba(0, 0, 0, 0)');
    for (const t of others) expect(t.background).toBe('rgba(0, 0, 0, 0)');
    // What is drawn there, under the selected tab's middle: the tab (its page color), not the bar
    const at = await page.evaluate(() => {
      const bar = document.querySelector('#app-titlebar')!.getBoundingClientRect();
      const tab = document.querySelector('.title-bar-tab.selected')!.getBoundingClientRect();
      const hit = document.elementFromPoint(tab.left + 8, bar.bottom - 0.5);
      return hit?.closest('.title-bar-tab.selected') !== null;
    });
    expect(at).toBe(true);
  });

  // ATM-685 (Hakan): when the tabs don't all fit, More ⌄ lists those out of view; one chosen there is shown, scrolled
  // into view. In WebKit too, the app's engine on macOS
  test(
    'More ⌄ lists the tabs out of view; one chosen is shown, in view',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp();
      tasksServer.windowShell = { system_menu_bar: true, system_window_buttons: false };
      tasksServer.use('standard');
      tasksServer.addProject('second', 'minimal', 'Second Project');
      const board = `/projects/${tasksServer.projectId}/kanban`;
      // The first tab is the other project's, the last (active, in view) one of eleven boards
      tasksServer.restoredTabs = {
        addresses: ['/projects/second', ...Array.from({ length: 11 }, () => board)],
        active: 11,
      };
      await page.setViewportSize({ width: 1000, height: 700 });
      await page.goto('/');
      await expect(page.locator('.title-bar-tab [role="tab"]')).toHaveCount(12);
      const more = page.locator('#app-tab-more');
      await expect(more).toBeVisible();
      // It sits in the bar, which still fits the window
      expect(
        await page.evaluate(() => {
          const bar = document.querySelector('#app-titlebar')!;
          return bar.scrollWidth <= bar.clientWidth;
        }),
      ).toBe(true);
      await more.click();
      const items = page.locator('#app-tab-more-menu .title-bar-tabs-menu-item');
      await expect(items.first()).toHaveText(/^Second Project - /);
      // Only those out of view: the active one is in view, so it isn't listed
      const listed = await items.evaluateAll((els) => els.map((e) => e.getAttribute('data-tab')));
      const active = await page.locator('.title-bar-tab.selected [role="tab"]').getAttribute('id');
      expect(listed).not.toContain(active!.replace('app-tab-', ''));
      // Over the page, so a real click reaches it (it was under the page's subtitle at first)
      await items.first().click({ timeout: 5000 });
      await expect(page.locator('#dashboard-title')).toHaveText(/^Minimal Project - /);
      // Shown, and scrolled into view: wholly inside the strip
      const first = page.locator('.title-bar-tab').first();
      await expect(first).toHaveClass(/selected/);
      await expect
        .poll(() =>
          page.evaluate(() => {
            const strip = document.querySelector('.title-bar-tabs-scroller')!.getBoundingClientRect();
            const tab = document.querySelector('.title-bar-tab')!.getBoundingClientRect();
            return tab.left >= strip.left - 1 && tab.right <= strip.right + 1;
          }),
        )
        .toBe(true);
      // Now the last tabs are out of view: the menu lists them, not the first
      await more.click();
      await expect(items.first()).not.toHaveText(/^Minimal Project - /);
      await page.keyboard.press('Escape');
    },
  );

  // ATM-700 (docs/tabs-and-navigation-design.md §4.2): a question stays on its tab; the app's own stay above every tab
  // ATM-830 (Hakan, CR-228): tab-focused, a review's title row is up in the title bar, its buttons drawn whole
  test('tab-focused, a review’s title and decisions are in the title bar: Approve whole, Poke just left of it', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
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
    const approve = bar.locator('#review-approve');
    await expect(approve).toBeVisible();
    await expect(bar.locator('#dashboard-title')).toHaveCount(0);
    // Drawn as the page draws it: a button with its padding and corners, whole inside the bar
    await expect(approve).not.toHaveCSS('border-top-left-radius', '0px');
    const [a, b] = [(await approve.boundingBox())!, (await bar.boundingBox())!];
    expect(a.y).toBeGreaterThanOrEqual(b.y);
    expect(a.y + a.height).toBeLessThanOrEqual(b.y + b.height);
    expect(a.width).toBeGreaterThan(60);
    // Poke, when there is one, right before it
    const poke = bar.locator('#review-poke');
    if (await poke.count()) {
      const p = (await poke.boundingBox())!;
      expect(a.x - (p.x + p.width)).toBeGreaterThanOrEqual(0);
      expect(a.x - (p.x + p.width)).toBeLessThanOrEqual(24);
    }
  });

  // ATM-863 (inbox IN-20): tab-focused, the Submit review form opened from the title bar closed again at once
  test('tab-focused, the Submit review form opened from the title bar stays open until it is used @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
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
    await bar.getByRole('button', { name: 'Other decisions' }).click();
    const form = page.locator('section.review-submit[aria-label="Submit"]');
    await expect(form).toBeVisible();
    // Drawn at the page's top level, not inside the title bar that holds its button: the app drew none of it there
    await expect(bar.locator('section.review-submit')).toHaveCount(0);
    // Its free space is the form's, not the bar's: a press on its heading drags no window (on macOS a drag takes the
    // mouse-up from the page), and the form stays
    const drags = () => tasksServer.windowCalls.filter((c) => c === 'start_dragging').length;
    const dragsBefore = drags();
    await form.locator('.review-submit-title').click();
    await expect(form).toBeVisible();
    expect(drags()).toBe(dragsBefore);
    // Still there a moment later, and its summary box takes typing
    await page.waitForTimeout(300);
    await expect(form).toBeVisible();
    await page.locator('#review-summary-body').fill('Looks good');
    await expect(page.locator('#review-summary-body')).toHaveValue('Looks good');
    await expect(form).toBeVisible();
    // An agent's reply arrives meanwhile (the page as atm then serves it, asked again): the form and its text stay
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
    // Visible to the eye: inside the window, under the bar, not clipped away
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
    // Under its button, at its right edge
    const toggleBox = (await bar.getByRole('button', { name: 'Other decisions' }).boundingBox())!;
    expect(box.y).toBeGreaterThanOrEqual(toggleBox.y + toggleBox.height);
    expect(Math.abs(box.x + box.width - (toggleBox.x + toggleBox.width))).toBeLessThanOrEqual(2);
    // A click outside it closes it
    await page.mouse.click(box.x - 40, box.y + box.height + 40);
    await expect(form).toHaveCount(0);
  });

  // ATM-890 (inbox IN-29): a frozen tab stays as it is; a link followed in it opens in a new tab, shown. Tab-focused
  // only: project-focused has no freezing (ATM-892)
  for (const layout of ['tab'] as const)
    test(`a frozen board tab: a card’s review link and a task page open in new tabs, shown; its own controls change it in place (${layout}-focused) @webkit`, async ({
      page,
      tasksServer,
    }) => {
      await tasksServer.asApp({ layout });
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
      // Frozen by its snowflake (shown on hover)
      const row =
        layout === 'tab'
          ? page.locator('.app-sidebar-tab:not(.app-sidebar-row)').first()
          : page.locator('.title-bar-tab').first();
      await row.hover();
      await row.locator(layout === 'tab' ? '.app-sidebar-tab-freeze' : '.title-bar-tab-freeze').click();
      const flake = row.locator(layout === 'tab' ? '.app-sidebar-tab-freeze' : '.title-bar-tab-freeze');
      await expect(flake).toHaveAttribute('aria-pressed', 'true');
      // Kept shown while frozen, the pointer elsewhere
      await page.locator('#app-main').hover();
      await expect(flake).toBeVisible();
      // Its own controls: the List view, then back to the Board, in place
      await tasksServer.chooseMenu({ kind: 'show_list' });
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/projects/${tasksServer.projectId}/list`));
      await tasksServer.chooseMenu({ kind: 'show_kanban' });
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
      await expect(tabs).toHaveCount(1);
      // A card's review link: a new tab, shown; the board tab where it was
      await page.locator('.kanban-card[data-id="T-004"] .card-review .review-link').click();
      await expect(tabs).toHaveCount(2);
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/projects/${tasksServer.projectId}/reviews/CR-2`));
      await tabs.nth(0).click();
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
      await expect(page.locator('#panel-kanban')).toBeVisible();
      // A card: its task page, in a new tab
      await page.locator('#kanban .kanban-card[data-id="T-001"]').click();
      await expect(tabs).toHaveCount(3);
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/tasks/T-001`));
      // The Progress popup's Progress tab (CR-269): another page, a new tab, shown; the frozen board where it was
      const panel = page.locator('#progress-panel');
      await tabs.nth(0).click();
      await page.locator('#progress-card').click();
      await panel.locator('.go-to-link[data-go="progress"]').click();
      await expect(tabs).toHaveCount(4);
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`/projects/${tasksServer.projectId}/progress`));
      await tabs.nth(0).click();
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
      // Unfrozen (right-click ▸ Unfreeze): a link moves the tab again
      await tabs.nth(0).click();
      await tabs.nth(0).click({ button: 'right' });
      await page.locator('#app-context-menu [data-item="unfreeze"]').click();
      const before = await tabs.count();
      await page.keyboard.press('Escape');
      await page.locator('.kanban-card[data-id="T-004"] .card-review .review-link').click();
      await expect.poll(() => addressOf(page)).toMatch(/\/reviews\/CR-2/);
      await expect(tabs).toHaveCount(before);
      // Frozen again, the Progress popup's In progress on the board shown (CR-269): a filter on the page, so in place.
      // Last, as the filters are still the project's (ATM-894 makes them the tab's)
      await tasksServer.chooseMenu({ kind: 'back' });
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
      await tabs.nth(0).click({ button: 'right' });
      await page.locator('#app-context-menu [data-item="freeze"]').click();
      await page.locator('#progress-card').click();
      await panel.locator('.go-to-link[data-go="active"]').click();
      await expect(page.locator('#kanban .kanban-card')).toHaveCount(1);
      await expect(tabs).toHaveCount(before);
      await expect(tabs.nth(0)).toHaveAttribute('aria-selected', 'true');
      // The Overview's status counts: the List, another page, a new tab, shown; the frozen Overview where it was
      // (the Overview from the frozen board is another page: a new tab of its own, beside it, frozen in turn)
      await tasksServer.chooseMenu({ kind: 'show_project' });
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

  // ATM-892 (docs/tab-focused-layout-design.md §4, §7): project-focused, roughly one tab per project, no pinning or
  // freezing; the tabs are tab-focused's, its pins and freezes hidden, not lost
  test('project-focused: pinned, frozen tabs show as plain tabs; no Pin, Freeze or Duplicate; a project’s tab is reused @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
    tasksServer.addProject('second', 'minimal', 'Second Project');
    const data = loadFixture('standard');
    Object.assign(
      data.tasks.find((t) => t.id === 'T-004')!,
      {
        status: 'in_review',
        code_reviews: [{ id: 'r2', ref: 'CR-2' }],
      },
    );
    tasksServer.use(data);
    tasksServer.setDocument(projectDocument('README.md', '# Read me\n'));
    const board = `/projects/${tasksServer.projectId}/kanban`;
    tasksServer.restoredTabs = { addresses: [board, '/projects/second/kanban'], active: 0 };
    await page.goto('/');
    await expect(page.locator('#panel-kanban')).toBeVisible();
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    const menu = page.locator('#app-context-menu');
    // Tab-focused: the board pinned and frozen
    await tabs.nth(0).click({ button: 'right' });
    await menu.locator('[data-item="pin"]').click();
    await tabs.nth(0).click({ button: 'right' });
    await menu.locator('[data-item="freeze"]').click();
    await expect(page.locator('#app-sidebar-pinned .app-sidebar-tab-freeze.on')).toHaveCount(1);
    const layoutTo = async (layout: 'project' | 'tab') => {
      await tasksServer.chooseMenu({ kind: 'settings' });
      await page.locator(`#settings-sheet #layout-control [data-layout="${layout}"]`).click();
      await page.keyboard.press('Escape');
    };

    // Project-focused: two plain tabs, titled, no snowflake
    await layoutTo('project');
    const strip = page.locator('.title-bar-tab');
    await expect(strip).toHaveCount(2);
    await expect(strip.nth(0)).not.toHaveClass(/compact/);
    await expect(strip.nth(0).locator('#dashboard-title')).toHaveText('Standard Project - Tasks');
    await expect(strip.nth(0).locator('#dashboard-title')).toBeVisible();
    await expect(page.locator('.title-bar-tab-freeze')).toHaveCount(0);
    // Its right-click: no pinning, freezing or duplicating
    await tabs.nth(0).click({ button: 'right' });
    await expect(menu.locator('[data-item="new-tab"]')).toBeVisible();
    await expect(menu.locator('[data-item="unpin"], [data-item="unfreeze"], [data-item="duplicate"]')).toHaveCount(0);
    await page.keyboard.press('Escape');
    // Not frozen here: a card's review link moves the tab, in place
    await page.locator('.kanban-card[data-id="T-004"] .card-review .review-link').click();
    await expect.poll(() => addressOf(page)).toMatch(/\/reviews\/CR-2/);
    await expect(tabs).toHaveCount(2);
    await tasksServer.chooseMenu({ kind: 'back' });
    await expect(page.locator('#panel-kanban')).toBeVisible();
    // ⌘-click a card of its own project: in this tab (its details over the board), no new tab
    await page.locator('.kanban-card[data-id="T-001"] .card-link').click({ modifiers: ['ControlOrMeta'] });
    await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
    await expect(tabs).toHaveCount(2);
    await page.keyboard.press('Escape');
    // The chevron to a project that has a tab: that tab, shown; no third one
    await page.locator('#in-tab-scope #project-selector').click();
    await page.locator('#project-option-second').click();
    await expect(tabs.nth(1)).toHaveAttribute('aria-selected', 'true');
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#dashboard-title')).toHaveText(/^Minimal Project - /);
    // A review from outside (a deep link, CR-270): its project's tab, shown, at the review; no tab of its own
    await tasksServer.pushLink(`/projects/${tasksServer.projectId}/reviews/CR-2`);
    await expect(tabs.nth(0)).toHaveAttribute('aria-selected', 'true');
    await expect.poll(() => addressOf(page)).toMatch(/\/reviews\/CR-2/);
    await expect(tabs).toHaveCount(2);
    // A document ⌘-clicked on the Documents page: in the project's tab, the viewer over the page (from the board: the
    // review's page has no item tabs)
    await tasksServer.chooseMenu({ kind: 'back' });
    await page.locator('#tab-documents').click();
    await page.locator('[data-path="README.md"]').click({ modifiers: ['ControlOrMeta'] });
    await expect.poll(() => addressOf(page)).toMatch(/\/documents\?(.*&)?doc=README\.md/);
    await expect(page.locator('#doc-viewer')).toBeVisible();
    await expect(tabs).toHaveCount(2);
    await page.keyboard.press('Escape');

    // Back in tab-focused: still pinned and frozen, where project-focused left it (its Documents)
    await layoutTo('tab');
    await expect(page.locator('#app-sidebar-pinned .app-sidebar-name')).toHaveText(['Standard Project - Documents']);
    await expect(page.locator('#app-sidebar-pinned .app-sidebar-tab-freeze.on')).toHaveCount(1);
  });

  // ATM-894: the filters and the search are the tab's, in its address: two tabs of one project never share them
  test('tab-focused, two tabs of one project keep their own filters and search; the Progress popup’s link carries its filter @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
    tasksServer.use('standard');
    const id = tasksServer.projectId;
    tasksServer.restoredTabs = { addresses: [`/projects/${id}/kanban`, `/projects/${id}/list`], active: 0 };
    await page.goto('/');
    await expect(page.locator('#panel-kanban')).toBeVisible();
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    const chips = page.locator('.filter-chip');
    // The first tab: Type Feature and a search
    await page.locator('#task-search').fill('editor');
    await page.locator('#filters-toggle').click();
    await page.locator('.filter-btn[data-filter="type"][data-value="feature"]').click();
    await page.keyboard.press('Escape');
    await expect.poll(() => addressOf(page)).toMatch(/type=feature&q=editor/);
    // The second: nothing of it; a filter of its own
    await tabs.nth(1).click();
    await expect(page.locator('#panel-list')).toBeVisible();
    await expect(chips).toHaveCount(0);
    await expect(page.locator('#task-search')).toHaveValue('');
    await page.locator('#filters-toggle').click();
    await page.locator('.filter-btn[data-filter="type"][data-value="bugfix"]').click();
    await expect(chips).toHaveText(['Type: Bugfix']);
    // Back to the first: its own, untouched
    await tabs.nth(0).click();
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await expect(chips).toHaveText(['Type: Feature']);
    await expect(page.locator('#task-search')).toHaveValue('editor');
    // The Progress popup's In progress, ⌘-clicked: a tab of its own, with the filter in it
    await page.locator('#progress-card').click();
    await page.locator('#progress-panel .go-to-link[data-go="active"]').click({ modifiers: ['ControlOrMeta'] });
    await expect(tabs).toHaveCount(3);
    await tabs.nth(1).click();
    await expect.poll(() => addressOf(page)).toMatch(/\/kanban\?sprint=all&status=in_progress/);
    await expect(chips).toHaveText(['Status: In Progress']);
    // And the first still its own
    await tabs.nth(0).click();
    await expect(chips).toHaveText(['Type: Feature']);
  });

  // ATM-889 (inbox IN-28): Reopen Closed Tab (⇧⌘T), the last closed first, where it was, with its history
  for (const layout of ['project', 'tab'] as const)
    test(`Reopen Closed Tab brings back closed tabs in turn, where they were, with their Back (${layout}-focused)`, async ({
      page,
      tasksServer,
    }) => {
      await tasksServer.asApp({ layout });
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
      // The list tab moves on to its board: a step in its own history
      await tasksServer.chooseMenu({ kind: 'show_kanban' });
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/kanban`));
      const before = await titles();
      // Close it, then the last tab
      await tasksServer.chooseMenu({ kind: 'close_tab' });
      await expect(tabs).toHaveCount(2);
      await tabs.nth(1).click();
      await tasksServer.chooseMenu({ kind: 'close_tab' });
      await expect(tabs).toHaveCount(1);
      // ⇧⌘T: the last closed first, then the one before, each where it was and shown
      await tasksServer.chooseMenu({ kind: 'reopen_closed_tab' });
      await expect(tabs).toHaveCount(2);
      await expect(page.locator('#dashboard-title')).toHaveText(/^Minimal Project - /);
      await tasksServer.chooseMenu({ kind: 'reopen_closed_tab' });
      await expect(tabs).toHaveCount(3);
      expect(await titles()).toEqual(before);
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/kanban`));
      // With its own Back: to the list it was on
      await tasksServer.chooseMenu({ kind: 'back' });
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/list`));
      // Close Other Tabs, then ⇧⌘T: the others back, the last closed first
      await tabs.nth(0).click({ button: 'right' });
      await page.locator('#app-context-menu [data-item="close-others"]').click();
      await expect(tabs).toHaveCount(1);
      await tasksServer.chooseMenu({ kind: 'reopen_closed_tab' });
      await tasksServer.chooseMenu({ kind: 'reopen_closed_tab' });
      await expect(tabs).toHaveCount(3);
      // Nothing left to reopen: nothing happens
      await tasksServer.chooseMenu({ kind: 'reopen_closed_tab' });
      await expect(tabs).toHaveCount(3);
    });

  // ATM-887 (inbox IN-26): every page has the status bar, the review's too, at the window's bottom
  for (const layout of ['project', 'tab'] as const)
    test(`every page has the status bar at the window’s bottom, a review’s too (${layout}-focused) @webkit`, async ({
      page,
      tasksServer,
    }) => {
      await tasksServer.asApp({ layout });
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
        '/new',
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
      // The review fills the window down to the bar: nothing scrolls
      await expect(page.locator('#review-page')).toBeVisible();
      expect(await page.evaluate(() => document.scrollingElement!.scrollHeight - innerHeight)).toBeLessThanOrEqual(1);
    });

  // ATM-886 (inbox IN-27): the review opened with nothing open (Approve and its ▾), then a comment drafted on it: Approve
  // is refused while it would be open, and Submit review takes the ▾'s place. Its form didn't open from there
  test('tab-focused, a draft written on the page turns Approve into Submit review, whose form opens @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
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
    await expect(bar.locator('#review-approve')).toBeVisible();
    // A comment drafted (the page as atm then serves it): Approve refused while the draft would be open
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
    const toggle = bar.locator('.review-submit-toggle');
    await expect(toggle).toBeVisible();
    await expect(bar.locator('#review-approve')).toHaveCount(0);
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

  // Tab-focused: the same review open in two tabs (project-focused keeps one tab per project, ATM-892)
  test('a Submit review form left open is there again on its tab; Settings stays open across a switch', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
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

    // Half written, then another tab shown and back: the form as it was
    await page.getByRole('button', { name: 'Other decisions' }).click();
    await page.getByLabel('Summary').fill('Half written');
    await page.locator('#app-sidebar-new').click();
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#review-page')).toHaveCount(0);
    await tabs.nth(0).click();
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    await expect(page.getByLabel('Summary')).toHaveValue('Half written');

    // The same review in the other tab is its own page: no form open there
    await tasksServer.pushLink(`/projects/${tasksServer.projectId}/reviews/CR-2`);
    await expect(tabs).toHaveCount(3);
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    await expect(page.getByLabel('Summary')).toHaveCount(0);

    // Settings is the app's: open across a switch of tab
    await tasksServer.chooseMenu({ kind: 'settings' });
    await expect(page.locator('#settings-overlay')).toHaveClass(/open/);
    // The link's tab opened right of the first; the one before it is the first, with its form
    await tasksServer.chooseMenu({ kind: 'previous_tab' });
    await expect(tabs.nth(0)).toHaveAttribute('aria-selected', 'true');
    await expect(page.locator('#settings-overlay')).toHaveClass(/open/);
    await expect(page.getByLabel('Summary')).toHaveValue('Half written');
  });

  // ATM-784 (IN-2): in the app too a decision adds nothing to the tab's history: one Back from the review to the board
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
      await expect(page.locator('.review-status')).toHaveClass(new RegExp(`status-${from}`));
      // What the app answers once it is decided
      tasksServer.setReview('CR-2', pageOf(to));
      const made = tasksServer.reviewChanges.length;
      if (decision === 'approve') await page.locator('#review-approve').click();
      else {
        await page.locator('.review-submit-anchor button[aria-expanded]').last().click();
        await page.getByRole('textbox', { name: 'Summary' }).fill('Not this way.');
        await page.locator(`[data-decision="${decision}"]`).click();
      }
      await expect.poll(() => tasksServer.reviewChanges.length).toBeGreaterThan(made);
      await expect(page.locator('.review-status')).toHaveClass(new RegExp(`status-${to}`));
      // The app's watcher then says the project and the workspace changed, as the decision changed the task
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

  test('a review opens in its project’s tab, ⌘-click too (ATM-892), labeled by it, under the window’s own title bar', async ({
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
    const tabs = page.locator('#app-titlebar [role="tab"]');
    await expect(page.locator('#review-list')).toBeVisible();
    await expect(tabs).toHaveCount(1);

    // A plain click opens it in place, as every link (ATM-686); the title bar's Back comes back to the list, the page
    // has no back button of its own in the app
    await page.locator('.review-row[data-review="CR-2"] .review-link').click();
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    await expect(tabs).toHaveCount(1);
    await expect(page.locator('.review-back')).toHaveCount(0);
    await page.locator('#app-back').click();
    await expect(page.locator('#review-list')).toBeVisible();

    // ⌘-click: project-focused keeps roughly one tab per project (ATM-892), so its own project's review opens in this
    // tab, as a plain click does (tab-focused, a tab of its own in the background: kanban.spec)
    await page.locator('.review-row[data-review="CR-2"] .review-link').click({ modifiers: ['ControlOrMeta'] });
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    await expect(tabs).toHaveCount(1);
    await expect(page.locator('.review-back')).toHaveCount(0);
    // The tab is the review's (ATM-754): its project and reference, its title on hover, the item's icon
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project - CR-2');
    await expect(page.locator('#dashboard-title')).toHaveAttribute('title', 'CR-2: Trim the names');
    // The window's own bar and sidebar toggle are there, as on every tab
    await expect(page.locator('#app-titlebar')).toBeVisible();
    // ATM-691 (Hakan): and the ⋯ at its right end, which opens Settings, the document's text size with them
    await page.locator('#app-titlebar-end #settings-btn').click();
    await expect(page.locator('#settings-overlay')).toHaveClass(/open/);
    await page.locator('#settings-sheet #doc-size-select').selectOption('large');
    await expect(page.locator('html')).toHaveAttribute('data-doc-size', 'large');
    await page.keyboard.press('Escape');
    await expect(page.locator('#settings-overlay')).not.toHaveClass(/open/);
    // The selected tab joins the review's top bar under it, in one color, as a project's tab joins its page (ATM-608)
    const colors = await page.evaluate(() => {
      const of = (selector: string) => getComputedStyle(document.querySelector(selector)!).backgroundColor;
      return { tab: of('.title-bar-tab.selected'), top: of('.review-top'), bar: of('#app-titlebar') };
    });
    expect(colors.top).toBe(colors.tab);
    expect(colors.bar).not.toBe(colors.tab);
    expect(tasksServer.httpRequests).toEqual([]);

    // From the review's tab, + : a new tab of its own on All projects (ATM-804), the review's tab left as it was, and
    // keeping its name while another is shown
    await page.locator('#app-tab-new').click();
    await expect(tabs).toHaveCount(2);
    await expect(tabs.nth(1)).toHaveAttribute('aria-selected', 'true');
    await expect(page.locator('#dashboard-title')).toHaveText('All - Overview');
    await expect.poll(() => addressOf(page)).toMatch(/^\/projects(\?|$)/);
    await expect(page.locator('#app-tab-t1-label')).toContainText('Standard Project - CR-2');
  });

  test('tabs are addresses (T-514): + opens All projects, a click goes back, × closes, the menu steps', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    tasksServer.link(`/projects/${tasksServer.projectId}/list`);
    await page.goto('/');
    const tabs = page.locator('#app-titlebar [role="tab"]');
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    await expect(tabs).toHaveCount(1);

    // + : a second tab, on All projects' Overview (ATM-804); its chevron picks a project, in this tab; Back returns
    await page.locator('#app-tab-new').click();
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#dashboard-title')).toHaveText('All - Overview');
    await expect(tabs.nth(1)).toHaveAttribute('aria-selected', 'true');
    await expect.poll(() => addressOf(page)).toBe('/projects');
    await page.locator('#in-tab-scope #project-selector').click();
    await page.locator('#project-option-second').click();
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#dashboard-title')).toHaveText(/^Minimal Project - /);
    await tasksServer.chooseMenu({ kind: 'back' });
    await expect(page.locator('#dashboard-title')).toHaveText(/^All - /);
    // The other tab keeps its project's name, and a click goes back to where it was
    await expect(page.locator('#app-tab-t1-label')).toContainText('Standard Project');
    await tabs.nth(0).click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${tasksServer.projectId}/list(\\?|$)`));

    // A link while the app runs opens in a new tab
    await tasksServer.pushLink('/projects/second/list');
    await expect(tabs).toHaveCount(3);
    await expect(page.locator('#dashboard-title')).toHaveText(/^Minimal Project - /);

    // The menu's Previous Tab, then Close Tab: the next tab takes its place
    await tasksServer.chooseMenu({ kind: 'previous_tab' });
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    await tasksServer.chooseMenu({ kind: 'close_tab' });
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#dashboard-title')).toHaveText(/^Minimal Project - /);

    // ×, on the last tab left: the window closes
    await page.locator('.title-bar-tab').nth(0).hover();
    await page.locator('.title-bar-tab-close').nth(0).click();
    await expect(tabs).toHaveCount(1);
    await page.locator('.title-bar-tab-close').nth(0).click();
    expect(tasksServer.windowCalls).toContain('close_window');
  });

  // ATM-785 (IN-3): + opens its tab at the end of the strip, whichever tab is selected; a link's beside its opener
  test('+ opens the new tab at the end of the strip, with the first tab selected', async ({ page, tasksServer }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    tasksServer.link(`/projects/${tasksServer.projectId}/list`);
    await page.goto('/');
    const tabs = page.locator('#app-titlebar [role="tab"]');
    await expect(tabs).toHaveCount(1);
    await tasksServer.pushLink('/projects/second/list');
    await tasksServer.pushLink('/board');
    await expect(tabs).toHaveCount(3);
    await tabs.nth(0).click();
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);

    await page.locator('#app-tab-new').click();
    await expect(tabs).toHaveCount(4);
    await expect(tabs.nth(3)).toHaveAttribute('aria-selected', 'true');
    await expect(page.locator('#dashboard-title')).toHaveText('All - Overview');
    // The others where they were
    await expect(page.locator('#app-tab-t1-label')).toContainText('Standard Project');
    await expect(tabs.nth(0)).toHaveAttribute('aria-selected', 'false');
  });

  // ATM-698 (docs/tabs-and-navigation-design.md §4.5): clicks as in a browser, on every card and row. Tab-focused:
  // project-focused opens its own project's items in its tab (ATM-892, above)
  test('⌘-click and a middle click on a card or row open a tab in the background; ⇧⌘-click brings it forward', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
    tasksServer.use('standard');
    tasksServer.link(`/projects/${tasksServer.projectId}/kanban`);
    await page.goto('/');
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    await expect(page.locator('#panel-kanban')).toBeVisible();
    const card = page.locator('.kanban-card[data-id="T-004"] .card-link');
    await card.click({ button: 'middle' });
    await expect(tabs).toHaveCount(2);
    await expect(tabs.nth(0)).toHaveAttribute('aria-selected', 'true');
    await card.click({ modifiers: ['ControlOrMeta', 'Shift'] });
    await expect(tabs).toHaveCount(3);
    await expect(tabs.nth(1)).toHaveAttribute('aria-selected', 'true');
    await expect.poll(() => addressOf(page)).toContain('T-004');
    // A list row's name, the same: a real link to its task
    await tabs.nth(0).click({ timeout: 5000 });
    await page.locator('#tab-list').click();
    const row = page.locator('.task-card[data-id="T-004"] a.task-name');
    await expect(row).toHaveAttribute('href', /T-004/);
    await row.click({ modifiers: ['ControlOrMeta'] });
    await expect(tabs).toHaveCount(4);
    await expect(tabs.nth(0)).toHaveAttribute('aria-selected', 'true');
    // A plain click opens it here
    await row.click();
    await expect.poll(() => addressOf(page)).toContain('T-004');
    await expect(tabs).toHaveCount(4);
  });

  // ATM-699 (docs/tabs-and-navigation-design.md §4.5): atm's own right-click menus, WebKit's turned off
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
    const tabs = page.locator('#app-titlebar [role="tab"]');
    const menu = page.locator('#app-context-menu');
    const items = menu.locator('.app-context-item');
    const item = (id: string) => menu.locator(`[data-item="${id}"]`);
    await expect(page.locator('#panel-kanban')).toBeVisible();
    const card = page.locator('.kanban-card[data-id="T-004"]');

    // A card: Open, Open in New Tab, Open in New Window, Copy Link
    // The link is the board's address as the page has it (with its Sprint filter, once written: T-323), and the task
    await expect(page).toHaveURL(/[?&]sprint=active(&|$)/);
    await card.click({ button: 'right' });
    await expect(items).toHaveText(['Open', 'Open in New Tab', 'Open in New Window', 'Copy Link']);
    await item('copy-link').click();
    await expect(menu).toBeHidden();
    await expect
      .poll(() => page.evaluate(() => navigator.clipboard.readText()))
      .toBe(`atm://projects/${tasksServer.projectId}/kanban?sprint=active&task=T-004`);
    // Open in New Tab, project-focused, on its own project: in this tab, its details over the board (ATM-892)
    await card.click({ button: 'right' });
    await item('open-tab').click();
    await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
    await expect(tabs).toHaveCount(1);
    await page.keyboard.press('Escape');
    await expect(page.locator('#detail-overlay')).not.toHaveClass(/open/);
    await card.click({ button: 'right' });
    await item('open-window').click();
    await expect.poll(() => tasksServer.openedWindows.length).toBe(1);
    expect(tasksServer.openedWindows[0]).toContain('task=T-004');
    await card.click({ button: 'right' });
    await item('open').click();
    await expect(page.locator('#detail-overlay')).toHaveClass(/open/);

    // Selected text (ATM-699, Hakan): atm's menu, not WebKit's (whose Reload isn't the app's); Copy copies it. The
    // task's description, text a reader selects
    const description = page.locator('#detail-description');
    // Rendered once CompMD has drawn it: select it then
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

    // A tab: its items, its project's workspace items before Close (ATM-845); project-focused, no Pin, Freeze or
    // Duplicate (ATM-892: tab-focused's, context-menus.test.ts). Close Other Tabs leaves it alone
    await tabs.nth(0).click({ button: 'right' });
    await expect(items).toHaveText([
      'New Tab',
      'Move to New Window',
      'Copy Link',
      /^Add to workspace/,
      /^Move to workspace/,
      'Remove from default…',
      'Close',
      'Close Other Tabs',
    ]);
    await item('new-tab').click();
    await expect(tabs).toHaveCount(2);
    await tabs.nth(0).click({ button: 'right' });
    await item('close-others').click();
    await expect(tabs).toHaveCount(1);

    // Elsewhere: Back, Forward, Reload; Back is there after a step
    await page.locator('#tab-list').click();
    await page.locator('#app-titlebar-end').click({ button: 'right' });
    await expect(items).toHaveText(['Back', 'Forward', 'Reload']);
    await expect(item('forward')).toHaveAttribute('data-disabled', '');
    await item('back').click();
    await expect(page.locator('#panel-kanban')).toBeVisible();

    // Over text that can be edited: none of atm's (the system's shows)
    await page.locator('#task-search').click({ button: 'right' });
    await expect(menu).toBeHidden();
  });

  // ATM-694 (docs/tabs-and-navigation-design.md §4.1, §4.3): each tab its own history; a switch adds nothing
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

    // Steps in this tab: the Kanban view, then a task's details over it
    await page.locator('#tab-kanban').click();
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await page.locator('.kanban-card[data-id="T-004"] .card-title, .kanban-card[data-id="T-004"]').first().click();
    await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
    // The page's own history never grew
    expect(await page.evaluate(() => history.length)).toBe(depth);

    // Back: the details close, the board stays; Back again: the list; Forward: the board
    await tasksServer.chooseMenu({ kind: 'back' });
    await expect(page.locator('#detail-overlay')).not.toHaveClass(/open/);
    await expect.poll(at).toBe(`${base}/kanban`);
    await tasksServer.chooseMenu({ kind: 'back' });
    await expect.poll(at).toBe(`${base}/list`);
    await tasksServer.chooseMenu({ kind: 'back' }); // nothing before the tab's first entry
    await expect.poll(at).toBe(`${base}/list`);
    await tasksServer.chooseMenu({ kind: 'forward' });
    await expect.poll(at).toBe(`${base}/kanban`);

    // A new tab: its own history, Back going nowhere
    await page.locator('#app-tab-new').click();
    await expect(page.locator('#dashboard-title')).toHaveText('All - Overview');
    await tasksServer.chooseMenu({ kind: 'back' });
    await expect(page.locator('#dashboard-title')).toHaveText('All - Overview');
    // Back to the first tab: as it was left, and its Back still the list (the switch added nothing)
    await page.locator('#app-titlebar [role="tab"]').nth(0).click();
    await expect.poll(at).toBe(`${base}/kanban`);
    await tasksServer.chooseMenu({ kind: 'back' });
    await expect.poll(at).toBe(`${base}/list`);
    // The mouse's back and forward buttons too
    await page.mouse.move(400, 300);
    await page.evaluate(() => window.dispatchEvent(new MouseEvent('mouseup', { button: 4, bubbles: true })));
    await expect.poll(at).toBe(`${base}/kanban`);
    await page.evaluate(() => window.dispatchEvent(new MouseEvent('mouseup', { button: 3, bubbles: true })));
    await expect.poll(at).toBe(`${base}/list`);
    expect(await page.evaluate(() => history.length)).toBe(depth);
  });

  // ATM-695 (docs/tabs-and-navigation-design.md §4.5): ‹ › beside the sidebar toggle (after it, ATM-833), on the active
  // tab's history
  test('the ‹ › arrows step through the tab’s history, disabled at its ends, follow the tab switched to, and list its entries', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
    tasksServer.use('standard');
    tasksServer.link(`/projects/${tasksServer.projectId}/list`);
    await page.goto('/');
    await expect(page.locator('#panel-list')).toBeVisible();
    const at = () => addressOf(page).split('?')[0];
    const base = `/projects/${tasksServer.projectId}`;
    // Tab-focused, the sidebar is open: they are in its top strip, after its toggle (Hakan, ATM-833)
    const strip = page.locator('#app-sidebar-top');
    const backArrow = strip.locator('#app-back');
    const forwardArrow = strip.locator('#app-forward');
    expect(await strip.locator('button').evaluateAll((all) => all.map((b) => b.id))).toEqual([
      'app-sidebar-toggle',
      'app-back',
      'app-forward',
    ]);
    // Closed, the same order at the title bar's start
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

    // Two steps: the board, the graph
    await page.locator('#tab-kanban').click();
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await page.locator('#tab-graph').click();
    await expect.poll(at).toBe(`${base}/graph`);
    await expect(backArrow).toBeEnabled();
    await expect(forwardArrow).toBeDisabled();

    // ‹ steps back, › forward
    await backArrow.click();
    await expect.poll(at).toBe(`${base}/kanban`);
    await expect(forwardArrow).toBeEnabled();
    await backArrow.click();
    await expect.poll(at).toBe(`${base}/list`);
    await expect(backArrow).toBeDisabled();
    await forwardArrow.click();
    await expect.poll(at).toBe(`${base}/kanban`);

    // A right-click on › lists what is ahead, nearest first; choosing one jumps there
    await forwardArrow.click({ button: 'right' });
    const ahead = page.locator('#app-forward-menu .app-history-menu-item');
    await expect(ahead).toHaveText(['Dependencies — Standard Project']);
    await ahead.first().click();
    await expect.poll(at).toBe(`${base}/graph`);
    // On ‹, what is behind, nearest first
    await backArrow.click({ button: 'right' });
    const behind = page.locator('#app-back-menu .app-history-menu-item');
    await expect(behind).toHaveText(['Kanban — Standard Project', 'Task List — Standard Project']);
    await behind.nth(1).click();
    await expect.poll(at).toBe(`${base}/list`);
    await expect(backArrow).toBeDisabled();
    await expect(forwardArrow).toBeEnabled();

    // A long press lists them too, and steps nowhere
    const box = (await forwardArrow.boundingBox())!;
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.down();
    await expect(page.locator('#app-forward-menu')).toBeVisible();
    await page.mouse.up();
    await expect(page.locator('#app-forward-menu .app-history-menu-item')).toHaveCount(2);
    expect(at()).toBe(`${base}/list`);
    await page.keyboard.press('Escape');

    // A new tab: its own history, both disabled; back to the first, the arrows follow it
    await page.locator('#app-sidebar-new').click();
    await expect(page.locator('#dashboard-title')).toHaveText('New Tab');
    await expect(backArrow).toBeDisabled();
    await expect(forwardArrow).toBeDisabled();
    await page.locator('#app-sidebar [role="tab"]:not(#app-sidebar-projects *)').nth(0).click();
    await expect.poll(at).toBe(`${base}/list`);
    await expect(forwardArrow).toBeEnabled();

    // The sidebar closed: they move to the title bar, after its toggle (ATM-833)
    await page.locator('#app-sidebar-toggle').click();
    const bar = page.locator('#app-titlebar');
    await expect(bar.locator('#app-back + #app-forward')).toHaveCount(1);
    await expect(bar.locator('#app-sidebar-toggle + .app-history')).toHaveCount(1);
    await bar.locator('#app-forward').click();
    await expect.poll(at).toBe(`${base}/kanban`);
  });

  // ATM-807 (docs/tab-focused-layout-design.md §5.1): the tab-focused sidebar is the window's tabs. In WebKit too: its
  // sections share the window's height
  test(
    'the tab-focused sidebar (ATM-807): New Tab, Pinned and Open; a row shows its tab, × closes it, right-click pins it; no strip; its button and menu hide it',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp({ layout: 'tab' });
      tasksServer.addProject('second', 'minimal', 'Second Project');
      tasksServer.use('standard');
      await page.goto(`/projects/${tasksServer.projectId}/kanban`);
      const sidebar = page.locator('#app-sidebar');
      const pinned = page.locator('#app-sidebar-pinned [role="tab"]');
      const open = page.locator('#app-sidebar-open [role="tab"]');
      const names = (section: 'pinned' | 'open') => page.locator(`#app-sidebar-${section} .app-sidebar-name`);
      await expect.poll(() => tasksServer.menuState?.sidebar).toBe(true);
      // No strip: the bar over the page has the tab's title; no chevron in the tab; the page's own tabs in it (ATM-902)
      await expect(page.locator('.title-bar-tab')).toHaveCount(0);
      await expect(page.locator('#app-titlebar-title #dashboard-title')).toHaveText('Standard Project - Tasks');
      await expect(page.locator('#app-main .view-tabs')).toBeVisible();
      await expect(page.locator('#in-tab-scope')).toHaveCount(0);
      // The one tab, open and shown; Pinned empty, saying how to pin
      await expect(names('open')).toHaveText(['Standard Project - Tasks']);
      await expect(open.first()).toHaveAttribute('aria-selected', 'true');
      await expect(page.locator('#app-sidebar-pinned-empty')).toBeVisible();

      // New Tab: the chooser of scope and item (ATM-755), a new open tab at the bottom; choosing goes there, in it
      await page.locator('#app-sidebar-new').click();
      await expect(open).toHaveCount(2);
      await expect(page.locator('#dashboard-title')).toHaveText('New Tab');
      await expect.poll(() => addressOf(page)).toBe('/new');
      await page.locator('#new-tab-scopes [data-scope="second"]').click();
      await page.locator('#new-tab-items [data-item="tasks"]').click();
      await expect(open).toHaveCount(2);
      await expect(names('open')).toHaveText(['Standard Project - Tasks', 'Minimal Project - Tasks']);
      await expect(open.nth(1)).toHaveAttribute('aria-selected', 'true');
      // A row shows its tab, as it was left
      await open.nth(0).click();
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${tasksServer.projectId}/kanban`));
      await expect(page.locator('#dashboard-title')).toHaveText('Standard Project - Tasks');

      // Right-click ▸ Pin: into Pinned, first; ▸ Unpin brings it back, first among the open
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

      // × on a row closes its tab; the one shown stays
      await open.nth(0).hover();
      await page.locator('#app-sidebar-open .app-sidebar-tab').nth(0).locator('.app-sidebar-tab-close').click();
      await expect(names('open')).toHaveText(['Standard Project - Tasks']);
      await expect(page.locator('#dashboard-title')).toHaveText('Standard Project - Tasks');

      // Full height, from the window's top; the bar right of it
      const side = (await sidebar.boundingBox())!;
      expect(side.y).toBe(0);
      expect(Math.round(side.height)).toBe(page.viewportSize()!.height);
      await expect
        .poll(async () => Math.round((await page.locator('#app-titlebar').boundingBox())!.x))
        .toBe(Math.round(side.x + side.width));

      // Its button, then the menu's Show Sidebar
      await page.locator('#app-sidebar-toggle').click();
      await expect(sidebar).toHaveCount(0);
      await expect.poll(() => tasksServer.menuState?.sidebar).toBe(false);
      await tasksServer.chooseMenu({ kind: 'toggle_sidebar' });
      await expect(sidebar).toBeVisible();
    },
  );

  // With the pointer (CR-214: HTML5 drag and drop never started in the app's WebKit); in WebKit too
  test('the tab-focused sidebar’s rows drag within their section and between Pinned and Open (ATM-807) @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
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
    // The last onto the first: before it
    await row('Analysis').dragTo(row('Tasks').first());
    await expect(names('open')).toHaveText([
      'Standard Project - Analysis',
      'Standard Project - Tasks',
      'Standard Project - Tasks',
    ]);
    // Onto Pinned's free space: pinned
    await row('Analysis').dragTo(page.locator('#app-sidebar-pinned'));
    await expect(names('pinned')).toHaveText(['Standard Project - Analysis']);
    await expect(names('open')).toHaveCount(2);
    // And back onto an open row: unpinned, before it
    await row('Analysis').dragTo(page.locator('#app-sidebar-open .app-sidebar-tab').nth(1));
    await expect(names('pinned')).toHaveCount(0);
    await expect(names('open')).toHaveText([
      'Standard Project - Tasks',
      'Standard Project - Analysis',
      'Standard Project - Tasks',
    ]);
  });

  // ATM-904 (docs/ui-simplification-design.md §3.1, §3.2): the workspace's projects, each a tab that is always there
  test('the sidebar’s Projects rows: each project then All Projects; a row keeps its project’s tabs, a page out of them opens a tab; ⌥↓ moves it @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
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
    // Above New Tab, Pinned and Open; the tab it started with is in Open
    const open = page.locator('#app-sidebar-open [role="tab"]');
    await expect(open).toHaveCount(1);
    // A click on a row: its project, the row selected; its own tabs stay in it
    await rows.nth(0).locator('[role="tab"]').click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}`));
    await expect(rows.nth(0)).toHaveClass(/current/);
    await page.locator('#tab-list').click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/list`));
    await page.locator('#tab-kanban').click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/kanban`));
    await expect(rows.nth(0)).toHaveClass(/current/);
    await expect(open).toHaveCount(1);
    // A task's own page from it: a new tab in Open, shown; the row stays at its board
    await page.locator('#kanban .kanban-card').first().click();
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^/projects/${id}/tasks/`));
    await expect(open).toHaveCount(2);
    await expect(rows.nth(0)).not.toHaveClass(/current/);
    await expect(rows.nth(0)).toHaveAttribute('data-address', new RegExp(`^/projects/${id}/kanban`));
    // Always there: no ×; its menu has no Close, Pin or Freeze
    await expect(rows.nth(0).locator('.app-sidebar-tab-close')).toHaveCount(0);
    await rows.nth(0).locator('[role="tab"]').click({ button: 'right' });
    const menu = page.locator('#app-context-menu');
    await expect(menu.locator('[data-item="open-tab"]')).toBeVisible();
    await expect(menu.locator('[data-item="close"], [data-item="pin"], [data-item="freeze"]')).toHaveCount(0);
    await page.keyboard.press('Escape');
    // ⌥↓ on the first: atm moves it last, and the rows follow its list, said aloud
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

  test('a narrow sidebar keeps its rows whole: titles cut short, × and badges in view; many pinned tabs scroll in half the height (ATM-807)', async ({
    page,
    tasksServer,
  }) => {
    await page.addInitScript((key) => localStorage.setItem(key, JSON.stringify({ sidebarWidth: 180 })), PREFS_KEY);
    await tasksServer.asApp({ layout: 'tab' });
    tasksServer.use('standard');
    await page.setViewportSize({ width: 1200, height: 600 });
    tasksServer.link(`/projects/${tasksServer.projectId}/kanban`);
    await page.goto('/');
    const sidebar = page.locator('#app-sidebar');
    await expect(sidebar).toBeVisible();
    expect((await sidebar.boundingBox())!.width).toBeLessThanOrEqual(181);
    for (let i = 0; i < 12; i++) await tasksServer.pushLink(`/projects/${tasksServer.projectId}/list`);
    await expect(page.locator('#app-sidebar-open [role="tab"]')).toHaveCount(13);
    // Every row within the sidebar, its × too
    const rows = await page.locator('#app-sidebar-open .app-sidebar-tab').evaluateAll((all) =>
      all.map((r) => {
        const row = r.getBoundingClientRect();
        const close = r.querySelector('.app-sidebar-tab-close')!.getBoundingClientRect();
        return row.right <= 181 && close.right <= row.right + 1;
      }),
    );
    expect(rows.every(Boolean)).toBe(true);
    // Twelve of them pinned: Pinned stops at half the height and scrolls; Open is still in reach
    // (by the keyboard: the menu, longer than the room above or below a row this low in a window this short, may
    // start out of view)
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
    await tasksServer.asApp({ layout: 'tab' });
    tasksServer.use('standard');
    await page.goto('/');
    const sidebar = page.locator('#app-sidebar');
    const bar = page.locator('#app-titlebar');
    const box = async (l: ReturnType<typeof page.locator>) => (await l.boundingBox())!;
    await expect(sidebar).toBeVisible();
    // Open: the sidebar from the window's top, the bar starting at its edge
    const side = await box(sidebar);
    expect(side.y).toBe(0);
    const edge = Math.round(side.x + side.width);
    await expect.poll(async () => Math.round((await box(bar)).x)).toBe(edge);
    // The button is in the sidebar's top strip, not the bar; the strip drags the window
    await expect(page.locator('#app-sidebar-top #app-sidebar-toggle')).toBeVisible();
    await expect(bar.locator('#app-sidebar-toggle')).toHaveCount(0);
    const strip = await box(page.locator('#app-sidebar-top'));
    expect(strip.height).toBe((await box(bar)).height);
    await page.mouse.click(side.x + side.width - 10, strip.y + 10);
    await expect.poll(() => tasksServer.windowCalls).toContain('start_dragging');
    // Closed: the bar is the window's width from its left edge, with the button
    await page.locator('#app-sidebar-toggle').click();
    await expect(sidebar).toHaveCount(0);
    await expect.poll(async () => Math.round((await box(bar)).x)).toBe(0);
    await expect(bar.locator('#app-sidebar-toggle')).toBeVisible();
    // And back
    await page.locator('#app-sidebar-toggle').click();
    await expect(sidebar).toBeVisible();
    await expect.poll(async () => Math.round((await box(bar)).x)).toBe(edge);
  });

  // Hakan (ATM-830): a sideways swipe slid the page, its title bar too, left under macOS's window buttons
  test('tab-focused, the window never scrolls sideways: the title bar stays at its place, whatever is wider', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    const bar = page.locator('#app-titlebar');
    await expect(bar).toBeVisible();
    const at = (await bar.boundingBox())!.x;
    // Something wider than the window, in the page and in the title bar's page part; then a swipe to the right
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
    // The bar is never wider than the window
    const width = await page.evaluate(() => document.querySelector('#app-titlebar')!.scrollWidth);
    expect(width).toBeLessThanOrEqual(middle.width);
  });

  // Hakan (ATM-835): the New Tab page scrolled, with no status bar. The tab-focused layout's page: project-focused, a
  // tab at it goes to All projects' Overview (ATM-844)
  test('tab-focused, the New Tab page fits the window, with the status bar at its bottom', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
    tasksServer.use('standard');
    await page.goto('/new');
    await expect(page.locator('#new-tab-scopes')).toBeVisible();
    const bar = page.locator('#status-bar');
    await expect(bar).toBeVisible();
    const { height } = page.viewportSize()!;
    const box = (await bar.boundingBox())!;
    expect(Math.round(box.y + box.height)).toBe(height);
    expect(await page.evaluate(() => document.scrollingElement!.scrollHeight)).toBeLessThanOrEqual(height);
  });

  // Hakan (ATM-833): the ⋮ button's sheet locked the scroll (Bits UI: the body's overflow), which moved the title bar
  // down by the body's padding; a menu's lock is the same
  test(
    'tab-focused, a sheet or menu opened leaves the title bar at the window’s top, scrolled or not',
    {
      tag: '@webkit',
    },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp({ layout: 'tab' });
      tasksServer.use('standard');
      await page.goto(`/projects/${tasksServer.projectId}/list`);
      const bar = page.locator('#app-titlebar');
      await expect(bar).toBeVisible();
      for (const scrolled of [0, 200]) {
        await page.evaluate((y) => window.scrollTo(0, y), scrolled);
        await page.locator('#app-titlebar-end #settings-btn').click();
        await expect(page.locator('#settings-overlay')).toHaveClass(/open/);
        await expect.poll(() => page.evaluate(() => document.body.style.overflow)).toBe('hidden');
        expect((await bar.boundingBox())!.y, `scrolled ${scrolled}`).toBe(0);
        await page.keyboard.press('Escape');
        await expect(page.locator('#settings-overlay')).not.toHaveClass(/open/);
        expect((await bar.boundingBox())!.y).toBe(0);
      }
    },
  );

  // ATM-830 (Hakan, CR-228): tab-focused, the title bar carries the tab's bar and the content starts under it, the same
  // room on every tab: one constant (--tab-content-top)
  test('tab-focused: every tab’s content starts the same room under the title bar', async ({ page, tasksServer }) => {
    await tasksServer.asApp({ layout: 'tab' });
    tasksServer.use('standard');
    tasksServer.setDocument(projectDocument('docs/design.md', '# The design\n'));
    const id = tasksServer.projectId;
    /** From the title bar's bottom to the first thing drawn in the page: a box with a border or a background, text, an
     * image or a control, or a page's header (the Overview's centers its name on its logo's height) */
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
      // (A document's page is the content edge to edge: documents.spec.ts)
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
      // Drawn and settled: the same gap twice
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

  // ATM-830 (Hakan, CR-228): what each tab puts in the title bar, tab-focused
  // Hakan: Analysis showed Progress whatever sub-tab was clicked, a project's and All's
  test(
    'tab-focused: the Progress and Agents tabs switch their views, a project’s and All projects’',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp({ layout: 'tab' });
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
      // All projects'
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
    await tasksServer.asApp({ layout: 'tab' });
    tasksServer.use('standard');
    tasksServer.setDocument(projectDocument('docs/design.md', '# The design\n'));
    const id = tasksServer.projectId;
    const bar = page.locator('#app-titlebar');
    // The Kanban: the search, Filters, counts and pills up there; the page's tabs in the tab's content
    await page.goto(`/projects/${id}/kanban`);
    await expect(bar.locator('#filters')).toBeVisible();
    await expect(bar.locator('#subtitle')).toContainText('tasks');
    await expect(page.locator('#app-main #tab-list')).toBeVisible();
    await expect(bar.locator('.view-tab')).toHaveCount(0);
    const key = (await page.locator('#kanban .kanban-card').first().getAttribute('data-id'))!;
    // The Timeline and the Overview: none of the tasks' bar
    for (const view of ['timeline', 'project']) {
      await page.goto(`/projects/${id}/${view}`);
      await expect(bar.locator('#dashboard-title')).toBeVisible();
      await expect(bar.locator('#filters, #subtitle, #in-tab-trail')).toHaveCount(0);
    }
    // Analysis: its sub-tabs in the content
    await page.goto(`/projects/${id}/progress`);
    await expect(page.locator('#app-main #tab-agents')).toBeVisible();
    // A task's page: its key and name in the tab title's place, nothing of the tasks' bar; no panel around it
    await page.goto(`/projects/${id}/tasks/${key}`);
    await expect(bar.locator('#detail-key')).toBeVisible();
    await expect(bar.locator('#dashboard-title, #filters, #subtitle')).toHaveCount(0);
    await expect(page.locator('#task-page .task-page-panel')).toHaveCSS('border-top-width', '0px');
    // A document's page: "Doc:" and its title, its links; no frame around it
    await page.goto(`/projects/${id}/documents/docs/design.md`);
    await expect(bar.locator('#doc-title')).toContainText('design');
    expect(await bar.locator('#doc-title').evaluate((e) => getComputedStyle(e, '::before').content)).toBe('"Doc: "');
    await expect(bar.locator('#dashboard-title, #filters, #subtitle')).toHaveCount(0);
    await expect(page.locator('#doc-page')).toHaveCSS('border-top-width', '0px');
  });

  test('project-focused, the pages are as on the web: the task’s and the document’s pages in their frames, the tab’s bar under the title bar', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'project' });
    tasksServer.use('standard');
    tasksServer.setDocument(projectDocument('docs/design.md', '# The design\n'));
    const id = tasksServer.projectId;
    await page.goto(`/projects/${id}/kanban`);
    await expect(page.locator('.topbar.in-tab #filters')).toBeVisible();
    await expect(page.locator('#app-titlebar-page')).toHaveCount(0);
    await page.goto(`/projects/${id}/documents/docs/design.md`);
    await expect(page.locator('#app-main #doc-title')).toContainText('design');
    await expect(page.locator('#doc-page')).toHaveCSS('border-top-width', '1px');
  });

  test('hidden, the sidebar is a rail of icons beside the page; pointing at it shows the sidebar over the page; Show Sidebar pins it (ATM-771)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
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
    // Hidden: the rail at the window's left edge, from its top as the sidebar (ATM-893), its top under the title bar,
    // which keeps the window's width; the page beside it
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
    // The tabs' icons, the shown one marked
    const icons = rail.locator('.app-sidebar-rail-item:not(.app-sidebar-row)');
    await expect(icons).toHaveCount(2);
    await expect(icons.nth(0)).toHaveAttribute('aria-current', 'page');
    await expect(icons.nth(1)).toHaveAttribute('title', 'Standard Project - Code Reviews');
    // The page's own tabs, in the page (ATM-902)
    await expect(page.locator('#tab-kanban')).toBeVisible();
    // Pointing at it: the whole sidebar over the page, which stays where it is
    await icons.nth(0).hover();
    await expect(sidebar).toBeVisible();
    await expect(sidebar).toHaveClass(/peeking/);
    expect(Math.round((await box(sidebar)).x)).toBe(0);
    expect((await box(page.locator('#app-main'))).x).toBe(main.x);
    // A row there shows its tab
    await tabs.nth(1).click();
    await expect.poll(() => addressOf(page)).toMatch(/\/reviews(\?|$)/);
    // The pointer leaving: hidden again, still the rail; nothing was saved
    await page.mouse.move(600, 400);
    await expect(sidebar).toHaveCount(0);
    await expect(rail).toBeVisible();
    // A rail icon's own click shows its tab too
    await icons.nth(0).click();
    await expect.poll(() => addressOf(page)).toMatch(/\/kanban(\?|$)/);
    await page.mouse.move(600, 400);
    await expect(sidebar).toHaveCount(0);
    // Show Sidebar pins it: the sidebar takes its room, no rail
    await page.locator('#app-titlebar #app-sidebar-toggle').click();
    await expect(sidebar).toBeVisible();
    await expect(sidebar).not.toHaveClass(/peeking/);
    await expect(rail).toHaveCount(0);
    await page.mouse.move(600, 400);
    await expect(sidebar).toBeVisible();
  });

  // ATM-893: hidden or shown, every row of the sidebar is at the same height, to the pixel: New Tab and +, Pinned and P,
  // each pinned and open tab, Open and O; in the sidebar shown over the rail too, and after scrolling a long list
  test('tab-focused, showing or hiding the sidebar moves no row up or down; the rail’s rows are the sidebar’s @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
    tasksServer.use('standard');
    const id = tasksServer.projectId;
    const views = ['kanban', 'list', 'inbox', 'project', 'timeline', 'documents', 'progress', 'reviews', 'graph'];
    const addresses = [...views, ...views].map((v, i) => `/projects/${id}/${v}${i >= views.length ? '?q=x' : ''}`);
    tasksServer.restoredTabs = { addresses, active: 0, pinned: 2 };
    await page.setViewportSize({ width: 1200, height: 640 });
    await page.goto('/');
    await expect(page.locator('#app-sidebar')).toBeVisible();
    // Each row's top, by what it is: the sidebar's rows and the rail's, in order
    const tops = (nav: string) =>
      page.locator(nav).evaluate((el) => {
        const rows = [
          el.querySelectorAll('.app-sidebar-heading')[0],
          ...el.querySelectorAll('.app-sidebar-section.projects .app-sidebar-tab'),
          el.querySelector('.app-sidebar-new'),
          el.querySelectorAll('.app-sidebar-heading')[1],
          ...el.querySelectorAll('.app-sidebar-section.pinned .app-sidebar-tab'),
          el.querySelectorAll('.app-sidebar-heading')[2],
          ...el.querySelectorAll('.app-sidebar-section:not(.pinned, .projects) .app-sidebar-tab'),
        ];
        return rows.map((r) => Math.round(r!.getBoundingClientRect().top));
      });
    const shown = await tops('#app-sidebar');
    // The Projects heading and its one row (ATM-904), New Tab, the two headings, every tab
    expect(shown).toHaveLength(5 + views.length * 2);
    await page.locator('#app-sidebar-toggle').click();
    const rail = page.locator('#app-sidebar-rail');
    await expect(rail).toBeVisible();
    expect(await tops('#app-sidebar-rail')).toEqual(shown);
    // + and P, O for New Tab and the headings
    await expect(rail.locator('.app-sidebar-new')).toHaveAttribute('aria-label', 'New Tab');
    // (the Projects heading's line kept, its word unseen)
    await expect(rail.locator('.app-sidebar-heading')).toHaveText(['Projects', 'P', 'O']);
    await expect(rail.locator('.app-sidebar-heading-hidden')).toBeHidden();
    // Scrolled: the open list, in the rail; the sidebar shown over it is scrolled the same, every row over its icon
    await rail.locator('.app-sidebar-section:not(.pinned, .projects)').evaluate((el) => (el.scrollTop = 120));
    const scrolled = await tops('#app-sidebar-rail');
    // The pointer from the page onto the rail (an entry, then its rest: ATM-771's delay)
    const peek = page.locator('#app-sidebar.peeking');
    await expect(async () => {
      await page.mouse.move(600, 300);
      await rail.locator('.app-sidebar-heading').nth(0).hover();
      await expect(peek).toBeVisible({ timeout: 1000 });
    }).toPass();
    expect(await tops('#app-sidebar.peeking')).toEqual(scrolled);
  });

  test('Progress and Activity are the tab’s: at the right of its subtitle line, not in the title bar; they give way on a narrow tab (T-530)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    // A second project: the chooser offers All Projects (ATM-904)
    tasksServer.addProject('second', 'minimal', 'Second Project');
    await page.setViewportSize({ width: 1400, height: 900 });
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    const trail = page.locator('.topbar.in-tab #in-tab-trail');
    await expect(trail.locator('#progress-card')).toBeVisible();
    await expect(trail.locator('#activity-card')).toBeVisible();
    await expect(page.locator('#app-titlebar #progress-card, #app-titlebar #activity-card')).toHaveCount(0);
    // On the subtitle's line, at its right end
    const row = (await page.locator('.topbar.in-tab .in-tab-row').boundingBox())!;
    const pills = (await trail.boundingBox())!;
    const subtitle = (await page.locator('#subtitle').boundingBox())!;
    expect(Math.abs(pills.y + pills.height / 2 - (subtitle.y + subtitle.height / 2))).toBeLessThan(6);
    expect(Math.round(row.x + row.width - (pills.x + pills.width))).toBeLessThan(2);
    // They still open what they open
    await trail.locator('#progress-card').click();
    await expect(page.locator('#progress-panel')).toBeVisible();
    await page.keyboard.press('Escape');
    // Code Reviews: its line's search is the reviews' (ATM-738), not the tasks'
    await openView(page, 'reviews');
    await expect(page.locator('.topbar.in-tab .in-tab-row > .review-search-box')).toHaveCount(1);
    await expect(page.locator('#task-search')).toHaveCount(0);
    await openView(page, 'kanban');
    await expect(page.locator('.topbar.in-tab .in-tab-row #task-search')).toHaveCount(1);
    // A narrow tab: they give way, the subtitle stays
    await page.setViewportSize({ width: 1100, height: 900 });
    await expect(trail).toBeVisible();
    // (project-focused, no sidebar: the tab's line is the window's width)
    await page.setViewportSize({ width: 700, height: 900 });
    await expect(trail).toBeHidden();
    await expect(page.locator('#subtitle')).toBeVisible();
    // All projects: its activity is its tab's too (ATM-736), on every page of the scope, never the window's
    await page.setViewportSize({ width: 1400, height: 900 });
    await page.locator('#in-tab-scope #project-selector').click();
    await page.locator('#project-option-overview').click();
    for (const item of ['projects', 'board', 'progress', 'reviews']) {
      await page.locator(`#overview-tab-${item}`).click();
      await expect(page.locator('#dashboard-title'), item).toHaveText(/^All - /);
      await expect(trail.locator('#activity-card'), item).toBeVisible();
      await expect(trail.locator('#progress-card'), item).toHaveCount(0);
      await expect(page.locator('#app-titlebar #activity-card'), item).toHaveCount(0);
      // Its search, at the left of the tab's line, before the subtitle, as a project's is: on Tasks the tasks'
      // (ATM-737), on Code Reviews the reviews' (ATM-738)
      const searches = { board: '.board-search', reviews: '.review-search-box' } as Record<string, string>;
      const search = page.locator('.topbar.in-tab .in-tab-row > .task-search');
      await expect(search, item).toHaveCount(searches[item] ? 1 : 0);
      if (searches[item]) {
        await expect(search, item).toHaveClass(new RegExp(searches[item].slice(1)));
        expect((await search.boundingBox())!.x).toBeLessThan((await page.locator('#subtitle').boundingBox())!.x);
      }
    }
    await expect(page.locator('.projects-toolbar #board-search')).toHaveCount(0);
    const allPills = (await trail.boundingBox())!;
    const allSubtitle = (await page.locator('#subtitle').boundingBox())!;
    expect(Math.abs(allPills.y + allPills.height / 2 - (allSubtitle.y + allSubtitle.height / 2))).toBeLessThan(6);
    // It opens what it opens
    await trail.locator('#activity-card').click();
    await expect(page.locator('#activity-panel')).toBeVisible();
  });

  // Hakan: in the app, the regular themes' board scrolled as a whole, with a scrollbar, where each column should
  // scroll inside without one (the sticky-notes and hand-drawn themes, whose columns stretch, didn't)
  for (const theme of ['default', 'sticky-notes']) {
    test(`in the app, the board fits its tab and each column scrolls inside it, without a scrollbar (${theme}) @webkit`, async ({
      page,
      tasksServer,
    }) => {
      await tasksServer.asApp();
      tasksServer.use('kanban');
      // A large window, and a small one (Hakan's: about 1000 × 615)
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
        // The board doesn't scroll as a whole, nor does the tab or the page
        const overflow = (selector: string) =>
          page.locator(selector).evaluate((el) => el.scrollHeight - el.clientHeight);
        await expect.poll(() => overflow('.kanban-board'), { message: `${width} × ${height}` }).toBeLessThanOrEqual(0);
        // The tab and the page neither (in a small window the board keeps its 320px minimum, and the page gives way)
        if (height >= 720) {
          expect(await overflow('#app-main')).toBeLessThanOrEqual(0);
          expect(await page.evaluate(() => document.documentElement.scrollHeight - innerHeight)).toBeLessThanOrEqual(0);
        }
        // The column does, inside, with no scrollbar taking room
        const cards = done.locator('.kanban-cards');
        expect(await cards.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
        expect(await cards.evaluate((el) => (el as HTMLElement).offsetWidth - el.clientWidth)).toBe(0);
      }
    });
  }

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
    await expect(page.locator('#about-overlay')).toHaveClass(/open/);
  });

  test('Connect your agents (T-458): opening it only reads the status; a click connects, saying what it wrote where', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto('/');
    // From the menu: atm ▸ Connect Your Agents… (the app's footer is a status bar, T-516)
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
    // Claude Code's folder is its own: no list of tools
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
    // The two tabs, the second active, then the start link's tab after it
    await expect(page.locator('.title-bar-tab')).toHaveCount(3);
    await expect.poll(() => addressOf(page)).toMatch(/^\/board(\?|$)/);
    await expect(page.locator('.title-bar-tab').nth(0)).toContainText('Standard Project');
    await expect(page.locator('.title-bar-tab').nth(1)).toContainText('Second Project');
    // What the window shows is kept for the next start
    await expect
      .poll(() => tasksServer.savedTabs)
      .toEqual({
        addresses: [first, '/projects/second/list', '/board'],
        active: 2,
        pinned: 0,
        open_close_on_quit: false,
        workspace: 'default',
        active_pinned: null,
      });
    await page.locator('.title-bar-tab').nth(0).locator('[role="tab"]').click();
    await expect.poll(() => tasksServer.savedTabs?.active).toBe(0);
  });

  test('tabs come back pinned, in either layout; tab-focused tells the app its open tabs close on quit (ATM-808)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
    tasksServer.use('standard');
    const board = `/projects/${tasksServer.projectId}/kanban`;
    const reviews = `/projects/${tasksServer.projectId}/reviews`;
    // The workspace's pinned ones are the app's (ATM-842); the window's open one its own
    tasksServer.pins = { default: [board] };
    tasksServer.restoredTabs = { addresses: [reviews], active: 0, workspace: 'default' };
    await page.goto('/');
    await expect(page.locator('#app-sidebar-pinned .app-sidebar-name')).toHaveText(['Standard Project - Tasks']);
    await expect(page.locator('#app-sidebar-open .app-sidebar-name')).toHaveText(['Standard Project - Code Reviews']);
    await expect.poll(() => tasksServer.savedTabs).toMatchObject({ addresses: [reviews], open_close_on_quit: true });
    // Project-focused: the strip's first tab, a plain tab with its title (no pinning there, ATM-892); the open ones stay
    // on quit
    await tasksServer.chooseMenu({ kind: 'settings' });
    await page.locator('#settings-sheet #layout-control [data-layout="project"]').click();
    await page.keyboard.press('Escape');
    const first = page.locator('.title-bar-tab').nth(0);
    await expect(first).not.toHaveClass(/compact/);
    await expect(first.locator('.app-tab-name')).toHaveText('Standard Project - Tasks');
    await expect(first.locator('.app-tab-name')).toBeVisible();
    await expect.poll(() => tasksServer.savedTabs).toMatchObject({ addresses: [reviews], open_close_on_quit: false });
  });

  // ATM-842 (docs/workspaces-sidebar-design.md §3): tab-focused, each workspace has its own tabs: switching shows the
  // other's as the window left them, closing nothing; a pin made in another window shows here at once
  test('tab-focused, a workspace switch shows its own tabs and comes back to the first ones as they were; pins are shared', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
    tasksServer.use('standard');
    tasksServer.workspaces(['work']);
    const board = `/projects/${tasksServer.projectId}/kanban`;
    tasksServer.restoredTabs = { addresses: [board], active: 0, workspace: 'default' };
    await page.goto('/');
    const open = page.locator('#app-sidebar-open .app-sidebar-name');
    await expect(open).toHaveText(['Standard Project - Tasks']);
    // To work (the sidebar's switcher; the title bar has none in this layout): none of default's tabs; New Tab there
    await expect(page.locator('#workspace-selector')).toHaveCount(0);
    await page.locator('.sidebar-workspace[data-id="work"]').click();
    await expect.poll(() => addressOf(page)).toMatch(/^\/w\/work\/new/);
    await expect(open).toHaveCount(1);
    await expect(open).not.toHaveText(['Standard Project - Tasks']);
    // Back (Go ▸ the workspace: New Tab has no switcher of its own): default's tab as it was, not closed
    await tasksServer.chooseMenu({ kind: 'workspace', id: 'default' });
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
    await expect(open).toHaveText(['Standard Project - Tasks']);
    // Another window pins a tab in default: here at once
    await tasksServer.pinsChangedElsewhere('default', [`/projects/${tasksServer.projectId}/reviews`]);
    await expect(page.locator('#app-sidebar-pinned .app-sidebar-name')).toHaveText(['Standard Project - Code Reviews']);
    // The window keeps both workspaces' open tabs, the one shown its workspace's
    await expect.poll(() => tasksServer.savedTabs?.addresses.length).toBe(2);
    await expect.poll(() => tasksServer.savedTabs?.workspace).toBe('default');
  });

  // docs/workspaces-sidebar-design.md §3, §7: project-focused, as tab-focused, each workspace has its own tabs: a switch
  // shows the other's (a workspace with none, All projects' Overview there), and back the first ones as they were; the
  // title bar has no switcher of its own
  test('project-focused, a workspace switch shows its own tabs and back again', async ({ page, tasksServer }) => {
    await tasksServer.asApp({ layout: 'project' });
    tasksServer.use('standard');
    tasksServer.workspaces(['work']);
    const board = `/projects/${tasksServer.projectId}/kanban`;
    tasksServer.restoredTabs = { addresses: [board, board], active: 1, workspace: 'default' };
    await page.goto('/');
    const strip = page.locator('.title-bar-tab');
    await expect(strip).toHaveCount(2);
    await expect(strip.nth(0)).toContainText('Standard Project');
    await expect(page.locator('#workspace-selector')).toHaveCount(0);
    // To work: none of default's tabs; one at All projects there (no projects in it: how to add one)
    await tasksServer.chooseMenu({ kind: 'workspace', id: 'work' });
    await expect.poll(() => addressOf(page)).toMatch(/^\/w\/work(\/projects)?$/);
    await expect(strip).toHaveCount(1);
    await expect(strip.nth(0)).not.toContainText('Standard Project');
    await expect(page.locator('#landing')).toBeVisible();
    // Back: default's two tabs, the second shown, as they were
    await tasksServer.chooseMenu({ kind: 'workspace', id: 'default' });
    await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
    await expect(strip).toHaveCount(2);
    await expect(strip.nth(0)).toContainText('Standard Project');
    await expect(strip.nth(1)).toHaveClass(/selected/);
    await expect(page.getByRole('link', { name: 'Fix session timeout' })).toBeVisible();
  });

  test(
    'tab-focused, the sidebar’s workspace switcher: a click, a sideways swipe, its right-click menu (ATM-843)',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp({ layout: 'tab' });
      tasksServer.use('standard');
      tasksServer.workspaces(['work']);
      const board = `/projects/${tasksServer.projectId}/kanban`;
      tasksServer.restoredTabs = { addresses: [board], active: 0, workspace: 'default' };
      await page.goto('/');
      const row = page.locator('#sidebar-workspaces');
      await expect(row.locator('.sidebar-workspace[data-id]')).toHaveCount(2);
      await expect(row.locator('.sidebar-workspace.current')).toHaveAttribute('data-id', 'default');
      await expect(page.locator('#sidebar-workspace-caption')).toContainText('default ·');
      // A click: work's tabs (none yet: New Tab there)
      await row.locator('.sidebar-workspace[data-id="work"]').click();
      await expect.poll(() => addressOf(page)).toMatch(/^\/w\/work\/new/);
      await expect(row.locator('.sidebar-workspace.current')).toHaveAttribute('data-id', 'work');
      // A two-finger swipe sideways on the sidebar: back to default, as it was
      await page.locator('#app-sidebar-open').hover();
      await page.mouse.wheel(-120, 0);
      await expect.poll(() => addressOf(page)).toMatch(new RegExp(`^${board}`));
      await expect(row.locator('.sidebar-workspace.current')).toHaveAttribute('data-id', 'default');
      // Right-click: the app's own menu (ATM-884); default has no Delete; work's Delete asks on the screen
      await row.locator('.sidebar-workspace[data-id="default"]').click({ button: 'right' });
      const menu = page.locator('#app-context-menu');
      await expect(menu.locator('.app-context-item')).toHaveText(['Edit workspace…', 'Move left', 'Move right']);
      await expect(menu.locator('[data-item="left"]')).toHaveAttribute('data-disabled', '');
      // As every right-click menu: a tab's items' text size and height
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
      // + opens the screen on a new workspace
      await page.locator('#sidebar-workspace-new').click();
      await expect.poll(() => addressOf(page)).toMatch(/\/workspaces\?draft$/);
    },
  );

  // ATM-885 (inbox IN-24): a workspace's icon is a Lucide one, picked on the Workspaces screen, drawn in its color; in
  // the switcher the others are dimmed
  test(
    'tab-focused, an icon picked on the Workspaces screen shows in the sidebar’s switcher, the other workspaces dimmed',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp({ layout: 'tab' });
      tasksServer.use('standard');
      tasksServer.workspaces(['work']);
      tasksServer.workspaceLooks.set('work', { name: 'Work', color: 'blue' });
      tasksServer.restoredTabs = { addresses: ['/workspaces?w=work'], active: 0, workspace: 'default' };
      await page.goto('/');
      await page.locator('#workspace-look-trigger').click();
      const menu = page.locator('#workspace-look-menu');
      await expect(menu.locator('.workspace-icon-choice')).toHaveCount(101);
      // Each drawn in the workspace's color, as it will show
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
      // In the sidebar's switcher: its icon, in its color, dimmed as it isn't the current one; the current at full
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
      // Pointed at: at full strength
      await row.locator('.sidebar-workspace[data-id="work"]').hover();
      await expect.poll(() => opacity('work')).toBe(1);
    },
  );

  test(
    'a project’s right-click: Add to workspace ▸, Move to ▸, Remove from… (ATM-845)',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await tasksServer.asApp({ layout: 'tab' });
      tasksServer.use('standard');
      tasksServer.workspaces(['work']);
      tasksServer.restoredTabs = { addresses: ['/new'], active: 0, workspace: 'default' };
      await page.goto('/');
      const row = page.locator(`#new-tab-scopes [data-project-menu="${tasksServer.projectId}"]`);
      await row.click({ button: 'right' });
      const menu = page.locator('#app-context-menu');
      await expect(menu.locator('.app-context-item')).toHaveText([
        /Add to workspace/,
        /Move to workspace/,
        'Remove from default…',
      ]);
      // Add to ▸ work: the app's command, the project from this workspace
      await menu.locator('[data-item="add-to"]').hover();
      const sub = page.locator('[data-menu="add-to"]');
      await expect(sub.locator('.app-context-item')).toHaveText(['work', 'New workspace…']);
      await sub.locator('[data-item="add-work"]').click();
      await expect
        .poll(() => tasksServer.workspaceChanges.map((c) => [c.method, c.path]))
        .toEqual([['add_workspace_project', `work/${tasksServer.projectId}`]]);
      await expect(page.locator('#workspace-notice')).toHaveCount(0);
      // Remove from default…: the Workspaces screen, asking in the project's card
      await row.click({ button: 'right' });
      await menu.locator('[data-item="remove"]').click();
      await expect.poll(() => addressOf(page)).toBe(`/workspaces?w=default&remove=${tasksServer.projectId}`);
      await expect(
        page.locator(`#workspace-projects li[data-id="${tasksServer.projectId}"] #workspace-remove-panel`),
      ).toBeVisible();
    },
  );

  test('New Tab’s Add project… opens the Workspaces screen’s, on this workspace (ATM-845)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
    tasksServer.use('standard');
    tasksServer.workspaces(['work']);
    await page.goto('/w/work/new');
    await page.locator('#new-tab-add-project').click();
    await expect.poll(() => addressOf(page)).toBe('/w/work/workspaces?w=work&add');
    await expect(page.locator('#workspace-add-panel')).toBeVisible();
    // The window stays in work
    await expect(page.locator('#sidebar-workspaces .sidebar-workspace.current')).toHaveAttribute('data-id', 'work');
  });

  test('project-focused, a tab kept at New Tab starts at All projects’ Overview, as + opens one (ATM-844)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'project' });
    tasksServer.use('standard');
    // As the tab-focused layout leaves the window after a quit: one tab, at New Tab
    tasksServer.restoredTabs = { addresses: ['/new'], active: 0 };
    await page.goto('/');
    await expect.poll(() => addressOf(page)).toBe('/projects');
    await expect(page.locator('#new-tab')).toHaveCount(0);
    // + opens the same page
    await page.getByRole('button', { name: 'New Tab' }).click();
    await expect.poll(() => addressOf(page)).toBe('/projects');
    await expect.poll(() => tasksServer.savedTabs?.addresses).toEqual(['/projects', '/projects']);
  });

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
    // What the page shows, from its first frame: the title of each, as it changes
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
    // The fixture's second project is "Second Project" in the list and "Minimal Project" in its own task file
    await expect(page.locator('#dashboard-title')).toHaveText(/^(Second|Minimal) Project - Tasks/);
    await expect(page.locator('.title-bar-tab')).toHaveCount(4);
    await page.waitForTimeout(500);
    // Only the active tab's page was shown: its project (by its ID until the list names it), never another tab's
    const shown = await page.evaluate(() => (window as unknown as { __shown: string[] }).__shown);
    expect(
      shown.every((t) => /^(second|Second Project|Minimal Project) - Tasks/.test(t)),
      shown.join(' | '),
    ).toBe(true);
    // Only the project list and the active tab's own project were asked for: no other tab's
    const loads = tasksServer.commands.filter((c) =>
      ['project_tasks', 'project_stats', 'claims', 'worktrees', 'project_reviews', 'project_review', 'search'].includes(
        c.command,
      ),
    );
    expect(
      loads.filter((c) => c.project !== 'second'),
      JSON.stringify(tasksServer.commands),
    ).toEqual([]);
    // And the active tab's own once each: its tasks and its stats, not again for the Analysis page it keeps hidden
    // (ATM-776: that page asked atm twice more at every start)
    expect(loads.map((c) => c.command).sort()).toEqual(['claims', 'project_stats', 'project_tasks', 'worktrees']);
    // The hidden tabs still have their names, from the project list
    await expect(page.locator('.title-bar-tab').nth(0)).toContainText('Standard Project');
    await expect(page.locator('.title-bar-tab').nth(3)).toContainText('Standard Project');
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
    // Every page drawn, from the first frame: a project's views, All projects', the landing page, the review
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
    // One load, at the review's address: not one of the root and another for the review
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
    // Nothing to show yet that would be right: nothing at all
    await expect(page.locator('#app-titlebar')).toHaveCount(0);
    await expect(page.locator('#app-main')).toHaveCount(0);
    answer();
    await expect(page.locator('#panel-kanban')).toBeVisible();
    await expect(page.locator('.title-bar-tab').nth(0)).toContainText('Second Project - Tasks');
  });

  test('the app starts from the projects it kept: the right tabs and page at once, its tasks asked before the list (ATM-776)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    const tabs = { addresses: ['/projects/second/list', `/projects/${tasksServer.projectId}/kanban`], active: 1 };
    // A first start, which keeps the list
    tasksServer.restoredTabs = tabs;
    await page.goto('/');
    await expect(page.locator('#panel-kanban .kanban-card').first()).toBeVisible();

    // The next start, with atm still listing the projects: from what was kept
    tasksServer.restoredTabs = tabs;
    tasksServer.commands = [];
    tasksServer.reloads = [];
    let answer = () => {};
    tasksServer.listProjectsHeld = new Promise<void>((resolve) => (answer = resolve));
    await page.addInitScript(() => {
      const w = window as unknown as { __titles: string[] };
      w.__titles = [];
      new MutationObserver(() => {
        for (const t of document.querySelectorAll('.title-bar-tab'))
          if (t.textContent && !w.__titles.includes(t.textContent.trim())) w.__titles.push(t.textContent.trim());
      }).observe(document, { subtree: true, childList: true, characterData: true });
    });
    await page.goto('/');
    await expect(page.locator('#panel-kanban .kanban-card').first()).toBeVisible();
    const tabTitles = page.locator('.title-bar-tab');
    await expect(tabTitles.nth(0)).toContainText('Second Project - Tasks');
    await expect(tabTitles.nth(1)).toContainText('Standard Project - Tasks');
    // The project's tasks first; the list asked once they were in, its answer still held
    const asked = tasksServer.commands.map((c) => c.command);
    expect(asked.indexOf('project_tasks')).toBeGreaterThanOrEqual(0);
    expect(asked.indexOf('project_tasks')).toBeLessThan(asked.indexOf('list_projects'));
    // With the tag it was kept with: an unchanged list costs atm nothing
    answer();
    await expect.poll(() => tasksServer.reloads.find((r) => r.command === 'list_projects')?.body).toBe(false);
    // No tab was ever named by a project's ID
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
    // The list held: the other project's board comes from its own data, the list it has deciding the page
    let answer = () => {};
    tasksServer.listProjectsHeld = new Promise<void>((resolve) => (answer = resolve));
    await page.locator('.title-bar-tab [role="tab"]').nth(1).click();
    await expect(page.locator('#dashboard-title')).toHaveText(/^(Second|Minimal) Project - Tasks/);
    // Its own board: the minimal project's one task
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
    // The list's address, with the scope the page adds to it
    const atList = new RegExp(`^${list}(\\?|$)`);
    await page.goto('/');
    await expect(page.locator('.title-bar-tab')).toHaveCount(3);
    await expect.poll(() => addressOf(page)).toMatch(atList);
    await expect.poll(() => tasksServer.savedTabs?.active).toBe(1);

    // A mark on this page, which a page loaded again doesn't have
    await page.evaluate(() => ((window as unknown as { beforeReload: boolean }).beforeReload = true));
    await tasksServer.chooseMenu({ kind: 'reload' });
    await expect.poll(() => tasksServer.windowCalls).toContain('reload_window');
    // A look that lands while the page is going away (its context destroyed) is no answer yet: look again
    await expect
      .poll(() =>
        page.evaluate(() => (window as unknown as { beforeReload?: boolean }).beforeReload ?? false).catch(() => true),
      )
      .toBe(false);
    // Loaded again: the same tabs, the same one shown, its page drawn
    await page.waitForLoadState('load');
    await expect(page.locator('.title-bar-tab')).toHaveCount(3);
    await expect.poll(() => addressOf(page)).toMatch(atList);
    await expect(page.locator('.task-card').first()).toBeVisible();
    await expect(page.locator('.title-bar-tab').nth(2)).toContainText('Second Project');
  });

  test('a tab dragged along the strip moves there and is kept; a plain click still selects; the bar still drags the window (T-532)', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    const first = `/projects/${tasksServer.projectId}/kanban`;
    tasksServer.restoredTabs = { addresses: [first, '/projects/second/list', '/board'], active: 0 };
    await page.goto('/');
    const tabs = page.locator('.title-bar-tab');
    await expect(tabs).toHaveCount(3);
    await expect(tabs.nth(1)).toContainText('Second Project');
    // Drag the third tab to the first place, with the mouse
    const third = (await tabs.nth(2).boundingBox())!;
    const start = (await tabs.nth(0).boundingBox())!;
    await page.mouse.move(third.x + third.width / 2, third.y + third.height / 2);
    await page.mouse.down();
    await page.mouse.move(third.x + third.width / 2 - 40, third.y + third.height / 2, { steps: 4 });
    await page.mouse.move(start.x + 20, third.y + third.height / 2, { steps: 8 });
    await page.mouse.up();
    await expect(tabs.nth(1)).toContainText('Standard Project');
    await expect(tabs.nth(2)).toContainText('Second Project');
    // Kept in that order (the tab shown has its scope in its address by now)
    await expect
      .poll(() => tasksServer.savedTabs?.addresses.map((a) => a.split('?')[0]))
      .toEqual(['/board', first, '/projects/second/list']);
    // The drag didn't select it: the first project's tab is still shown
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    // A plain click selects: the tab is chosen and the page goes to its project (not its heading's text, which turns
    // from the listed name to the project's own once its page loads)
    await tabs.nth(2).locator('[role="tab"]').click();
    await expect(tabs.nth(2).locator('[role="tab"]')).toHaveAttribute('aria-selected', 'true');
    await expect.poll(() => new URL(page.url()).pathname).toBe('/projects/second/list');
    // The bar's free space (just past the +) still moves the window
    const free = await page.evaluate(() => document.querySelector('#app-tab-new')!.getBoundingClientRect().right + 16);
    await page.locator('#app-titlebar').click({ position: { x: free, y: 10 } });
    await expect.poll(() => tasksServer.windowCalls).toContain('start_dragging');
  });

  test('what needs you (T-518, T-520): the page tells the app its workspace; the badge and notifications, off in Settings', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    // Only the workspace and the two switches: the app reads the counts and writes the notifications itself
    await expect
      .poll(() => tasksServer.needsYouCalls.at(-1))
      .toEqual({ workspace: 'default', badge: true, notify: true });
    await tasksServer.chooseMenu({ kind: 'settings' });
    await page.locator('label:has(#needs-you-badge-check)').click();
    await expect
      .poll(() => tasksServer.needsYouCalls.at(-1))
      .toEqual({ workspace: 'default', badge: false, notify: true });
    await page.locator('label:has(#needs-you-notify-check)').click();
    await expect
      .poll(() => tasksServer.needsYouCalls.at(-1))
      .toEqual({ workspace: 'default', badge: false, notify: false });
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
    // Not a page of the dashboard: the page stays where it is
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

    // No interval on the reload button, no auto-refresh in the settings
    await expect(page.locator('#reload-btn .refresh-state')).toHaveCount(0);
    await page.locator('#settings-btn').click();
    await expect(page.locator('#auto-refresh-check')).toHaveCount(0);
    await expect(page.locator('#last-loaded')).toContainText('Updates as tasks change');
    await page.keyboard.press('Escape');

    // It watches its workspace and the open project
    await expect
      .poll(() => [...tasksServer.subscriptions.values()].map((s) => `${s.workspace}/${s.project}`).sort())
      .toEqual([`default/${tasksServer.projectId}`, 'default/null']);

    // The tasks change: no poll picks it up, the app's message does
    tasksServer.use({ ...data, tasks: [{ ...task, name: 'Renamed by an agent' }, ...data.tasks.slice(1)] });
    await page.clock.runFor(30_000);
    await expect(card).toContainText(task.name);
    await tasksServer.pushChange(tasksServer.projectId);
    await expect(card).toContainText('Renamed by an agent');

    // A change the watcher missed shows when the window regains focus
    tasksServer.use({ ...data, tasks: [{ ...task, name: 'Renamed while away' }, ...data.tasks.slice(1)] });
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect(card).toContainText('Renamed while away');

    // Another project (a deep link: in-page, as the project menu goes): the first one's subscription ends, the second's
    // starts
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
    // The first load carried the tasks
    expect(tasksLoads()[0]).toEqual({ command: 'project_tasks', body: true });

    // A change message with nothing new: the page asks again, with the tag it got, and gets no body (the claims, a
    // few hundred bytes, the page asks for without its tag, in the browser too)
    const before = tasksServer.reloads.length;
    await tasksServer.pushChange(tasksServer.projectId);
    await expect.poll(() => tasksServer.reloads.slice(before).some((r) => r.command === 'project_tasks')).toBe(true);
    expect(tasksServer.reloads.slice(before).filter((r) => r.body && r.command !== 'claims')).toEqual([]);
    await expect(card).toContainText(task.name);

    // The tasks change: the next reload carries them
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
    // One line (ATM-891): its version, yours on hover; What's new opens its notes over it
    await expect(bar.locator('.update-message')).toHaveText('atm 9.9.9 is ready');
    await expect(bar.locator('.update-message')).toHaveAttribute('title', 'You have 0.34.0');
    await bar.getByRole('button', { name: 'What’s new' }).click();
    await expect(bar.locator('#update-notes')).toHaveText('- One thing.\n- Another.');
    // Nothing is installed until the click
    expect(tasksServer.updateCalls).toEqual(['check_update']);

    await page.locator('#app-update-install').click();
    await expect(bar.locator('.app-update-error')).toHaveText('Couldn’t install it: the signature does not verify');
    await expect(page.locator('#app-update-install')).toHaveText('Try again');
    expect(tasksServer.updateCalls).toEqual(['check_update', 'install_update']);

    // Not now: gone, and not offered again for this version, after a reload too
    await bar.getByRole('button', { name: 'Not now' }).click();
    await expect(bar).toHaveCount(0);
    await page.reload();
    await expect(page.locator('#dashboard-title')).toHaveText(/^Standard Project - /);
    await expect.poll(() => tasksServer.updateCalls.filter((c) => c === 'check_update').length).toBe(2);
    await expect(bar).toHaveCount(0);

    // ATM-908: the menu's Check for Updates always answers: the version put off, offered again
    await tasksServer.chooseMenu({ kind: 'check_for_updates' });
    await expect(bar.locator('.update-message')).toHaveText('atm 9.9.9 is ready');
    // Up to date, said so, until closed
    tasksServer.update = null;
    await tasksServer.chooseMenu({ kind: 'check_for_updates' });
    await expect(bar).toHaveCount(0);
    const answer = page.locator('#update-answer');
    await expect(answer).toHaveText('atm 0.34.0 is up to date');
    await answer.getByRole('button', { name: 'Close' }).click();
    await expect(answer).toHaveCount(0);
    // A check that fails says why
    tasksServer.updateCheckFails = 'the latest release couldn’t be read: offline';
    await tasksServer.chooseMenu({ kind: 'check_for_updates' });
    await expect(answer).toHaveText('Couldn’t check for updates: the latest release couldn’t be read: offline');
  });

  // ATM-891: the same one line in the tab-focused layout, inside the window, over the status bar, not covering it
  test('tab-focused, the app’s update is one line at the bottom, inside the window, above the status bar @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp({ layout: 'tab' });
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

    // Downloading: how much of how much, on a thin bar, on the line; Update gives way to it, × waits
    await page.locator('#app-update-install').click();
    await expect(bar.locator('#app-update-step')).toHaveText('Downloading… 1.0 of 4.0 MB');
    await expect(bar.locator('.app-update-progress')).toHaveAttribute('value', String(MB));
    await expect(bar.locator('.app-update-progress')).toHaveAttribute('max', String(4 * MB));
    await expect(page.locator('#app-update-install')).toHaveCount(0);
    await expect(bar.getByRole('button', { name: 'Not now' })).toBeDisabled();

    // Installed: the page asks the app to restart
    finish();
    await expect(bar.locator('#app-update-step')).toHaveText('Restarting…');
    await expect.poll(() => tasksServer.updateCalls).toEqual(['check_update', 'install_update', 'restart_app']);
    await expect(bar.locator('.app-update-progress')).toHaveCount(0);

    // Still here after the wait: installed, Restart now tries again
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
    // Help ▸ Help (the app's footer is a status bar, T-516)
    await expect(page.locator('#dashboard-title')).not.toBeEmpty();
    await tasksServer.chooseMenu({ kind: 'help' });
    const svg = page.frameLocator('#help-panel iframe').locator('svg').first();
    await expect(svg).toBeVisible({ timeout: 15_000 });
    await expect(svg).toContainText('In progress');
    // The frame came from the origin the plugin gave the page, under the bundle's hash; the pack's module was loaded
    // by the frame, by its place, never by the page (no code handed over)
    expect(frames.length).toBeGreaterThan(0);
    expect(frames.every((url) => url.startsWith(page.url().split('/').slice(0, 3).join('/') + '/assets/compmd/'))).toBe(
      true,
    );
    expect(modules.length).toBeGreaterThan(0);
    expect(modules.every((by) => by === 'frame')).toBe(true);
    expect(tasksServer.httpRequests).toEqual([]);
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
    // A commit link (RepoRef) and a link in the description (CompMD's)
    const commit = page.locator('#detail-commit a.repo-ref');
    const href = (await commit.getAttribute('href'))!;
    expect(href).toMatch(/^https:\/\/github\.com\/acme\/demo\/commit\/0f1e2d3/);
    await commit.click();
    await expect.poll(() => tasksServer.openedUrls).toEqual([href]);
    const description = page.locator('#detail-overlay');
    await description.getByRole('link', { name: 'the reset docs' }).click();
    await expect.poll(() => tasksServer.openedUrls.at(-1)).toBe('https://docs.example/reset');
    // A link within the text stays in the page, and the page stayed where it was
    await description.getByRole('link', { name: 'the endpoint' }).click();
    expect(addressOf(page)).toContain('task=T-003');
    expect(tasksServer.openedUrls).toHaveLength(2);
    await page.keyboard.press('Escape');

    // About's source link, and Help ▸ CompMD
    await tasksServer.chooseMenu({ kind: 'about' });
    const source = page.locator('#about-overlay .about-facts a').first();
    const repository = (await source.getAttribute('href'))!;
    expect(repository).toMatch(/^https:\/\//);
    await source.click();
    await expect.poll(() => tasksServer.openedUrls.at(-1)).toBe(repository);
    await page.keyboard.press('Escape');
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
    const source = page.locator('#about-overlay .about-facts a').first();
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
