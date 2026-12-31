import path from 'node:path';
import type { Page } from '@playwright/test';
import {
  ALL_FEATURES,
  board,
  boardCard,
  EVERYTHING,
  expect,
  loadFixture,
  openDashboard,
  openView,
  sprintNumbers,
  summary,
  test,
  follow,
} from './helpers';

async function sectionScreenshot(page: Page, name: string) {
  const section = page.locator('.view-panels');
  await section.scrollIntoViewIfNeeded();
  await expect
    .poll(() => page.evaluate(() => document.querySelector('.topbar')!.classList.contains('scrolled') === scrollY > 8))
    .toBe(true);
  await expect(section).toHaveScreenshot(name, {
    mask: [page.locator('#version-chip'), page.locator('#footer-version')],
    stylePath: [
      path.join(import.meta.dirname, 'screenshot.css'),
      path.join(import.meta.dirname, 'section-screenshot.css'),
    ],
  });
}

test.skip(process.platform !== 'linux', 'Linux baselines: pnpm run test:e2e:visual (Docker)');

for (const fixture of ['standard', 'large-90', 'empty', 'edge-cases']) {
  test.describe(`visual: ${fixture}`, () => {
    test.beforeEach(async ({ page, tasksServer }) => {
      await openDashboard(page, tasksServer, fixture, { tab: 'graph' });
      await expect(page.locator('#subtitle')).toContainText(/\d+ tasks/);
    });

    if (fixture === 'standard') {
      test('full page', async ({ page }) => {
        await expect(page).toHaveScreenshot(`${fixture}-page.png`, {
          fullPage: true,
          mask: [
            page.locator('#version-chip'),
            page.locator('#footer-version'),
            page.locator('#auto-refresh-interval'),
          ],
          stylePath: path.join(import.meta.dirname, 'screenshot.css'),
        });
      });
    }

    test('dependency graph', async ({ page }) => {
      await sectionScreenshot(page, `${fixture}-graph.png`);
    });
  });
}

test('visual: detail panel', async ({ page, tasksServer }) => {
  await openDashboard(page, tasksServer, 'standard', { tab: 'list' });
  await page.locator('.task-card[data-id="T-004"] .task-name').click();
  await expect(page.locator('#detail-panel')).toHaveScreenshot('standard-detail.png');
});

for (const fixture of ['standard', 'kanban']) {
  test(`visual: kanban board (${fixture})`, async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer.withAtmSummary(), fixture);
    await openView(page, 'kanban');
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    await sectionScreenshot(page, `${fixture}-kanban.png`);
  });
}

test('visual: progress tab', async ({ page, tasksServer }) => {
  await page.clock.setFixedTime(new Date('2026-04-06T12:00:00Z'));
  await openDashboard(page, tasksServer, 'progress');
  await openView(page, 'progress');
  await expect(page.locator('#burndown svg')).toBeVisible();
  await sectionScreenshot(page, 'progress-progress.png');
});

test('visual: list tab', async ({ page, tasksServer }) => {
  await page.clock.setFixedTime(new Date('2026-04-14T12:00:00Z'));
  await openDashboard(page, tasksServer, 'standard', { tab: 'list' });
  await sectionScreenshot(page, 'standard-list.png');
});

const AGENTS_NOW = new Date('2026-04-01T12:00:00Z');

test('visual: agents tab', async ({ page, tasksServer }) => {
  await page.clock.setFixedTime(AGENTS_NOW);
  await openDashboard(page, tasksServer, 'agents', { tab: 'agents' });
  await expect(page.locator('.agent-bar').first()).toBeVisible();
  await sectionScreenshot(page, 'agents-agents.png');
});

test('visual: agents tab, zoomed in', async ({ page, tasksServer }) => {
  await page.clock.setFixedTime(AGENTS_NOW);
  await openDashboard(page, tasksServer, 'agents', { tab: 'agents' });
  await page.getByRole('button', { name: 'Zoom in' }).click();
  await sectionScreenshot(page, 'agents-agents-zoomed.png');
});

test('visual: project tab', async ({ page, tasksServer }) => {
  await page.setViewportSize({ width: 1280, height: 1100 });
  await page.clock.setFixedTime(AGENTS_NOW);
  await openDashboard(page, tasksServer, 'agents', { tab: 'project' });
  await expect(page.locator('#project-info')).toBeVisible();
  await sectionScreenshot(page, 'agents-project.png');
});

test('visual: progress and activity details', async ({ page, tasksServer }) => {
  await page.clock.setFixedTime(AGENTS_NOW);
  await openDashboard(page, tasksServer, 'agents');
  await page.locator('#progress-card').click();
  await expect(page.locator('#progress-panel')).toHaveScreenshot('agents-progress-panel.png');
  await page.locator('#activity-card').click();
  await expect(page.locator('#activity-panel')).toHaveScreenshot('agents-activity-panel.png');
});

test('visual: top bar with the filter panel open', async ({ page, tasksServer }) => {
  await openDashboard(page, tasksServer, 'standard');
  await page.locator('#filters-toggle').click();
  await page.locator('.filter-btn[data-filter="type"][data-value="feature"]').click();
  await page.locator('#task-search').fill('user');
  await expect(page.locator('header.topbar')).toHaveScreenshot('standard-topbar-filters.png', {
    mask: [page.locator('#version-chip')],
  });
  await expect(page.locator('#filter-panel')).toHaveScreenshot('standard-filter-panel.png');
});

test.describe('visual: light mode', () => {
  test.use({ colorScheme: 'light' });

  test('full page', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard', { tab: 'graph' });
    await expect(page.locator('html')).toHaveAttribute('data-mode', 'light');
    await expect(page).toHaveScreenshot('light-standard-page.png', {
      fullPage: true,
      mask: [page.locator('#version-chip'), page.locator('#footer-version'), page.locator('#auto-refresh-interval')],
      stylePath: path.join(import.meta.dirname, 'screenshot.css'),
    });
  });

  test('dependency graph', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'large-90', { tab: 'graph' });
    await sectionScreenshot(page, 'light-large-90-graph.png');
  });

  test('kanban board', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer.withAtmSummary(), 'kanban');
    await openView(page, 'kanban');
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    await sectionScreenshot(page, 'light-kanban.png');
  });

  test('progress tab', async ({ page, tasksServer }) => {
    await page.clock.setFixedTime(new Date('2026-04-06T12:00:00Z'));
    await openDashboard(page, tasksServer, 'progress');
    await openView(page, 'progress');
    await expect(page.locator('#burndown svg')).toBeVisible();
    await sectionScreenshot(page, 'light-progress.png');
  });

  test('agents tab', async ({ page, tasksServer }) => {
    await page.clock.setFixedTime(AGENTS_NOW);
    await openDashboard(page, tasksServer, 'agents', { tab: 'agents' });
    await expect(page.locator('.agent-bar').first()).toBeVisible();
    await sectionScreenshot(page, 'light-agents.png');
  });

  test('activity details', async ({ page, tasksServer }) => {
    await page.clock.setFixedTime(AGENTS_NOW);
    await openDashboard(page, tasksServer, 'agents');
    await page.locator('#activity-card').click();
    await expect(page.locator('#activity-panel')).toHaveScreenshot('light-agents-activity-panel.png');
  });

  test('progress details', async ({ page, tasksServer }) => {
    await page.clock.setFixedTime(AGENTS_NOW);
    await openDashboard(page, tasksServer, 'agents');
    await page.locator('#progress-card').click();
    await expect(page.locator('#progress-panel')).toHaveScreenshot('light-agents-progress-panel.png');
  });

  test('detail panel', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard', { tab: 'list' });
    await page.locator('.task-card[data-id="T-004"] .task-name').click();
    await expect(page.locator('#detail-panel')).toHaveScreenshot('light-standard-detail.png');
  });
});

const V4_NOW = new Date('2026-04-10T12:00:00Z');

for (const mode of ['dark', 'light'] as const) {
  test.describe(`visual: v4 (${mode})`, () => {
    test.use({ colorScheme: mode });
    test.beforeEach(async ({ page, tasksServer }) => {
      await page.clock.setFixedTime(V4_NOW);
      tasksServer.archive('archive');
    });

    test('kanban board: review, blocked, stages in Done', async ({ page, tasksServer }) => {
      await openDashboard(page, tasksServer.withAtmSummary(), 'v4', { tab: 'kanban' });
      await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
      await sectionScreenshot(page, `v4-${mode}-kanban.png`);
    });

    test('list: labels, priorities, stages', async ({ page, tasksServer }) => {
      await page.clock.setFixedTime(new Date('2026-04-14T12:00:00Z'));
      await openDashboard(page, tasksServer, 'v4', { tab: 'list' });
      await sectionScreenshot(page, `v4-${mode}-list.png`);
    });

    test('detail panel: notes, actors, stage', async ({ page, tasksServer }) => {
      await openDashboard(page, tasksServer, 'v4', { tab: 'list' });
      await page.locator('#list-closed-toggle').click();
      await page.locator('.task-card[data-id="T-002"] .task-name').click();
      await expect(page.locator('#detail-panel')).toHaveScreenshot(`v4-${mode}-detail.png`);
    });

    test('detail panel: a blocked task and its questions', async ({ page, tasksServer }) => {
      await openDashboard(page, tasksServer, 'v4', { tab: 'list' });
      await page.locator('.task-card[data-id="T-005"] .task-name').click();
      await expect(page.locator('#detail-panel')).toHaveScreenshot(`v4-${mode}-detail-blocked.png`);
    });

    test('header and footer', async ({ page, tasksServer }) => {
      await openDashboard(page, tasksServer, 'v4');
      await expect(page.locator('header.topbar')).toHaveScreenshot(`v4-${mode}-header.png`, {
        mask: [page.locator('#version-chip')],
      });
      await expect(page.locator('#site-footer')).toHaveScreenshot(`v4-${mode}-footer.png`, {
        mask: [page.locator('#footer-version')],
      });
    });

    test('About and Help', async ({ page, tasksServer }) => {
      await openDashboard(page, tasksServer, 'v4');
      await page.locator('#footer-about').click();
      await expect(page.locator('#settings-about')).toHaveScreenshot(`v4-${mode}-about.png`, {
        mask: [page.locator('#about-version')],
      });
      await page.goBack();
      await page.locator('#footer-help').click();
      await expect(page.locator('#help-topic .compmd')).toHaveAttribute('data-compmd', 'ready');
      await expect(page.locator('#help-topic')).toHaveScreenshot(`v4-${mode}-help.png`);
    });
  });
}

for (const mode of ['dark', 'light'] as const) {
  test(`visual: settings menu (${mode})`, async ({ page, tasksServer }) => {
    await page.addInitScript(
      (m) => localStorage.setItem('atm-dashboard', JSON.stringify({ theme: 'gruvbox', mode: m, autoRefresh: false })),
      mode,
    );
    await openDashboard(page, tasksServer, 'standard');
    await page.locator('#settings-btn').click();
    await expect(page.locator('#settings-menu')).toHaveScreenshot(`settings-menu-${mode}.png`, {
      mask: [page.locator('#last-loaded')],
    });
  });
}

for (const mode of ['dark', 'light'] as const) {
  test(`visual: review submit popup (${mode})`, async ({ page, tasksServer }) => {
    await page.emulateMedia({ colorScheme: mode });
    const review = {
      id: 'r2',
      reference: 'CR-2',
      number: 2,
      title: 'Trim the names',
      status: 'waiting',
      tasks: ['T-001'],
      author: 'claude:a',
      reviewers: [],
      created: '2026-11-17T10:00:00Z',
      updated: '2026-11-17T10:00:00Z',
    };
    tasksServer
      .setReviews({ reviews: [{ review, branch: 'dev/1', chains: 1, open: 1, needs_you: true }], you: 'Ana' })
      .setReview('CR-2', {
        review,
        summary: 'Trims the names.',
        branch: 'dev/1',
        rounds: [{ number: 1, kind: { kind: 'files' }, files: [], by: 'claude:a', at: '' }],
        chains: [
          {
            id: 't1',
            anchor: { round: 1, path: null, side: 'new', lines: null, quote: null },
            comments: [
              { id: 'c1', author: 'Ana', at: '2026-11-17T10:00:00Z', body: 'Why?', resolved: false, replies: [] },
            ],
            placed: null,
            drifted: null,
          },
        ],
        view: { round: 1, against: null, files: [] },
        needs_you: true,
        you: 'Ana',
      });
    await openDashboard(page, tasksServer, 'standard', { tab: 'reviews' });
    await page.goto(`/projects/${tasksServer.projectId}/reviews/CR-2`);
    await page.getByRole('button', { name: 'Submit' }).click();
    const popup = page.locator('.review-submit.floating[aria-label="Submit"]');
    await expect(popup.locator('[data-decision="approve"]')).toBeVisible();
    await expect(popup).toHaveScreenshot(`review-submit-popup-${mode}.png`);
  });
}

for (const mode of ['dark', 'light'] as const) {
  test(`visual: progress panel with skipped tasks (${mode})`, async ({ page, tasksServer }) => {
    await page.emulateMedia({ colorScheme: mode });
    await openDashboard(page, tasksServer, 'standard');
    await page.locator('#progress-card').click();
    await expect(page.locator('#progress-panel')).toHaveScreenshot(`progress-panel-skipped-${mode}.png`);
  });
}

for (const mode of ['dark', 'light'] as const) {
  test(`visual: update notice (${mode})`, async ({ page, tasksServer }) => {
    await page.emulateMedia({ colorScheme: mode });
    await page.clock.setFixedTime(new Date('2026-04-06T12:00:00Z'));
    await tasksServer.serverBuild('newer-build');
    await openDashboard(page, tasksServer.withAtmSummary(), 'standard');
    await expect(page.locator('#subtitle')).toContainText(/\d+ tasks/);
    await expect(page.locator('#update-notice')).toBeVisible();
    await expect(page).toHaveScreenshot(`update-notice-${mode}.png`, {
      mask: [page.locator('#version-chip'), page.locator('#footer-version')],
      stylePath: path.join(import.meta.dirname, 'screenshot.css'),
    });
  });
}

for (const mode of ['dark', 'light'] as const) {
  test(`visual: project selector (${mode})`, async ({ page, tasksServer }) => {
    await page.emulateMedia({ colorScheme: mode });
    const third = summary({ percent: 20, needs_you: { review: 1, blocked_on_user: 0 } });
    tasksServer
      .addProject('second', 'minimal', 'Second Project', summary({ percent: 75 }))
      .addProject('third', 'minimal', 'Third Project', third);
    await openDashboard(page, tasksServer, 'standard');
    await follow(page, '/projects/second');
    await expect(page.locator('#subtitle')).toContainText(/\d+ tasks/);
    await page.locator('#project-selector').click();
    await expect(page.locator('#project-menu')).toHaveScreenshot(`project-selector-${mode}.png`);
  });
}

for (const mode of ['dark', 'light'] as const) {
  test(`visual: needs-you list (${mode})`, async ({ page, tasksServer }) => {
    await page.emulateMedia({ colorScheme: mode });
    tasksServer.withAtmSummary();
    await openDashboard(page, tasksServer, 'v4', { tab: 'list' });
    await page.locator('#attention-count').click();
    await expect(page.locator('#needs-you-menu')).toHaveScreenshot(`needs-you-menu-${mode}.png`);
  });
}

for (const mode of ['dark', 'light'] as const) {
  test(`visual: projects overview (${mode})`, async ({ page, tasksServer }) => {
    await page.emulateMedia({ colorScheme: mode });
    await page.clock.setFixedTime(new Date('2026-01-01T12:00:00Z'));
    tasksServer
      .addProject(
        'busy',
        'minimal',
        'Busy Project',
        summary({
          total: 20,
          done: 9,
          skipped: 2,
          percent: 50,
          recent_sprints: [
            sprintNumbers('Setup', 5, 5, 'closed'),
            sprintNumbers('Core', 3, 7, 'closed'),
            sprintNumbers('Polish', 1, 4, 'active'),
            sprintNumbers('Ada Lovelace', 0, 2),
          ],
          active_sprint: { ...sprintNumbers('Polish', 1, 4, 'active'), due: '2026-01-04', goal: 'Card polish' },
          agents_working: 2,
          working: [
            { task: 'T-14', name: 'Kanban card polish', agent: 'claude:e5ea9db0', branch: 'dev/polish' },
            {
              task: 'T-15',
              name: 'Theme picker with a much longer name that ends in …',
              agent: 'alice',
              branch: 'main',
            },
          ],
          last_activity: '2026-01-01T11:48:00Z',
          last_done: { id: 'T-13', name: 'Status bar pinned to the bottom', completed_at: '2026-01-01T11:48:00Z' },
          stats: { started: '2025-11-12T09:00:00Z', tasks: 20, agent_minutes: 4440 },
          git: { branch: 'dev/polish', pr: { number: 12, url: 'https://github.com/acme/busy/pull/12', state: 'open' } },
        }),
      )
      .addProject(
        'asks',
        'minimal',
        'Waiting Project',
        summary({
          needs_you: { review: 1, blocked_on_user: 1 },
          next: [{ id: 'T-3', name: 'Sign-in page' }],
        }),
      )
      .goneProject('old1234', 'Old Project')
      .logo(
        'busy',
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="7" fill="#2f81f7"/>' +
          '<path d="m4.5 8.2 2.3 2.3 4.7-5" fill="none" stroke="#fff" stroke-width="2"/></svg>',
      );
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('.project-card')).toHaveCount(4);
    await expect(page.locator('.project-card[data-id="busy"] .project-logo img')).toHaveJSProperty('complete', true);
    await expect(page).toHaveScreenshot(`projects-overview-${mode}.png`, {
      mask: [page.locator('#version-chip'), page.locator('#footer-version')],
      stylePath: path.join(import.meta.dirname, 'screenshot.css'),
    });
    await page.setViewportSize({ width: 640, height: 900 });
    await expect(page.locator('#landing')).toHaveScreenshot(`projects-overview-narrow-${mode}.png`, {
      mask: [page.locator('#version-chip')],
    });
  });
}

test('visual: projects overview agents', async ({ page, tasksServer }) => {
  await page.clock.setFixedTime(new Date('2026-04-02T12:00:00Z'));
  tasksServer.use('agents');
  tasksServer.addProject('second', 'agents', 'Second Project');
  await page.goto('/agents');
  await expect(page.locator('#overview-agents .agent-info').first()).toBeVisible();
  await expect(page.locator('#overview-agents')).toHaveScreenshot('overview-agents.png');
});

for (const mode of ['dark', 'light'] as const) {
  test(`visual: all projects board (${mode})`, async ({ page, tasksServer }) => {
    await page.emulateMedia({ colorScheme: mode });
    await page.clock.setFixedTime(new Date('2026-03-01T12:00:00Z'));
    tasksServer
      .addProject(
        'shop',
        'minimal',
        'Shop',
        summary({
          last_activity: '2026-03-01T11:00:00Z',
          board: board(
            {
              todo: [boardCard('T-008', 'Password reset', { labels: ['api'] }), boardCard('T-009', 'Email templates')],
              active: [boardCard('T-007', 'Checkout flow', { by: 'claude:e5ea9db0', since: '2026-03-01T10:00:00Z' })],
              blocked: [
                boardCard('T-005', 'Choose the email provider', {
                  since: '2026-03-01T06:00:00Z',
                  waiting_on: 'agent',
                  questions: 1,
                }),
              ],
              done: [boardCard('T-003', 'Product page', { type: 'bugfix', completed_at: '2026-03-01T11:30:00Z' })],
            },
            { todo: 12 },
          ),
        }),
      )
      .addProject(
        'blog',
        'minimal',
        'Blog',
        summary({
          last_activity: '2026-03-01T11:50:00Z',
          board: board({
            todo: [boardCard('B-1', 'RSS feed', { priority: 'P1', phase: 3, labels: ['ux', 'api', 'seo'] })],
            blocked: [
              boardCard('B-2', 'Pick a theme', { since: '2026-03-01T11:00:00Z', waiting_on: 'user', questions: 2 }),
            ],
            done: [boardCard('B-4', 'Drafts', { type: 'docs', completed_at: '2026-03-01T11:55:00Z' })],
          }),
        }),
      );
    await openDashboard(page, tasksServer, 'standard');
    await openView(page, 'board', { overview: true });
    await expect(page.locator('#projects-overview')).toHaveScreenshot(`all-projects-board-${mode}.png`);
    await page.locator('#board-group-by-project').check();
    await expect(page.locator('#projects-overview')).toHaveScreenshot(`all-projects-board-grouped-${mode}.png`);
  });
}

for (const theme of [
  'nord',
  'solarized',
  'catppuccin',
  'tokyo-night',
  'ayu',
  'night-owl',
  'gruvbox',
  'noctis',
  'sublime-material',
  'high-contrast',
  'sticky-notes',
  'hand-drawn',
]) {
  for (const mode of ['dark', 'light']) {
    test(`visual: theme ${theme} (${mode})`, async ({ page, tasksServer }) => {
      await page.addInitScript(
        ([t, m]) => localStorage.setItem('atm-dashboard', JSON.stringify({ theme: t, mode: m, autoRefresh: false })),
        [theme, mode],
      );
      await openDashboard(page, tasksServer.withAtmSummary(), 'kanban');
      await openView(page, 'kanban');
      await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
      await expect(page.locator('#kanban .kanban-column').first()).toHaveScreenshot(`theme-${theme}-${mode}.png`);
    });
  }
}

test.describe('visual: the numbers while the keys are held (ATM-1321)', () => {
  test.beforeEach(async ({ page, tasksServer }) => {
    await page.clock.install();
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.link(`/projects/${tasksServer.projectId}/kanban`);
    await page.goto('/');
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
  });

  test('the sidebar', async ({ page }) => {
    await page.keyboard.down('Control');
    await page.clock.runFor(400);
    await expect(page.locator('#app-sidebar .app-sidebar-key')).toHaveCount(4);
    await expect(page.locator('#app-sidebar')).toHaveScreenshot('held-keys-sidebar.png');
  });

  test('the rail', async ({ page }) => {
    await page.locator('#app-sidebar-toggle').click();
    await page.mouse.move(600, 400);
    await expect(page.locator('#app-sidebar-rail')).toBeVisible();
    await page.keyboard.down('Control');
    await page.clock.runFor(400);
    await expect(page.locator('#app-sidebar-rail .app-sidebar-key')).toHaveCount(4);
    await expect(page.locator('#app-sidebar-rail')).toHaveScreenshot('held-keys-rail.png');
  });

  test('the tab bar', async ({ page }) => {
    await page.keyboard.down('Control');
    await page.keyboard.down('Shift');
    await page.clock.runFor(400);
    await expect(page.locator('.view-tab-key').first()).toBeVisible();
    await expect(page.locator('.view-tabs')).toHaveScreenshot('held-keys-tab-bar.png');
  });
});

test.describe('visual: the zoom shell’s rows on each platform’s look (ATM-1455)', () => {
  const platforms = [
    { name: 'macos', shell: { system_menu_bar: true, system_window_buttons: true, system_title_bar: false } },
    { name: 'linux', shell: { system_menu_bar: false, system_window_buttons: false, system_title_bar: false } },
    { name: 'windows', shell: { system_menu_bar: false, system_window_buttons: false, system_title_bar: true } },
  ];

  test.beforeEach(async ({ page, tasksServer }) => {
    await page.clock.setFixedTime(new Date('2026-04-14T12:00:00Z'));
    await tasksServer.asApp();
    await tasksServer.customize({
      ...EVERYTHING,
      features: ALL_FEATURES.map((f) => (f.feature === 'zoom_shell' ? { ...f, on: true } : f)),
    });
    tasksServer.use('standard');
  });

  for (const { name, shell } of platforms) {
    test(`row 1, the tabs, on ${name}`, async ({ page, tasksServer }) => {
      tasksServer.windowShell = shell;
      await page.goto(`/projects/${tasksServer.projectId}/kanban`);
      await page.locator('#tab-strip-new').click();
      await expect(page.locator('#tab-strip [role="tab"]')).toHaveCount(2);
      await expect(page.locator('#app-titlebar')).toHaveScreenshot(`zoom-row-1-${name}.png`);
    });
  }

  test('rows 2 and 3, the toolbar and the screen’s own bar', async ({ page, tasksServer }) => {
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    await expect(page.locator('#scope-bar #task-search')).toBeVisible();
    await expect(page.locator('#toolbar')).toHaveScreenshot('zoom-row-2.png', {
      mask: [page.locator('#version-chip')],
    });
    await expect(page.locator('#scope-bar')).toHaveScreenshot('zoom-row-3.png');
  });
});

for (const colorScheme of ['dark', 'light'] as const) {
  test.describe(colorScheme, () => {
    test.use({ colorScheme });

    test(`visual: scope bar (${colorScheme})`, async ({ page, tasksServer }) => {
      await page.clock.setFixedTime(new Date('2026-04-14T12:00:00Z'));
      await openDashboard(page, tasksServer, 'sprints', { tab: 'kanban' });
      await expect(page.locator('#scope-bar')).toHaveScreenshot(`scope-bar-${colorScheme}.png`);
    });

    test(`visual: list grouped by sprint (${colorScheme})`, async ({ page, tasksServer }) => {
      await page.clock.setFixedTime(new Date('2026-04-14T12:00:00Z'));
      await openDashboard(page, tasksServer, 'sprints', { tab: 'list' });
      await page.locator('#scope-trigger').click();
      await page.locator('.scope-choice[data-scope="all"]').click();
      await page.locator('#list-closed-toggle').click();
      await expect(page.locator('#panel-list')).toHaveScreenshot(`list-by-sprint-${colorScheme}.png`);
    });

    test(`visual: velocity (${colorScheme})`, async ({ page, tasksServer }) => {
      await page.clock.setFixedTime(new Date('2026-04-14T12:00:00Z'));
      const data = loadFixture('sprints');
      const meta = data.meta as { sprints: object[] };
      const closed = (id: string, done: number) => ({
        id,
        state: 'closed',
        report: { done: Array.from({ length: done }, (_, i) => `${id}-${i}`), carried: done % 2 ? ['x'] : [] },
      });
      meta.sprints = [closed('Alpha', 6), closed('Beta', 9), closed('Gamma', 4), closed('Delta', 11), ...meta.sprints];
      await openDashboard(page, tasksServer, data, { tab: 'progress' });
      await expect(page.locator('#velocity')).toHaveScreenshot(`velocity-${colorScheme}.png`);
    });

    test(`visual: scope menu (${colorScheme})`, async ({ page, tasksServer }) => {
      await page.clock.setFixedTime(new Date('2026-04-14T12:00:00Z'));
      await openDashboard(page, tasksServer, 'sprints', { tab: 'kanban' });
      await page.locator('#scope-trigger').click();
      await expect(page.locator('#scope-menu')).toHaveScreenshot(`scope-menu-${colorScheme}.png`);
    });

    test(`visual: release view (${colorScheme})`, async ({ page, tasksServer }) => {
      await page.clock.setFixedTime(new Date('2026-04-14T12:00:00Z'));
      await page.setViewportSize({ width: 1280, height: 1800 });
      await openDashboard(page, tasksServer, 'sprints', { tab: 'progress' });
      await page.locator('.release-row[data-release="1.0"] summary').click();
      await expect(page.locator('#release-view')).toHaveScreenshot(`release-view-${colorScheme}.png`);
    });
  });
}
