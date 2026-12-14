// The Workspaces screen's machines in the app (ATM-1042, docs/remote-projects-design.md §4, §6): each machine with its
// route and state under the workspaces; the one selected with what atm there says, the workspaces using it,
// Reconnect, Rename and Remove machine, which removes it and its projects at once. The fixture plays the app's machine
// commands and atm on the machine.
import { expect, test, type TasksServer } from './helpers';

/** Build box, whose ATM the default workspace lists, and home-server, which no workspace uses */
async function withMachines(tasksServer: TasksServer) {
  await tasksServer.asApp();
  tasksServer
    .use('standard')
    .remoteProject({ machine: 'box', machine_name: 'Build box', workspace: 'work', all: false, id: 'atm', name: 'ATM' })
    .remoteWorkspace('box', 'work', [{ id: 'atm', name: 'ATM', path: '/home/me/atm', data: 'minimal' }]);
  tasksServer.machines = [
    { id: 'box', name: 'Build box', host: 'build-box.lan', user: 'me', route: 'ssh' },
    { id: 'home', name: 'home-server', host: 'home-server', route: 'ssh' },
  ];
  tasksServer.machineStates.home = { state: { kind: 'offline' }, words: 'home-server is offline' };
}

test.describe('the Workspaces screen’s machines', () => {
  test('each machine under the workspaces with its route and state; one opens with what atm there says', async ({
    page,
    tasksServer,
  }) => {
    await withMachines(tasksServer);
    await page.goto('/workspaces');
    const rows = page.locator('#machines-list .machine-row');
    await expect(rows).toHaveCount(2);
    await expect(rows.nth(0)).toContainText('Build box');
    await expect(rows.nth(0)).toContainText('ssh · connected');
    await expect(rows.nth(1)).toContainText('ssh · offline');

    await rows.nth(0).click();
    await expect(page).toHaveURL(/\/workspaces\?machine=box$/);
    const detail = page.locator('#machine-detail');
    await expect(detail.locator('.workspace-title-name')).toHaveText('Build box');
    await expect(page.locator('#machine-line')).toHaveText('SSH · me@build-box.lan · atm 0.50.0 · Linux arm64');
    await expect(page.locator('#machine-uses li')).toHaveText([/default\s*ATM/]);
    expect(tasksServer.remoteRequests).toContain('box GET __atm/whoami');

    // One no workspace uses, away: why, and nothing asked of it
    await rows.nth(1).click();
    await expect(page.locator('#machine-words')).toHaveText('home-server is offline');
    await expect(page.locator('#machine-unused')).toBeVisible();
    await expect(page.locator('#machine-line')).toHaveText('SSH · home-server');
    expect(tasksServer.remoteRequests).not.toContain('home GET __atm/whoami');
  });

  test('Reconnect connects again; Rename renames it in place', async ({ page, tasksServer }) => {
    await withMachines(tasksServer);
    await page.goto('/workspaces?machine=home');
    await expect(page.locator('#machine-state')).toHaveText('offline');
    await page.locator('#machine-reconnect').click();
    await expect(page.locator('#machine-state')).toHaveText('connected');
    expect(tasksServer.machineCalls).toContainEqual({ command: 'retry_machine', args: { machine: 'home' } });

    await page.locator('#machine-rename').click();
    await page.locator('#machine-name').fill('Home server');
    tasksServer.machines[1].name = 'Home server';
    await page.locator('#machine-name').press('Enter');
    await expect(page.locator('#machine-detail .workspace-title-name')).toHaveText('Home server');
    await expect(page.locator('#machines-list .machine-row').nth(1)).toContainText('Home server');
    expect(tasksServer.machineCalls).toContainEqual({
      command: 'rename_machine',
      args: { machine: 'home', name: 'Home server' },
    });
  });

  test('Remove machine removes it and its projects at once, saying nothing on it changed', async ({
    page,
    tasksServer,
  }) => {
    await withMachines(tasksServer);
    await page.goto('/workspaces?machine=box');
    await expect(page.locator('#app-sidebar-projects .app-sidebar-row[data-row="atm@box"]')).toBeVisible();
    await page.locator('#machine-remove').click();
    await expect(page.locator('#machine-removed')).toHaveText(
      'Build box is removed, and its projects from default. Nothing on Build box changed.',
    );
    await expect(page).toHaveURL(/\/workspaces\?w=default$/);
    await expect(page.locator('#machines-list .machine-row')).toHaveCount(1);
    // Its project leaves the sidebar
    await expect(page.locator('#app-sidebar-projects .app-sidebar-row[data-row="atm@box"]')).toHaveCount(0);
    expect(tasksServer.machineCalls).toContainEqual({ command: 'remove_machine', args: { machine: 'box' } });
  });

  test('the web app has no machines', async ({ page, tasksServer }) => {
    tasksServer.use('standard');
    await page.goto('/workspaces');
    await expect(page.locator('#workspaces-list')).toBeVisible();
    await expect(page.locator('#machines-list')).toHaveCount(0);
  });
});
