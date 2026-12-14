// Choosing a machine's projects for a workspace (ATM-1038, docs/remote-projects-design.md §3.1, §3.4) in the app, from
// a workspace's Add project: a machine added before, straight to its projects, and a new one through the Add machine
// dialog. The fixture plays the app's machine commands.
import { expect, test } from './helpers';

const project = (id: string, fields: Record<string, unknown> = {}) => ({
  id,
  name: id.toUpperCase(),
  key: id.toUpperCase(),
  path: `/home/me/${id}`,
  missing: false,
  listed: false,
  ...fields,
});

const catalog = {
  workspaces: [
    {
      id: 'default',
      name: 'default',
      all_listed: false,
      projects: [project('atm'), project('fig'), project('lab', { listed: true })],
    },
  ],
};

test.describe('a machine’s projects', () => {
  test('a machine added before: its projects chosen from Add project, the hint always last', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.machines = [{ id: 'build-box', name: 'build-box', host: 'build-box' }];
    tasksServer.machineCatalogs = { 'build-box': catalog };
    await page.goto('/workspaces?w=default');
    await page.locator('#workspace-add').click();
    await page.locator('#workspace-machines [data-machine="build-box"]').click();

    const picker = page.locator('#machine-projects');
    await expect(page.locator('#add-machine-panel h3')).toHaveText('Add projects from build-box to default');
    await expect(picker.locator('[data-project="lab"]')).toBeChecked();
    await expect(picker.locator('[data-project="lab"]')).toBeDisabled();
    await expect(page.locator('#machine-projects-hint')).toHaveText(
      'Don’t see your project? Run atm db migrate once in its folder on build-box.',
    );
    await picker.locator('[data-project="fig"]').check();
    await expect(page.locator('#machine-projects-add')).toHaveText('Add 1 project');
    await page.locator('#machine-projects-add').click();
    await expect(page.locator('#add-machine-panel')).toBeHidden();
    expect(tasksServer.machineCalls.filter((c) => c.command === 'add_remote_projects')).toEqual([
      {
        command: 'add_remote_projects',
        args: {
          workspace: 'default',
          machine: 'build-box',
          serverWorkspace: 'default',
          projects: [{ id: 'fig', name: 'FIG', path: '/home/me/fig' }],
        },
      },
    ]);
  });

  test('a new machine: added through the dialog, then all its projects, now and later', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.machineCatalogs = { 'build-box': catalog };
    tasksServer.addMachineScripts = [
      {
        notices: [],
        ok: { outcome: 'added', machine: { id: 'build-box', name: 'build-box', host: 'build-box' }, version: '0.50.0' },
      },
    ];
    await page.goto('/workspaces?w=default');
    await page.locator('#workspace-add').click();
    await page.locator('#workspace-from-machine').click();
    await page.locator('#add-machine-host').fill('build-box');
    await page.locator('#add-machine-connect').click();
    await expect(page.locator('#add-machine-added')).toContainText('Next, choose its projects for default.');
    await page.locator('#add-machine-done').click();
    await page.locator('[data-all="default"]').check();
    await expect(page.locator('#machine-projects [data-project="atm"]')).toBeChecked();
    await expect(page.locator('#machine-projects-add')).toHaveText('Add all of default');
    await page.locator('#machine-projects-add').click();
    await expect(page.locator('#add-machine-panel')).toBeHidden();
    expect(tasksServer.machineCalls.filter((c) => c.command === 'add_remote_projects')).toEqual([
      {
        command: 'add_remote_projects',
        args: { workspace: 'default', machine: 'build-box', serverWorkspace: 'default', projects: null },
      },
    ]);
  });

  test('a machine with no projects says how to get one there, in place of the list', async ({ page, tasksServer }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.machines = [{ id: 'empty-box', name: 'empty-box', host: 'empty-box' }];
    tasksServer.machineCatalogs = { 'empty-box': { workspaces: [{ id: 'default', projects: [] }] } };
    await page.goto('/workspaces?w=default');
    await page.locator('#workspace-add').click();
    await page.locator('#workspace-machines [data-machine="empty-box"]').click();
    await expect(page.locator('#machine-projects-hint')).toHaveClass(/alone/);
    await expect(page.locator('#machine-projects fieldset')).toHaveCount(0);
    await expect(page.locator('#machine-projects-add')).toBeDisabled();
  });

  test('the browser’s Add project has no other machine', async ({ page, tasksServer }) => {
    tasksServer.use('standard');
    await page.goto('/workspaces?w=default');
    await page.locator('#workspace-add').click();
    await expect(page.locator('#workspace-add-panel')).toBeVisible();
    await expect(page.locator('#workspace-from-machine')).toHaveCount(0);
  });
});
