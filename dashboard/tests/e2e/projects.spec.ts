// Several projects (docs/multi-project-dashboard-proposal.md 3.2, 3.5): the landing page, #project= links, switching
// between projects with their own saved views, and a project the server doesn't list.
import { expect, openDashboard, sprintNumbers, summary, test, follow } from './helpers';

test.describe('projects', () => {
  test('with several projects, the dashboard lands on the overview; a project opens from it', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.addProject('second', 'minimal', 'Second Project');
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#landing')).toHaveAttribute('data-page', 'overview');
    await expect(page).toHaveTitle('Projects Overview');
    await expect(page.locator('#projects-grid .project-card')).toHaveCount(2);
    await page.locator('.project-card[data-id="second"] .project-card-open').click();
    await expect(page).toHaveURL(/\/projects\/second(\?sprint=[^&]+)?$/);
    await expect(page.locator('#dashboard-title')).toHaveText('Minimal Project');
    await page.goBack();
    await expect(page.locator('#landing')).toHaveAttribute('data-page', 'overview');
  });

  test('the remote projects are listed under the cards, on their machine, to open in the app (ATM-1043)', async ({
    page,
    tasksServer,
  }) => {
    tasksServer
      .addProject('second', 'minimal', 'Second Project')
      .remoteProject({
        machine: 'box',
        machine_name: 'Build box',
        workspace: 'default',
        all: false,
        id: 'atm',
        name: 'ATM',
      })
      .remoteProject({ machine: 'home', machine_name: 'home', workspace: 'work', all: true, id: null, name: null });
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#projects-grid .project-card')).toHaveCount(2);
    const rows = page.locator('#remote-projects .remote-project');
    await expect(rows).toHaveText([
      /ATM\s*on Build box: open it in the app/,
      /All projects of work\s*on home: open it in the app/,
    ]);
    // Listed only: no page of theirs to open from here
    await expect(page.locator('#remote-projects a, #remote-projects button')).toHaveCount(0);
    // Not on the other tabs, and none at all without remote projects
    await page.locator('#overview-tab-board').click();
    await expect(page.locator('#remote-projects')).toHaveCount(0);
  });

  test('Settings ▸ About is atm’s alone, from a project as from the overview: a project’s facts are its Overview tab’s (ATM-964)', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.addProject('second', 'minimal', 'Second Project');
    await openDashboard(page, tasksServer, 'standard');
    await page.locator('.project-card[data-id="second"] .project-card-open').click();
    await page.locator('#footer-about').click();
    await expect(page.locator('#settings-about')).toContainText('Version');
    await expect(page.locator('#about-project')).toHaveCount(0);
    await expect(page.locator('#about-vocab')).toHaveCount(0);
  });

  test('the title bar is the same on the overview and on a project: controls at the same place', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.addProject('second', 'minimal', 'Second Project');
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#landing')).toHaveAttribute('data-page', 'overview');
    await expect(page.locator('.topbar-controls')).toBeVisible();
    const onOverview = (await page.locator('.topbar-controls').boundingBox())!;
    await page.locator('.project-card[data-id="second"] .project-card-open').click();
    await expect(page.locator('#dashboard-title')).toHaveText('Minimal Project');
    const onProject = (await page.locator('.topbar-controls').boundingBox())!;
    expect(onOverview.x + onOverview.width).toBeCloseTo(onProject.x + onProject.width, 0);
    expect(onOverview.y).toBeCloseTo(onProject.y, 0);
  });

  test('the status bar sits at the bottom of the window on every page, however short', async ({
    page,
    tasksServer,
  }) => {
    const footerAtBottom = async () => {
      const box = (await page.locator('#site-footer').boundingBox())!;
      const height = page.viewportSize()!.height;
      expect(box.y + box.height).toBeCloseTo(height, 0);
    };
    // The project page
    await openDashboard(page, tasksServer, 'minimal');
    await expect(page.locator('#dashboard-title')).toHaveText('Minimal Project');
    await footerAtBottom();
    // The overview, with one project card
    await page.goto('/projects');
    await expect(page.locator('#landing')).toHaveAttribute('data-page', 'overview');
    await expect(page.locator('#projects-grid .project-card')).toHaveCount(1);
    await footerAtBottom();
    // No projects yet
    tasksServer.noProjects();
    await page.goto('/');
    await page.reload();
    await expect(page.locator('#no-projects')).toBeVisible();
    await footerAtBottom();
  });

  test('the overview’s tabs sit right under the title bar, as on a project’s page (T-334)', async ({
    page,
    tasksServer,
  }) => {
    const tabsTop = async () => {
      const main = (await page.locator('#app-main').boundingBox())!;
      const tab = (await page.locator('.view-tab[aria-selected="true"]').first().boundingBox())!;
      return tab.y - main.y;
    };
    await openDashboard(page, tasksServer, 'minimal');
    await expect(page.locator('#dashboard-title')).toHaveText('Minimal Project');
    const onProject = await tabsTop();
    await page.goto('/projects');
    await expect(page.locator('#projects-grid .project-card')).toHaveCount(1);
    expect(await tabsTop()).toBe(onProject);
  });

  test('with one project, the dashboard opens it right away', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project');
    await expect(page.locator('#landing')).toHaveCount(0);
  });

  test('#project= links to a project; switching keeps each project’s own view', async ({ page, tasksServer }) => {
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.use('standard');
    await page.goto('/projects/second');
    await expect(page.locator('#dashboard-title')).toHaveText('Minimal Project');
    await page.locator('#task-search').fill('nothing matches this');
    await expect(page.locator('.task-card')).toHaveCount(0);

    await follow(page, `/projects/${tasksServer.projectId}`);
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project');
    await expect(page.locator('#task-search')).toHaveValue('');

    await follow(page, '/projects/second');
    await expect(page.locator('#dashboard-title')).toHaveText('Minimal Project');
    await expect(page.locator('#task-search')).toHaveValue('nothing matches this');
  });

  // ATM-904 (docs/ui-simplification-design.md §4): the app's Projects rows, as a menu
  test('the selector lists the projects in the workspace’s order, with progress, then All Projects; choosing one opens it', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.addProject('second', 'minimal', 'Second Project', summary({ percent: 75 }));
    tasksServer.use('standard');
    await page.goto(`/projects/second`);
    await page.locator('#project-selector').click();
    await expect(page.locator('#project-filter')).toBeFocused();
    await expect(page.locator('#project-options [role=option]')).toHaveText([
      'Standard Project',
      'Second Project',
      'All Projects',
    ]);
    await expect(page.locator('#project-option-overview')).toHaveClass(/\ball\b/);
    // Nothing after the projects: Workspaces… is the ⋯ menu’s (ATM-964)
    await expect(page.locator('#project-menu > :last-child')).toHaveId('project-options');
    await expect(page.locator('[data-id="second"]')).toHaveAttribute('aria-selected', 'true');
    await expect(page.locator('[data-id="second"] .project-option-fill')).toHaveAttribute('style', /width: 75%/);
    await page.locator(`.project-option[data-id="${tasksServer.projectId}"]`).click();
    await expect(page.locator('#dashboard-title')).toHaveText('Standard Project');
    await expect(page.locator('#project-menu')).toHaveCount(0);
  });

  test('the selector by keyboard: type to filter, arrows, Enter; Escape closes', async ({ page, tasksServer }) => {
    tasksServer.addProject('second', 'minimal', 'Second Project').addProject('third', 'minimal', 'Third Project');
    await openDashboard(page, tasksServer, 'standard');
    await page.locator('.project-card[data-id="second"] .project-card-open').click();
    await page.locator('#project-selector').click();
    // Focus moves to the field once the popover has opened (Bits UI, T-431)
    await expect(page.locator('#project-filter')).toBeFocused();
    await page.keyboard.type('thi');
    await expect(page.locator('#project-options [role=option]')).toHaveText(['Third Project']);
    await page.keyboard.press('Enter');
    await expect(page).toHaveURL(/\/projects\/third(\?sprint=[^&]+)?$/);

    await page.locator('#project-selector').click();
    await expect(page.locator('#project-filter')).toBeFocused();
    // The highlight starts on the current project; the arrows move it (Bits UI's Combobox, ATM-745)
    const filter = page.locator('#project-filter');
    await expect(filter).toHaveAttribute('aria-activedescendant', 'project-option-third');
    await page.keyboard.press('ArrowDown');
    await expect(filter).toHaveAttribute('aria-activedescendant', 'project-option-overview');
    for (let i = 0; i < 3; i++) await page.keyboard.press('ArrowUp');
    await expect(filter).toHaveAttribute('aria-activedescendant', `project-option-${tasksServer.projectId}`);
    // Home and End move the caret in the filter, as the WAI-ARIA combobox pattern has them, not the highlight
    await page.keyboard.press('End');
    await expect(filter).toHaveAttribute('aria-activedescendant', `project-option-${tasksServer.projectId}`);
    await page.keyboard.press('Escape');
    await expect(page.locator('#project-menu')).toHaveCount(0);
    await expect(page.locator('#project-selector')).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(page.locator('#project-filter')).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
    await expect(page.locator('#landing')).toHaveAttribute('data-page', 'overview');
  });

  test('each project remembers its own tab: three left on three tabs show theirs, after a reload too; a link names its own (ATM-1074)', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.addProject('second', 'minimal', 'Second Project').addProject('third', 'minimal', 'Third Project');
    await openDashboard(page, tasksServer, 'standard');
    const first = tasksServer.projectId;
    const shown = page.locator('[id^="tab-"][aria-selected="true"]');
    const choose = async (id: string, tab: string) => {
      await page.locator('#project-selector').click();
      await page.locator(`.project-option[data-id="${id}"]`).click();
      await expect(page).toHaveURL(new RegExp(`/projects/${id}(/|\\?|$)`));
      await expect(shown).toHaveAttribute('id', `tab-${tab}`);
    };
    await page.locator(`.project-card[data-id="${first}"] .project-card-open`).click();
    // Each opened for the first time on its first tab, not the tab the one before was left on; then left on its own
    const own: Record<string, string> = { [first]: 'list', second: 'inbox', third: 'timeline' };
    await expect(shown).toHaveAttribute('id', 'tab-kanban');
    await page.locator(`#tab-${own[first]}`).click();
    for (const id of ['second', 'third']) {
      await choose(id, 'kanban');
      await page.locator(`#tab-${own[id]}`).click();
      await expect(shown).toHaveAttribute('id', `tab-${own[id]}`);
    }
    for (const id of [first, 'second', 'third', 'second', first]) await choose(id, own[id]);
    // Kept by the browser: after a reload, still each its own
    await page.reload();
    for (const id of ['third', 'second', first]) await choose(id, own[id]);
    // A link naming a tab opens it, and that tab becomes the project's own
    await follow(page, '/projects/second/list');
    await expect(shown).toHaveAttribute('id', 'tab-list');
    await choose('third', own.third);
    await choose('second', 'list');
  });

  test('a badge on the selector counts what needs you in the other projects', async ({ page, tasksServer }) => {
    tasksServer.addProject('second', 'minimal', 'Second', summary({ needs_you: { review: 2, blocked_on_user: 1 } }));
    tasksServer.addProject('third', 'minimal', 'Third', summary());
    await openDashboard(page, tasksServer, 'standard');
    await page.locator('.project-card[data-id="third"] .project-card-open').click();
    await expect(page.locator('#other-projects-need')).toHaveText('3');
    await page.locator('#project-selector').click();
    await expect(page.locator('[data-id="second"] .project-option-dot')).toHaveCount(1);
    await expect(page.locator('[data-id="third"] .project-option-dot')).toHaveCount(0);
    await page.locator('.project-option[data-id="second"]').click();
    await expect(page.locator('#other-projects-need')).toHaveCount(0);
  });

  test('overview cards: progress, agents, last activity; needs you first', async ({ page, tasksServer }) => {
    await page.clock.setFixedTime(new Date('2026-01-01T12:00:00Z'));
    tasksServer
      .addProject(
        'busy',
        'minimal',
        'Busy',
        summary({
          total: 20,
          done: 9,
          skipped: 2,
          percent: 50,
          agents_working: 2,
          // A server before 0.18 sends no working list (undefined isn't serialized): the card counts the agents
          working: undefined,
          last_activity: '2026-01-01T11:48:00Z',
        }),
      )
      .addProject('asks', 'minimal', 'Asks', summary({ needs_you: { review: 1, blocked_on_user: 1 } }));
    await openDashboard(page, tasksServer, 'standard');
    const cards = page.locator('.project-card');
    await expect(cards.locator('.project-card-name')).toHaveText(['Asks', 'Busy', 'Standard Project']);
    const busy = page.locator('.project-card[data-id="busy"]');
    // No sprints: one ring for all its tasks
    await expect(busy.locator('.project-card-ring svg')).toHaveAttribute('aria-label', 'All tasks: 9 of 18 done');
    await expect(busy.locator('.project-card-progress')).toHaveAttribute('title', '9 / 18 done · 2 skipped (50%)');
    await expect(busy.locator('.project-card-phase')).toHaveText('No sprints yet');
    await expect(busy.locator('.project-card-agents')).toHaveText('2 agents working');
    await expect(busy.locator('.project-card-last')).toHaveText('12 m ago');
    await expect(page.locator('.project-card[data-id="asks"] .project-card-need')).toHaveText('2 need you');
  });

  // T-193: up to 4 rings, one per recent sprint, never wrapping, at the narrowest card (the grid's 280px minimum, two
  // columns) and on a phone (one column, narrower still)
  for (const width of [620, 340]) {
    test(`overview cards: the recent sprints' rings sit on one row (${width}px window)`, async ({
      page,
      tasksServer,
    }) => {
      await page.setViewportSize({ width, height: 800 });
      const recent_sprints = [14, 15, 16, 17].map((n) => sprintNumbers(`Sprint name ${n}`, 3, 4));
      tasksServer.addProject('busy', 'minimal', 'Busy', summary({ recent_sprints }));
      await openDashboard(page, tasksServer, 'standard');
      const card = page.locator('.project-card[data-id="busy"]');
      await expect(card.locator('.project-card-ring')).toHaveCount(4);
      await expect(card.locator('.project-card-ring svg').first()).toHaveAttribute(
        'aria-label',
        'Sprint name 14: 3 of 4 done',
      );
      const layout = await card.evaluate((el) => {
        const row = el.querySelector('.project-card-rings')!;
        const boxes = [...row.querySelectorAll('.project-card-ring')].map((r) => r.getBoundingClientRect());
        const inner = el.getBoundingClientRect();
        return {
          cardWidth: Math.round(inner.width),
          oneRow: new Set(boxes.map((b) => Math.round(b.top))).size === 1,
          inside: boxes.every((b) => b.left >= inner.left && b.right <= inner.right),
          ringsVisible: boxes.every((b) => b.width >= 32),
        };
      });
      expect(layout.cardWidth).toBeLessThanOrEqual(width === 620 ? 280 : 292);
      expect(layout).toMatchObject({ oneRow: true, inside: true, ringsVisible: true });
    });
  }

  // T-190: a long sprint name is cut off on one line instead of wrapping and pushing the foot down
  test('overview cards: a long sprint name stays on one line; the feet of a row line up', async ({
    page,
    tasksServer,
  }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    const name = 'A very long sprint name that would never fit on one line of a project card, not even close';
    const older = { working: undefined, next: undefined, last_done: undefined, git: undefined };
    const active = { ...sprintNumbers(name, 2, 9, 'active'), goal: null };
    tasksServer
      .addProject('long', 'minimal', 'Long', summary({ ...older, recent_sprints: [active], active_sprint: active }))
      .addProject('short', 'minimal', 'Short', summary({ ...older, agents_working: 1 }));
    await openDashboard(page, tasksServer, 'standard');
    const line = page.locator('.project-card[data-id="long"] .project-card-phase');
    await expect(line.locator('.project-card-phase-name')).toHaveText(name);
    await expect(line.locator('.project-card-phase-count')).toBeVisible();
    const geometry = await page.evaluate(() => {
      const phase = document.querySelector('.project-card[data-id="long"] .project-card-phase')!;
      const count = phase.querySelector('.project-card-phase-count')!.getBoundingClientRect();
      const feet = [...document.querySelectorAll('.project-card')]
        .map((c) => c.querySelector('.project-card-foot')?.getBoundingClientRect())
        .filter((b) => b !== undefined);
      return {
        oneLine: phase.getBoundingClientRect().height < 24,
        countInside: count.right <= phase.getBoundingClientRect().right + 0.5,
        feetLevel: new Set(feet.map((b) => Math.round(b.top))).size === 1,
        cards: feet.length,
      };
    });
    expect(geometry).toEqual({ oneLine: true, countInside: true, feetLevel: true, cards: 2 });
  });

  // T-209: the approved order, and every section at the same height on the cards of a row, whatever they hold
  test('overview cards: the sections in the approved order, level across a row', async ({ page, tasksServer }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    const claim = { task: 'T-1', name: 'Build', agent: 'claude:e5ea9db0', branch: 'dev/x' };
    tasksServer
      .addProject(
        'full',
        'minimal',
        'Full',
        summary({
          recent_sprints: [sprintNumbers('One', 1, 2)],
          working: [claim],
          git: { branch: 'dev/x', pr: { number: 4, url: null, state: 'open' } },
          last_done: { id: 'T-0', name: 'Setup', completed_at: '2026-01-01T00:00:00Z' },
          description: 'What this project is for',
        }),
      )
      .addProject('empty', 'minimal', 'Empty', summary());
    await openDashboard(page, tasksServer, 'standard');
    // Once both cards are there: measured at once, the page could still be empty
    await expect(page.locator('.project-card[data-id="full"], .project-card[data-id="empty"]')).toHaveCount(2);
    const sections = [
      '.project-card-head',
      '.project-card-progress',
      '.project-card-work',
      '.project-card-git',
      '.project-card-foot',
    ];
    const layout = await page.evaluate((selectors) => {
      const tops = (id: string) => {
        const card = document.querySelector(`.project-card[data-id="${id}"]`)!;
        return selectors.map((s) => Math.round(card.querySelector(s)!.getBoundingClientRect().top));
      };
      return { full: tops('full'), empty: tops('empty') };
    }, sections);
    // Top to bottom in that order, and level with the other card's
    expect(layout.full).toEqual([...layout.full].sort((a, b) => a - b));
    expect(layout.empty).toEqual(layout.full);
    // The whole count lives in the rings' tooltip; the description on the name
    await expect(page.locator('.project-card[data-id="full"] .project-card-counts')).toHaveCount(0);
    await expect(page.locator('.project-card[data-id="full"] .project-card-open')).toHaveAttribute(
      'title',
      /^Full\nWhat this project is for\n/,
    );
  });

  // T-194 review, T-335: one line for every card's name, so a long one doesn't push its card's rings below the others'
  test('overview cards: a long project name takes one line; the rings of a row line up', async ({
    page,
    tasksServer,
  }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    const recent_sprints = [sprintNumbers('One', 1, 2)];
    const long = 'A project with a very long name that would take three or more lines on a card of this width';
    tasksServer
      .addProject('long', 'minimal', long, summary({ recent_sprints }))
      .addProject('short', 'minimal', 'Short', summary({ recent_sprints }));
    await openDashboard(page, tasksServer, 'standard');
    const name = page.locator('.project-card[data-id="long"] .project-card-name');
    await expect(name.locator('.project-card-open')).toHaveAttribute('title', new RegExp(`^${long}\\n`));
    const geometry = await page.evaluate(() => {
      const card = (id: string) => document.querySelector(`.project-card[data-id="${id}"]`)!;
      const lineHeight = parseFloat(getComputedStyle(card('long').querySelector('.project-card-name')!).lineHeight);
      const nameHeight = (id: string) => card(id).querySelector('.project-card-name')!.getBoundingClientRect().height;
      const ringsTop = (id: string) => card(id).querySelector('.project-card-rings')!.getBoundingClientRect().top;
      return {
        oneLine: nameHeight('long') <= lineHeight + 1,
        sameNameHeight: Math.round(nameHeight('long')) === Math.round(nameHeight('short')),
        ringsLevel: Math.round(ringsTop('long')) === Math.round(ringsTop('short')),
      };
    });
    expect(geometry).toEqual({ oneLine: true, sameNameHeight: true, ringsLevel: true });
  });

  // T-207: who works on what, by name, or what comes next; T-335: a mini task card on a stack, as tall on every card
  test('overview cards: the tasks at work or next, by name, in a section of the same height on every card', async ({
    page,
    tasksServer,
  }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    const claim = (task: string, name: string) => ({ task, name, agent: 'claude:e5ea9db0', branch: 'dev/x' });
    tasksServer
      .addProject(
        'busy',
        'minimal',
        'Busy',
        summary({
          agents_working: 3,
          working: [claim('T-1', 'Build the board'), claim('T-2', 'Write the tests'), claim('T-3', 'Polish')],
        }),
      )
      .addProject('idle', 'minimal', 'Idle', summary({ next: [{ id: 'T-9', name: 'Next thing' }] }))
      .addProject('done', 'minimal', 'Done', summary());
    await openDashboard(page, tasksServer, 'standard');
    const work = (id: string) => page.locator(`.project-card[data-id="${id}"] .project-card-work-line`);
    await expect(work('busy')).toHaveText([/Now\s*T-1\s*claude:e5ea9db0\s*\+2 more\s*Build the board/]);
    await expect(page.locator('.project-card[data-id="busy"] .project-card-task-layer')).toHaveCount(2);
    await expect(work('idle')).toHaveText([/Next\s*T-9\s*Next thing/]);
    await expect(work('done')).toHaveCount(0);
    const tops = await page.evaluate(() =>
      ['busy', 'idle', 'done'].map((id) => {
        const card = document.querySelector(`.project-card[data-id="${id}"]`)!;
        const box = card.querySelector('.project-card-work')!.getBoundingClientRect();
        return [Math.round(box.top), Math.round(box.height)];
      }),
    );
    expect(new Set(tops.map((t) => t.join(','))).size).toBe(1);
  });

  // T-197: each project's logo (p/<id>/logo), or its monogram, in the cards, the selector and the title bar
  test('project logos: the image when there is one, else the monogram, also when the image fails', async ({
    page,
    tasksServer,
  }) => {
    const svg =
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect width="8" height="8" fill="red"/></svg>';
    tasksServer
      .addProject('withlogo', 'minimal', 'With Logo', summary())
      .addProject('broken', 'minimal', 'Broken Logo', summary())
      .logo('withlogo', svg)
      .logo('broken', null);
    await openDashboard(page, tasksServer, 'standard');
    const logo = (id: string) => page.locator(`.project-card[data-id="${id}"] .project-logo`);
    await expect(logo('withlogo').locator('img')).toHaveJSProperty('complete', true);
    expect(
      await logo('withlogo')
        .locator('img')
        .evaluate((img: HTMLImageElement) => img.naturalWidth),
    ).toBeGreaterThan(0);
    await expect(logo('broken')).toHaveAttribute('data-initials', 'BL');
    await expect(logo('broken').locator('img')).toHaveCount(0);
    await expect(logo(tasksServer.projectId)).toHaveAttribute('data-initials', 'SP');
    for (const id of ['withlogo', 'broken', tasksServer.projectId]) {
      const box = await logo(id).boundingBox();
      expect([id, Math.round(box!.width), Math.round(box!.height)]).toEqual([id, 24, 24]);
    }

    await page.locator('#project-selector').click();
    await expect(page.locator('.project-option[data-id="withlogo"] .project-logo img')).toHaveCount(1);
    await expect(page.locator('.project-option[data-id="broken"] .project-logo')).toHaveAttribute(
      'data-initials',
      'BL',
    );
    await page.locator('.project-option[data-id="withlogo"]').click();
    await expect(page.locator('.title-row .project-logo img')).toHaveAttribute('src', '/p/withlogo/logo');
  });

  test('without the task list (an older server), “needs you” opens the Kanban filtered to review and blocked', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.addProject('asks', 'v4', 'Asks', summary({ needs_you: { review: 1, blocked_on_user: 1 } }));
    await openDashboard(page, tasksServer, 'standard');
    await page.locator('.project-card[data-id="asks"] .project-card-need').click();
    await expect(page).toHaveURL(/\/projects\/asks(\/|\?|$)/);
    await expect(page.locator('#tab-kanban')).toHaveAttribute('aria-selected', 'true');
    await expect(page.locator('.filter-chip')).toHaveText(['Status: In Review, Blocked']);
  });

  /** The detail panel is open on task `id`. */
  const expectDetail = (page: import('@playwright/test').Page, id: string) =>
    expect(page.locator('#detail-overlay.open #detail-panel h3 > span').first()).toHaveText(id);
  const T4 = { id: 'T-004', name: 'Account settings page', reason: 'review' };
  const T5 = { id: 'T-005', name: 'Choose the email provider', reason: 'blocked' };

  test('“needs you” with one task opens the project on that task', async ({ page, tasksServer }) => {
    const one = summary({ needs_you: { review: 1, blocked_on_user: 0 }, needs_you_tasks: [T4] });
    tasksServer.addProject('asks', 'v4', 'Asks', one);
    await openDashboard(page, tasksServer, 'standard');
    const chip = page.locator('.project-card[data-id="asks"] .project-card-need');
    await expect(chip).toHaveText('1 needs you');
    await chip.click();
    await expect(page).toHaveURL(/\/projects\/asks(\/|\?|$)/);
    await expectDetail(page, 'T-004');
  });

  test('“needs you” with several lists them on the card; a row opens the project on it', async ({
    page,
    tasksServer,
  }) => {
    const two = summary({ needs_you: { review: 1, blocked_on_user: 1 }, needs_you_tasks: [T4, T5] });
    tasksServer.addProject('asks', 'v4', 'Asks', two);
    await openDashboard(page, tasksServer, 'standard');
    const card = page.locator('.project-card[data-id="asks"]');
    await card.locator('.project-card-need').click();
    const rows = card.locator('.needs-you-menu .needs-you-row');
    await expect(rows.locator('.needs-you-reason')).toHaveText(['in review', 'blocked on a question']);
    await expect(rows.first()).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
    await expect(page).toHaveURL(/\/projects\/asks(\/|\?|$)/);
    await expectDetail(page, 'T-005');
  });

  // T-332: on a card in the first column, the list (lined up with the chip's right edge) ran off the window's left
  for (const width of [1280, 700, 420]) {
    test(`the “needs you” list stays inside the window, on the first card and the last (${width}px window)`, async ({
      page,
      tasksServer,
    }) => {
      await page.setViewportSize({ width, height: 900 });
      // With motion: a hovered card lifts (a transform), which put its list under the next card
      await page.emulateMedia({ reducedMotion: 'no-preference' });
      const two = summary({ needs_you: { review: 1, blocked_on_user: 1 }, needs_you_tasks: [T4, T5] });
      // The first card's list longer than the card: it runs over the card under it (or beside it)
      const long = Array.from({ length: 14 }, (_, n) => ({ ...T4, id: `T-${100 + n}` }));
      const many = summary({ needs_you: { review: 14, blocked_on_user: 0 }, needs_you_tasks: long });
      tasksServer.addProject('asks', 'v4', 'Asks', many).addProject('more', 'v4', 'More asks', two);
      await openDashboard(page, tasksServer, 'standard');
      for (const id of ['asks', 'more']) {
        const card = page.locator(`.project-card[data-id="${id}"]`);
        await card.locator('.project-card-need').click();
        const menu = card.locator('.needs-you-menu');
        await expect(menu).toBeVisible();
        await expect
          .poll(async () => {
            const box = (await menu.boundingBox())!;
            return box.x >= 0 && box.x + box.width <= width;
          })
          .toBe(true);
        // On top of the cards around it, the next card's too (Hakan: the first card's list showed under the second's);
        // in view first, as the page above the cards (All's last two weeks, ATM-829) can put it below the window
        // (centered: at the top it would be under the pinned title bar)
        await menu.evaluate((list) => list.scrollIntoView({ block: 'center' }));
        expect(
          await menu.evaluate((list) => {
            const box = list.getBoundingClientRect();
            const at = [0.05, 0.25, 0.5, 0.75, 0.95];
            return at.every((fx) =>
              at.every((fy) => {
                const hit = document.elementFromPoint(box.x + box.width * fx, box.y + box.height * fy);
                return !!hit && list.contains(hit);
              }),
            );
          }),
        ).toBe(true);
        await page.keyboard.press('Escape');
        await expect(menu).toBeHidden();
      }
    });
  }

  test('Hide inactive projects: projects with nothing open and nothing done lately; remembered', async ({
    page,
    tasksServer,
  }) => {
    await page.clock.setFixedTime(new Date('2026-03-01T12:00:00Z'));
    const idle = summary({
      total: 5,
      done: 5,
      percent: 100,
      last_activity: '2026-01-01T00:00:00Z',
    });
    tasksServer.addProject('idle', 'minimal', 'Idle', idle).addProject('open', 'minimal', 'Open', summary());
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#active-projects-only')).toBeChecked();
    await expect(page.locator('.project-card[data-id="idle"]')).toHaveCount(0);
    // T-333 review: says what it does, and how many it hides (or would)
    await expect(page.locator('label.projects-active-only')).toHaveText('Hide inactive projects (1)');
    await page.locator('#active-projects-only').uncheck();
    await expect(page.locator('.project-card[data-id="idle"]')).toHaveCount(1);
    await expect(page.locator('#projects-hidden')).toHaveText('(1)');
    await page.reload();
    await expect(page.locator('#active-projects-only')).not.toBeChecked();
  });

  test('Hide inactive projects shows only when there is a project it would hide', async ({ page, tasksServer }) => {
    tasksServer.addProject('open', 'minimal', 'Open', summary()).addProject('also', 'minimal', 'Also', summary());
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('.project-card')).toHaveCount(3);
    await expect(page.locator('#active-projects-only')).toHaveCount(0);
  });

  test('overview cards: one line of stats (T-255)', async ({ page, tasksServer }) => {
    await page.clock.setFixedTime(new Date('2026-10-26T12:00:00Z'));
    const stats = { started: '2026-08-12T12:00:00Z', tasks: 236, agent_minutes: 4440 };
    tasksServer
      .addProject('busy', 'minimal', 'Busy', summary({ stats }))
      .addProject('old', 'minimal', 'Old', summary());
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('.project-card[data-id="busy"] .project-card-stats')).toHaveText(
      // The date in the browser's locale
      /^started (12 Aug|Aug 12) · 236 tasks · 74 h agent time$/,
    );
    // An older server sends no stats: no line
    await expect(page.locator('.project-card[data-id="old"] .project-card-stats')).toHaveCount(0);
  });

  test('a project whose folder is gone says how to remove it', async ({ page, tasksServer }) => {
    tasksServer.addProject('open', 'minimal', 'Open', summary()).goneProject('old1234', 'Old Project');
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('.project-card[data-id="old1234"]')).toContainText('atm workspace prune.');
  });

  test('a project the server doesn’t list has its own page, with a way back to all projects', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.use('standard');
    await page.goto('/projects/gone123');
    await expect(page.locator('#unknown-project')).toContainText('No project “gone123”');
    await page.locator('#unknown-project a').click();
    await expect(page.locator('#landing')).toHaveAttribute('data-page', 'overview');
  });
});
