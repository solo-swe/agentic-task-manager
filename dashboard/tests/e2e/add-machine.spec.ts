// The Add machine dialog (ATM-1037, docs/remote-projects-design.md §3.2, §3.3) in the app, from the Workspaces screen:
// the app's machine commands played by the fixture, each add_machine telling the states its script gives, then
// answering.
import { expect, test } from './helpers';

const MB = 1024 * 1024;

test.describe('the Add machine dialog', () => {
  test('suggests a host, shows the first connection’s steps, confirms a new host key and names the machine', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.machineSuggestions = [
      { host: 'build-box', source: 'ssh_config' },
      { host: 'gpu-vm', source: 'ssh_config' },
    ];
    let approve = () => {};
    tasksServer.addMachineScripts = [
      {
        notices: [{ state: { kind: 'connecting' }, words: 'Connecting to build-box…' }],
        ok: {
          outcome: 'host_key_unknown',
          fingerprint: 'ED25519 SHA256:3fK1Qe9w',
        },
      },
      {
        notices: [
          { state: { kind: 'installing', attempt: 1, sent: MB, total: 2 * MB }, words: null },
          { state: { kind: 'awaiting_approval', url: 'https://login.tailscale.com/a/1' }, words: null },
        ],
        held: new Promise((resolve) => (approve = () => resolve(null))),
        ok: { outcome: 'added', machine: { id: 'build-box', name: 'build-box', host: 'build-box' }, version: '0.50.0' },
      },
    ];
    await page.goto('/workspaces');
    await page.locator('#workspaces-add-machine').click();
    const dialog = page.locator('#add-machine-panel');
    await expect(dialog).toBeVisible();

    // A suggestion picked fills the host
    await page.locator('#add-machine-host').fill('build');
    await expect(page.locator('#add-machine-suggestions button')).toHaveCount(1);
    await page.locator('#add-machine-suggestions button[data-host="build-box"]').click();
    await expect(page.locator('#add-machine-host')).toHaveValue('build-box');
    await page.locator('#add-machine-user').fill('me');
    await page.locator('#add-machine-connect').click();

    // A new host key: its fingerprint, then trusted
    await expect(page.locator('#add-machine-fingerprint')).toHaveText('ED25519 SHA256:3fK1Qe9w');
    await page.locator('#add-machine-trust').click();

    // The approval page in the browser, the dialog waiting on it
    await page.locator('#add-machine-approve').click();
    await expect.poll(() => tasksServer.openedUrls).toEqual(['https://login.tailscale.com/a/1']);
    approve();

    // Added: named in atm on Done
    await expect(page.locator('#add-machine-added')).toContainText('build-box is added');
    await page.locator('#add-machine-name').fill('Build box');
    await page.locator('#add-machine-done').click();
    await expect(dialog).toBeHidden();
    expect(tasksServer.machineCalls).toEqual([
      { command: 'add_machine', args: { form: { host: 'build-box', user: 'me' }, fingerprint: null } },
      {
        command: 'add_machine',
        args: { form: { host: 'build-box', user: 'me' }, fingerprint: 'ED25519 SHA256:3fK1Qe9w' },
      },
      { command: 'rename_machine', args: { machine: 'build-box', name: 'Build box' } },
    ]);
  });

  test('a failure says what to do, and Try again keeps what was typed', async ({ page, tasksServer }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    const words =
      'atm isn’t running on build-box: install atm there if it isn’t, then run atm service start there (atm service ' +
      'install starts it at every login)';
    tasksServer.addMachineScripts = [{ notices: [{ state: { kind: 'endpoint_unavailable' }, words }], error: words }];
    await page.goto('/workspaces');
    await page.locator('#workspaces-add-machine').click();
    await page.locator('#add-machine-host').fill('build-box');
    await page.locator('#add-machine-connect').click();
    const failure = page.locator('#add-machine-failure');
    await expect(failure.locator('h4')).toHaveText('atm isn’t running on build-box');
    await expect(failure).toContainText(words);
    await page.locator('#add-machine-retry').click();
    await expect(page.locator('#add-machine-host')).toHaveValue('build-box');
  });

  // ATM-1060: the step that failed in the app's words, and what a machine needs a click away, in Help
  test('a host that isn’t found says so, and How to set up a machine opens Help at its topic', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    const why = 'ssh: Could not resolve hostname nosuchhost: Name or service not known';
    const words = `nosuchhost wasn’t found (${why}): check its name, or the Host entry for it in ~/.ssh/config`;
    tasksServer.addMachineScripts = [
      {
        notices: [{ state: { kind: 'reconnecting', retry_in: 0, why }, words: 'nosuchhost offline · retrying…' }],
        error: words,
      },
    ];
    await page.goto('/workspaces');
    await page.locator('#workspaces-add-machine').click();
    await page.locator('#add-machine-host').fill('nosuchhost');
    await page.locator('#add-machine-connect').click();
    const failure = page.locator('#add-machine-failure');
    await expect(failure.locator('h4')).toHaveText('Couldn’t add nosuchhost');
    await expect(failure).toContainText(words);
    await page.locator('#add-machine-help').click();
    await expect(page.locator('#add-machine-panel')).toBeHidden();
    await expect(page.locator('#help-topic')).toHaveAttribute('data-topic', 'projects-on-another-machine');
    await expect(page.locator('#help-topic')).toContainText('When adding one fails');
  });

  test('the browser has no Add a machine', async ({ page, tasksServer }) => {
    tasksServer.use('standard');
    await page.goto('/workspaces');
    await expect(page.locator('#workspaces-page')).toBeVisible();
    await expect(page.locator('#workspaces-add-machine')).toHaveCount(0);
  });
});
