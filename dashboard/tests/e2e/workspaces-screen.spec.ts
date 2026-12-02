// The Workspaces screen (ATM-844, docs/workspaces-sidebar-design.md §5.1) in the browser: create, add, remove and
// delete, each through the server's routes (ATM-841) with the page's session token, the fake server playing atm-lib.
import { addressOf, expect, openDashboard, test } from './helpers';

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
    await page.locator('#workspace-draft-icon').fill('🧪');
    await page.locator('.workspace-pick input').first().check();
    await page.locator('#workspace-draft-create').click();
    await expect.poll(() => addressOf(page)).toBe('/w/side-projects/workspaces?w=side-projects');
    const sent = tasksServer.workspaceChanges.map((c) => [c.method, c.path, c.body]);
    expect(sent).toEqual([
      // The first color no workspace has: none has one here
      ['POST', '/api/v2/workspaces', { id: 'side-projects', name: 'Side projects', color: 'green', icon: '🧪' }],
      ['POST', '/api/v2/workspaces/side-projects/projects', { workspace: 'default', project: tasksServer.projectId }],
    ]);
    expect(tasksServer.workspaceChanges.every((c) => !!c.session)).toBe(true);
    // Listed, active, with its project
    const row = page.locator('.workspace-row[data-id="side-projects"]');
    await expect(row).toContainText('Side projects');
    await expect(row).toContainText('active');
    await expect(page.locator('#workspace-projects li')).toHaveCount(1);
  });

  test('adds a project atm knows to a workspace, then removes it after asking', async ({ page, tasksServer }) => {
    tasksServer.workspaces(['work']);
    await openDashboard(page, tasksServer, 'standard');
    await page.goto('/workspaces?w=work&add');
    await expect(page.locator('#workspace-add-panel')).toBeVisible();
    await page.locator('.workspace-known-project').first().click();
    await expect(page.locator('#workspace-projects li')).toHaveCount(1);
    await expect(page.locator('#workspace-project-count')).toHaveText('1');
    // Remove, on hover: asked first, saying its folder and tasks stay
    const listed = page.locator('#workspace-projects li').first();
    await listed.hover();
    await listed.locator('.workspace-remove').click();
    await expect(page.locator('#workspace-remove-panel')).toContainText('Its folder and its tasks stay');
    await page.locator('#workspace-remove-confirm').click();
    await expect(page.locator('#workspace-projects li')).toHaveCount(0);
    expect(tasksServer.workspaceChanges.map((c) => [c.method, c.path])).toEqual([
      ['POST', '/api/v2/workspaces/work/projects'],
      ['DELETE', `/api/v2/workspaces/work/projects/${tasksServer.projectId}`],
    ]);
  });

  test('changes a workspace’s look, and deletes it after asking; default can’t be', async ({ page, tasksServer }) => {
    tasksServer.workspaces(['work']);
    await openDashboard(page, tasksServer, 'standard');
    await page.goto('/workspaces?w=work');
    await page.locator('#workspace-name').fill('Office');
    await page.locator('#workspace-name').press('Enter');
    await page.locator('#workspace-color').selectOption('green');
    await expect(page.locator('.workspace-row[data-id="work"] .workspace-row-name')).toHaveText('Office');
    await page.locator('#workspace-delete').click();
    await expect(page.locator('#workspace-delete-panel')).toContainText('It lists 0 projects.');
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
