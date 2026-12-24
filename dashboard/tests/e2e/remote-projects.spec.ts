// Remote projects in the app's shell (ATM-1039, docs/remote-projects-design.md §5.1, §5.2): another machine's
// projects listed with the workspace's own, marked with their machine, their pages read through the app's
// remote_request; while the machine is away, what happened over the page's last answer, and Retry now. The fixture
// plays the app's machine commands and atm on the machine.
import type { Page } from '@playwright/test';
import { expect, test, type TasksServer } from './helpers';

/** The default workspace lists `atm` of Build box's workspace `work`, which holds it and another */
async function withRemote(tasksServer: TasksServer) {
  await tasksServer.asApp();
  tasksServer
    .use('standard')
    .remoteProject({ machine: 'box', machine_name: 'Build box', workspace: 'work', all: false, id: 'atm', name: 'ATM' })
    .remoteWorkspace('box', 'work', [
      { id: 'atm', name: 'ATM', path: '/home/me/atm', data: 'minimal' },
      { id: 'other', name: 'Other', path: '/home/me/other', data: 'minimal' },
    ]);
}

test.describe('remote projects in the app', () => {
  test('listed with the workspace’s own, marked with their machine; a page read from there', async ({
    page,
    tasksServer,
  }) => {
    await withRemote(tasksServer);
    await page.goto('/');
    const row = page.locator('#app-sidebar-projects .app-sidebar-row[data-row="atm@box"]');
    // Under its machine's header (ATM-1092): the row's name without the machine, said to a screen reader only
    await expect(page.locator('#app-sidebar-projects .app-sidebar-machine[data-machine="box"]')).toHaveText(
      'Build box',
    );
    await expect(row.locator('.app-sidebar-name')).toHaveText('ATM, on Build box');
    await expect(row.locator('.app-sidebar-name .visually-hidden')).toHaveText(', on Build box');
    // Only the one the workspace names
    await expect(page.locator('#app-sidebar-projects .app-sidebar-row[data-row="other@box"]')).toHaveCount(0);
    await row.locator('[role="tab"]').click();
    // Its own name marked too (the title bar shortens it)
    await expect(page).toHaveTitle(/Minimal Project @ Build box/);
    await page.locator('#tab-kanban').click();
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    expect(tasksServer.remoteRequests).toContain('box GET api/v2/workspaces/work/projects');
    expect(
      tasksServer.remoteRequests.some((r) => r.startsWith('box GET api/v2/workspaces/work/projects/atm/tasks')),
    ).toBe(true);
    // Its board paged through its machine, as a local project's (ATM-1241): each column a page of its own
    await expect
      .poll(() =>
        tasksServer.remoteRequests.some((r) =>
          r.startsWith('box GET api/v2/workspaces/work/projects/atm/tasks?status=todo&sort=ready_first&offset=0'),
        ),
      )
      .toBe(true);
    expect(
      tasksServer.remoteRequests.some((r) => r.startsWith('box GET api/v2/workspaces/work/projects/atm/tally')),
    ).toBe(true);
    // Connected: nothing over the page
    await expect(page.locator('#remote-status')).toHaveCount(0);
  });

  // ATM-1258: a switch back made the workspace's rows from its own projects alone, before its remote ones were read:
  // the remote project's row shown closed, and All Projects shown in its place
  test('a workspace switched away from and back shows its remote project’s page as it was left', async ({
    page,
    tasksServer,
  }) => {
    await withRemote(tasksServer);
    tasksServer.workspaces(['work']);
    await page.goto('/');
    const remote = page.locator('#app-sidebar-projects .app-sidebar-row[data-row="atm@box"]');
    await remote.locator('[role="tab"]').click();
    await page.locator('#tab-list').click();
    await expect(page).toHaveTitle(/Minimal Project @ Build box/);
    const left = await page.evaluate(() => location.pathname);
    expect(left).toMatch(/\/list$/);
    const workspaces = page.locator('#sidebar-workspaces');
    for (let round = 0; round < 2; round++) {
      await workspaces.locator('.sidebar-workspace[data-id="work"]').click();
      await expect(workspaces.locator('.sidebar-workspace.current')).toHaveAttribute('data-id', 'work');
      await workspaces.locator('.sidebar-workspace[data-id="default"]').click();
      await expect(workspaces.locator('.sidebar-workspace.current')).toHaveAttribute('data-id', 'default');
      await expect.poll(() => page.evaluate(() => location.pathname)).toBe(left);
      await expect(page).toHaveTitle(/Minimal Project @ Build box/);
      await expect(remote.locator('[role="tab"]')).toHaveAttribute('aria-selected', 'true');
    }
  });

  test('an atm there of an older change API isn’t asked for pages: the board and List say to update it (ATM-1243)', async ({
    page,
    tasksServer,
  }) => {
    await withRemote(tasksServer);
    tasksServer.machineWhoami = { ...tasksServer.machineWhoami, api: '3.0' };
    await page.goto('/');
    await page.locator('#app-sidebar-projects .app-sidebar-row[data-row="atm@box"] [role="tab"]').click();
    await page.locator('#tab-kanban').click();
    const held = 'Build box runs an older atm: update it to see its tasks here.';
    await expect(page.locator('#kanban .views-held')).toHaveText(held);
    await expect(page.locator('#kanban .kanban-card')).toHaveCount(0);
    await page.locator('#tab-list').click();
    await expect(page.locator('#phases .views-held')).toHaveText(held);
    expect(tasksServer.remoteRequests.some((r) => r.includes('/atm/tasks?') && r.includes('limit='))).toBe(false);
  });

  test('its machine away: what happened over the last answer, dimmed; Retry now connects again', async ({
    page,
    tasksServer,
  }) => {
    await withRemote(tasksServer);
    await page.clock.install();
    await page.goto('/projects/atm@box/kanban');
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    await tasksServer.tellMachine(
      'box',
      { kind: 'reconnecting', retry_in: 10, why: 'connection lost' },
      'Build box offline · retrying in 10 s',
    );
    const banner = page.locator('#remote-status');
    await expect(banner).toContainText('Build box offline · retrying in 10 s');
    // ATM-1055: counted down, then retrying… once due
    await page.clock.runFor(3_000);
    await expect(banner).toContainText('Build box offline · retrying in 7 s');
    await page.clock.runFor(7_000);
    await expect(banner).toContainText('Build box offline · retrying…');
    await expect(banner).toContainText('read-only');
    await expect(page.locator('#app-main')).toHaveClass(/remote-down/);
    // The last answer stays
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();

    await page.locator('#remote-retry').click();
    await expect.poll(() => tasksServer.machineCalls.map((c) => c.command)).toContain('retry_machine');
    await expect(banner).toHaveCount(0);
    await expect(page.locator('#app-main')).not.toHaveClass(/remote-down/);
  });

  test('connecting is a quiet line; a stopped connection says what to do', async ({ page, tasksServer }) => {
    await withRemote(tasksServer);
    tasksServer.machineStates = { box: { state: { kind: 'connecting' }, words: 'Connecting to Build box…' } };
    await page.goto('/projects/atm@box/kanban');
    const banner = page.locator('#remote-status');
    await expect(banner).toHaveClass(/quiet/);
    await expect(banner).toHaveText('Connecting to Build box…');
    await tasksServer.tellMachine(
      'box',
      { kind: 'endpoint_unavailable' },
      'atm isn’t running on Build box: run atm service start there',
    );
    await expect(banner).toHaveClass(/stopped/);
    await expect(page.locator('#remote-retry')).toHaveText('Retry');
  });

  // ATM-1040 (§5.3): its pages are /projects/<id>@<machine>/…, the @ as it is
  test('its address keeps its machine, readable, from page to page', async ({ page, tasksServer }) => {
    await withRemote(tasksServer);
    await page.goto('/projects/atm%40box/kanban');
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
    await expect(page).toHaveURL(/\/projects\/atm@box\/kanban(\?|$)/);
    await page.locator('#kanban .kanban-card').first().click();
    // In the app's tabs, a task opens its own page, under the same project
    await expect(page).toHaveURL(/\/projects\/atm@box\/tasks\/T-001$/);
  });

  test('a link to a machine the app doesn’t list says so, and Add a machine… opens its dialog', async ({
    page,
    tasksServer,
  }) => {
    await withRemote(tasksServer);
    tasksServer.machines = [{ id: 'box', name: 'Build box', host: 'box.lan' }];
    await page.goto('/projects/atm@home/kanban');
    const note = page.locator('#unknown-machine');
    await expect(note.locator('h2')).toHaveText('No machine “home”');
    await page.locator('#unknown-machine-add').click();
    await expect(page.locator('#add-machine-host')).toBeVisible();
  });

  test('a project its machine has that the workspace doesn’t list: by the machine’s name, to add it', async ({
    page,
    tasksServer,
  }) => {
    await withRemote(tasksServer);
    tasksServer.machines = [{ id: 'box', name: 'Build box', host: 'box.lan' }];
    await page.goto('/projects/other@box');
    await expect(page.locator('#unknown-project h2')).toHaveText('No project “other” on Build box');
    await page.locator('#unknown-project-configure').click();
    await expect(page).toHaveURL(/\/workspaces/);
  });

  // ATM-1053 (§3.1): the Workspaces screen lists them after the workspace's own, by machine, and counts them
  test('on the Workspaces screen, by machine after its own, counted with them', async ({ page, tasksServer }) => {
    await withRemote(tasksServer);
    tasksServer.machines = [{ id: 'box', name: 'Build box', host: 'box.lan' }];
    tasksServer.machineStates = { box: { state: { kind: 'offline' }, words: 'Build box is offline' } };
    await page.goto('/workspaces?w=default');
    const group = page.locator('#workspace-editor .workspace-machine-group[data-machine="box"]');
    await expect(group.locator('h3')).toHaveText('On Build box · offline');
    await expect(group.locator('.workspace-project-name')).toHaveText(['ATM']);
    const own = await page.locator('#workspace-projects > li').count();
    await expect(page.locator('#workspace-project-count')).toHaveText(String(own + 1));
  });

  // ATM-1041 (§5.4): the views across projects take the remote ones too; an offline machine's are left out, said so
  test('in the views across projects with the others; left out, said so, while its machine is offline', async ({
    page,
    tasksServer,
  }) => {
    await withRemote(tasksServer);
    await page.goto('/projects');
    await expect(page.locator('.project-card[data-id="atm@box"]')).toBeVisible();
    await page.goto('/board');
    // The fixture's projects have no active sprint: every task
    await page.locator('#board-scope [data-scope="all"]').click();
    const cards = page.locator('#overview-panel [data-project="atm@box"]');
    await expect(cards.first()).toBeVisible();

    await tasksServer.tellMachine('box', { kind: 'offline' }, 'Build box offline');
    await expect(page.locator('[data-absent="box"]')).toHaveText('Build box’s 1 project isn’t shown: offline');
    await expect(cards).toHaveCount(0);

    await tasksServer.tellMachine('box', { kind: 'connected' }, null);
    await expect(page.locator('[data-absent="box"]')).toHaveCount(0);
    await expect(cards.first()).toBeVisible();

    // A page loaded while it was offline: its projects' tasks asked for once it connects
    tasksServer.machineStates = { box: { state: { kind: 'offline' }, words: 'Build box offline' } };
    await page.reload();
    await expect(page.locator('[data-absent="box"]')).toBeVisible();
    await expect(cards).toHaveCount(0);
    await tasksServer.tellMachine('box', { kind: 'connected' }, null);
    await expect(cards.first()).toBeVisible();
  });

  test('All projects’ search and timeline ask its machine', async ({ page, tasksServer }) => {
    await withRemote(tasksServer);
    await page.goto('/timeline');
    await expect(page.locator('.tl-project[data-project="atm@box"]')).toBeVisible();
    expect(tasksServer.remoteRequests.some((r) => r.startsWith('box GET api/v2/workspaces/work/timeline?'))).toBe(true);
    await page.goto('/board');
    await page.locator('#board-scope [data-scope="all"]').click();
    await expect(page.locator('#overview-panel [data-project="atm@box"]').first()).toBeVisible();
    await page.locator('#board-search').fill('only');
    await expect.poll(() => tasksServer.remoteRequests).toContain('box GET api/v2/workspaces/work/search?q=only');
  });

  // ATM-1051 (§5.2): a change to a remote project is its route on its machine, never the app's local command
  test.describe('a change to it', () => {
    const review = {
      review: {
        id: 'r2',
        reference: 'CR-2',
        number: 2,
        title: 'The plan',
        status: 'waiting',
        tasks: [],
        author: 'claude:a',
        reviewers: [],
        created: '2026-12-14T10:00:00Z',
        updated: '2026-12-14T10:00:00Z',
      },
      summary: 'The plan, on Build box.',
      branch: 'main',
      rounds: [{ number: 1, kind: { kind: 'files' }, files: [], by: 'claude:a', at: '' }],
      chains: [],
      view: { round: 1, against: null, files: [] },
      needs_you: true,
      you: 'Ana',
    };

    async function commentOnIt(page: Page, text: string) {
      await page.getByRole('button', { name: 'Comment on the review' }).click();
      await page.locator('#review-comment-body').fill(text);
      await page.locator('.review-composer').getByRole('button', { name: 'Comment' }).click();
    }

    test('a comment on its review goes to its machine', async ({ page, tasksServer }) => {
      await withRemote(tasksServer);
      tasksServer.setReview('CR-2', review);
      await page.goto('/projects/atm@box/reviews/CR-2');
      await expect(page.locator('body')).toContainText('The plan, on Build box.');
      await commentOnIt(page, 'From here.');
      await expect
        .poll(() => tasksServer.reviewChanges.at(-1))
        .toMatchObject({ machine: 'box', method: 'POST', path: '/CR-2/comments', body: { body: 'From here.' } });
      expect(tasksServer.remoteRequests).toContain(
        'box POST api/v2/workspaces/work/projects/atm/reviews/CR-2/comments',
      );
      expect(tasksServer.machineCalls.map((c) => c.command)).not.toContain('add_review_comment');
    });

    test('while its machine is away, refused before it leaves, said once under the box', async ({
      page,
      tasksServer,
    }) => {
      await withRemote(tasksServer);
      tasksServer.setReview('CR-2', review);
      await page.goto('/projects/atm@box/reviews/CR-2');
      await expect(page.locator('body')).toContainText('The plan, on Build box.');
      await tasksServer.tellMachine('box', { kind: 'offline' }, 'Build box offline');
      await commentOnIt(page, 'While away.');
      // Under the box, which keeps what was typed; not again above the page (ATM-1049's F8)
      await expect(page.locator('.review-refused')).toContainText(
        'Not saved: Build box isn’t connected: nothing was changed.',
      );
      await expect(page.locator('#review-comment-body')).toHaveValue('While away.');
      await expect(page.locator('.review-problem')).toHaveCount(0);
      expect(tasksServer.reviewChanges).toEqual([]);
    });
  });

  test('its right-click: Copy path on its machine, then Remove from the workspace…', async ({
    page,
    context,
    tasksServer,
  }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await withRemote(tasksServer);
    await page.goto('/');
    await page
      .locator('#app-sidebar-projects .app-sidebar-row[data-row="atm@box"] [role="tab"]')
      .click({ button: 'right' });
    const menu = page.locator('#app-context-menu');
    await expect(menu.locator('.app-context-item')).toHaveText([
      'Open in New Tab',
      'Copy Link',
      'Copy path on Build box',
      /^Remove from .+…$/,
    ]);
    // Over the sidebar it opened from, not under it
    const box = (await menu.boundingBox())!;
    const onTop = await page.evaluate(
      ([x, y]) => Boolean(document.elementFromPoint(x, y)?.closest('#app-context-menu')),
      [box.x + 4, box.y + box.height / 2],
    );
    expect(onTop).toBe(true);
    await menu.locator('[data-item="copy-path"]').click();
    await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe('/home/me/atm');
    expect(tasksServer.workspaceChanges).toEqual([]);
  });

  // ATM-1107: a remote project leaves the workspace, after the Workspaces screen's question, nothing on its machine
  test.describe('removed from the workspace', () => {
    const row = (page: Page) => page.locator('#app-sidebar-projects .app-sidebar-row[data-row="atm@box"]');
    const removed = (tasksServer: TasksServer) =>
      tasksServer.workspaceChanges.filter((c) => c.method === 'remove_remote_project').map((c) => c.path);

    test('from its right-click: asked on the Workspaces screen, naming its tab, then gone from the sidebar', async ({
      page,
      tasksServer,
    }) => {
      await withRemote(tasksServer);
      await page.goto('/');
      await row(page).locator('[role="tab"]').click();
      await expect(page).toHaveTitle(/Minimal Project @ Build box/);
      await row(page).locator('[role="tab"]').click({ button: 'right' });
      await page.locator('#app-context-menu [data-item="remove"]').click();
      const asking = page.locator('.workspace-project.remote[data-entry="work atm"] #workspace-remove-panel');
      await expect(asking).toContainText('Remove ATM on Build box?');
      await expect(asking).toContainText('Nothing on Build box changes');
      await expect(asking).toContainText('Its 1 open tab in this window closes.');
      expect(removed(tasksServer)).toEqual([]);
      await page.locator('#workspace-remove-confirm').click();
      await expect(page.locator('#workspace-editor .workspace-machine-group')).toHaveCount(0);
      expect(removed(tasksServer)).toEqual(['default/box/work/atm']);
      // The app's watcher tells of the workspace's list, and the sidebar lists it no more
      await tasksServer.pushChange();
      await expect(row(page)).toHaveCount(0);
    });

    test('from its row on the Workspaces screen; Cancel removes nothing', async ({ page, tasksServer }) => {
      await withRemote(tasksServer);
      await page.goto('/workspaces?w=default');
      const remove = page.getByRole('button', { name: /^Remove ATM on Build box from / });
      await remove.click();
      await page.getByRole('button', { name: 'Cancel' }).click();
      await expect(page.locator('#workspace-remove-panel')).toHaveCount(0);
      expect(removed(tasksServer)).toEqual([]);
      await remove.click();
      await page.locator('#workspace-remove-confirm').click();
      await expect(page.locator('#workspace-editor .workspace-machine-group')).toHaveCount(0);
      expect(removed(tasksServer)).toEqual(['default/box/work/atm']);
    });
  });
});
