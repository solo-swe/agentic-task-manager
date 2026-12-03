// The Workspaces screen (ATM-844, docs/workspaces-sidebar-design.md §5.1) in the browser: create, add, remove and
// delete, each through the server's routes (ATM-841) with the page's session token, the fake server playing atm-lib.
import { addressOf, expect, follow, openDashboard, test } from './helpers';

test.describe('the Workspaces screen', () => {
  test('creates a workspace with its look and a project picked, and shows it in this window', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.workspaces(['work']);
    await openDashboard(page, tasksServer, 'standard');
    await page.goto('/workspaces?draft');
    const name = page.locator('#workspace-draft-name');
    await expect(name).toBeFocused();
    await expect(page.locator('#workspace-draft-create')).toBeDisabled();
    await name.fill('Work');
    await expect(page.locator('#workspace-draft-problem')).toHaveText('There is a workspace called Work already.');
    await name.fill('Side projects');
    // Its icon by a click on its mark, then on one
    await page.locator('#workspace-draft-look-trigger').click();
    await page.locator('#workspace-draft-look-menu [data-icon="flask-conical"]').click();
    await page.keyboard.press('Escape');
    await page.locator('.workspace-pick').first().click();
    await page.locator('#workspace-draft-create').click();
    await expect.poll(() => addressOf(page)).toBe('/w/side-projects/workspaces?w=side-projects');
    const sent = tasksServer.workspaceChanges.map((c) => [c.method, c.path, c.body]);
    expect(sent).toEqual([
      // The first color no workspace has: none has one here
      [
        'POST',
        '/api/v2/workspaces',
        { id: 'side-projects', name: 'Side projects', color: 'green', icon: 'flask-conical' },
      ],
      ['POST', '/api/v2/workspaces/side-projects/projects', { workspace: 'default', project: tasksServer.projectId }],
    ]);
    expect(tasksServer.workspaceChanges.every((c) => !!c.session)).toBe(true);
    // Listed, active, with its project
    const row = page.locator('.workspace-row[data-id="side-projects"]');
    await expect(row).toContainText('Side projects');
    await expect(row).toContainText('active');
    await expect(page.locator('#workspace-projects li')).toHaveCount(1);
  });

  test(
    'adds a project atm knows to a workspace, then removes it after asking',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      tasksServer.workspaces(['work']);
      await openDashboard(page, tasksServer, 'standard');
      await page.goto('/workspaces?w=work&add');
      await expect(page.locator('#workspace-add-panel')).toBeVisible();
      await expect(page.locator('#workspace-folder-app')).toHaveText('A folder is added in the atm app.');
      await page.locator('.workspace-known-project').first().click();
      await expect(page.locator('#workspace-projects li')).toHaveCount(1);
      await expect(page.locator('#workspace-known-none')).toBeVisible();
      await page.keyboard.press('Escape');
      await expect(page.locator('#workspace-project-count')).toHaveText('1');
      // Remove, on hover: asked first, saying its folder and tasks stay
      const listed = page.locator('#workspace-projects li').first();
      await listed.hover();
      await listed.locator('.workspace-remove').click();
      await expect(page.locator('#workspace-remove-panel')).toBeVisible();
      await expect(page.locator('#workspace-remove-panel')).toContainText('Its folder and its tasks stay');
      await page.locator('#workspace-remove-confirm').click();
      await expect(page.locator('#workspace-projects li')).toHaveCount(0);
      expect(tasksServer.workspaceChanges.map((c) => [c.method, c.path])).toEqual([
        ['POST', '/api/v2/workspaces/work/projects'],
        ['DELETE', `/api/v2/workspaces/work/projects/${tasksServer.projectId}`],
      ]);
    },
  );

  for (const layout of ['project', 'tab'] as const) {
    test(
      `in the app, ${layout}-focused, removes a project after asking`,
      { tag: '@webkit' },
      async ({ page, tasksServer }) => {
        tasksServer.workspaces(['work']);
        tasksServer.workspaceMembers.set('work', [
          { id: tasksServer.projectId, name: 'Fixture', path: '/p/fixture', missing: false },
        ]);
        await tasksServer.asApp({ layout });
        await openDashboard(page, tasksServer, 'standard');
        await follow(page, '/workspaces?w=work');
        const listed = page.locator('#workspace-projects li').first();
        await listed.hover();
        await listed.locator('.workspace-remove').click();
        await expect(page.locator('#workspace-remove-panel')).toBeVisible();
        await expect(page.locator('#workspace-remove-panel')).toContainText('Its folder and its tasks stay');
        await page.locator('#workspace-remove-confirm').click();
        await expect(page.locator('#workspace-projects li')).toHaveCount(0);
        await expect(page.locator('#workspace-remove-overlay')).toBeHidden();
        expect(tasksServer.workspaceChanges.map((c) => [c.method, c.path])).toEqual([
          ['remove_workspace_project', `work/${tasksServer.projectId}`],
        ]);
      },
    );
  }

  test(
    'changes a workspace’s look, and deletes it after asking; default can’t be',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      tasksServer.workspaces(['work']);
      await openDashboard(page, tasksServer, 'standard');
      await page.goto('/workspaces?w=work');
      // The name in place (the pen), the color by a click on the mark
      await page.locator('#workspace-rename').click();
      await page.locator('#workspace-name').fill('Office');
      await page.locator('#workspace-name').press('Enter');
      await expect(page.locator('.workspace-title-name')).toHaveText('Office');
      await page.locator('#workspace-look-trigger').click();
      await page.locator('#workspace-look-menu .workspace-swatch[data-color="green"]').click();
      await expect(page.locator('#workspace-look-trigger .workspace-mark')).toHaveAttribute('data-color', 'green');
      await page.keyboard.press('Escape');
      await expect(page.locator('.workspace-row[data-id="work"] .workspace-row-name')).toHaveText('Office');
      await page.locator('#workspace-delete').click();
      await expect(page.locator('#workspace-delete-dialog-panel')).toBeVisible();
      await expect(page.locator('#workspace-delete-dialog-panel')).toContainText('It lists 0 projects.');
      await page.locator('#workspace-delete-confirm').click();
      await expect(page.locator('.workspace-row[data-id="work"]')).toHaveCount(0);
      expect(tasksServer.workspaceChanges.map((c) => [c.method, c.path, c.body])).toEqual([
        ['PATCH', '/api/v2/workspaces/work', { name: 'Office' }],
        ['PATCH', '/api/v2/workspaces/work', { color: 'green' }],
        ['DELETE', '/api/v2/workspaces/work', {}],
      ]);
      // The screen stays, on the one shown; default has no Delete
      await expect.poll(() => addressOf(page)).toBe('/workspaces?w=default');
      await expect(page.locator('#workspace-delete')).toHaveCount(0);
    },
  );

  test('deletes the workspace this window shows, with its projects: the window goes to default', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.workspaces(['work']);
    tasksServer.workspaceMembers.set('work', [
      { id: tasksServer.projectId, name: 'Fixture', path: '/p/fixture', missing: false },
    ]);
    await openDashboard(page, tasksServer, 'standard');
    await page.goto('/w/work/workspaces?w=work');
    await expect(page.locator('.workspace-active-badge')).toBeVisible();
    await page.locator('#workspace-delete').click();
    await expect(page.locator('#workspace-delete-dialog-panel')).toContainText('It lists 1 project. They stay');
    await page.locator('#workspace-delete-confirm').click();
    // default's addresses have no /w/
    await expect.poll(() => addressOf(page)).toBe('/workspaces?w=default');
    await expect(page.locator('.workspace-row[data-id="work"]')).toHaveCount(0);
    await expect(page.locator('#workspace-editor')).toHaveAttribute('data-id', 'default');
  });

  test('the project chooser’s Configure Workspaces… opens the screen on the workspace shown (ATM-845)', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.workspaces(['work']);
    await openDashboard(page, tasksServer, 'standard');
    await page.goto(`/projects/${tasksServer.projectId}/kanban`);
    await page.locator('#project-selector').click();
    await expect(page.locator('#project-menu > :last-child')).toHaveText('Configure Workspaces…');
    await page.locator('#project-configure-workspaces').click();
    await expect.poll(() => addressOf(page)).toBe('/workspaces?w=default');
    await expect(page.locator('#workspace-editor')).toHaveAttribute('data-id', 'default');
  });

  test('moves a workspace with Alt and the arrows', async ({ page, tasksServer }) => {
    tasksServer.workspaces(['work', 'home']);
    await openDashboard(page, tasksServer, 'standard');
    await page.goto('/workspaces?w=home');
    await page.locator('.workspace-row[data-id="home"]').focus();
    await page.keyboard.press('Alt+ArrowUp');
    await expect(page.locator('#workspaces-list .workspace-row')).toHaveText([/default/, /home/, /work/]);
    expect(tasksServer.workspaceChanges.map((c) => c.body)).toEqual([{ order: { before: 'work' } }]);
  });
});
