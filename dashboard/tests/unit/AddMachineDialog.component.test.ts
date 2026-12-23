import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { tick } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ConnectionNotice } from '$generated/api';
import type { AdditionResult, MachineForm } from '../../src/lib/api/machines';
import AddMachineDialog from '../../src/lib/machines/AddMachineDialog.svelte';
import { machineDialog, openAddMachine } from '../../src/lib/machines/target.svelte';
import { dashboard } from '../../src/lib/state.svelte';

// The Add machine dialog (ATM-1037): each step of the first connection and each failure, the app's commands a fake's.
// A connection is held open by the test, which tells its states as the app would, then answers it
const api = vi.hoisted(() => ({
  machineSuggestions: vi.fn(async () => [
    { host: 'build-box', source: 'ssh_config' as const },
    { host: 'gpu-vm', source: 'ssh_config' as const },
  ]),
  addMachine: vi.fn(),
  renameMachine: vi.fn(async (): Promise<{ ok: true } | { ok: false; message: string }> => ({ ok: true })),
  machineCatalog: vi.fn(async () => ({
    ok: true as const,
    answer: { workspaces: [{ id: 'default', projects: [{ id: 'atm', name: 'ATM', path: '/src/atm' }] }] },
  })),
  addRemoteProjects: vi.fn(async () => ({ ok: true as const, added: 1 })),
  // What the Workspaces screen's machines read again once one is added (ATM-1042)
  machinesInUse: vi.fn(async () => ({ machines: [], uses: [] })),
}));
vi.mock('../../src/lib/api/machines', () => api);
const shell = vi.hoisted(() => ({ openUrl: vi.fn(async () => {}) }));
vi.mock('../../src/lib/api/shell', async (actual) => ({ ...(await actual()), ...shell }));

/** A connection the test holds: what it was asked, its listener, and its answer to give */
interface HeldConnection {
  form: MachineForm;
  fingerprint: string | null;
  tell: (notice: ConnectionNotice) => void;
  answer: (result: AdditionResult) => void;
}

let held: HeldConnection[] = [];

const $ = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
async function found(selector: string): Promise<HTMLElement> {
  return waitFor(() => {
    const element = $(selector);
    expect(element).not.toBeNull();
    return element!;
  });
}

/** The dialog open, `host` (and a user) typed and Connect pressed */
async function connect(host: string, user = '') {
  dashboard.openDialog('add-machine');
  render(AddMachineDialog);
  await fireEvent.input(await found('#add-machine-host'), { target: { value: host } });
  if (user) await fireEvent.input($('#add-machine-user')!, { target: { value: user } });
  await fireEvent.click($('#add-machine-connect')!);
  await tick();
}

const added: AdditionResult = {
  ok: true,
  outcome: 'added',
  machine: { id: 'build-box', name: 'build-box', host: 'build-box' },
  version: '0.50.0',
};

beforeEach(() => {
  held = [];
  dashboard.closeDialog();
  machineDialog.workspace = null;
  machineDialog.machine = null;
  for (const fn of [...Object.values(api), ...Object.values(shell)]) fn.mockClear();
  api.addMachine.mockImplementation(
    (form: MachineForm, fingerprint: string | null, tell: (n: ConnectionNotice) => void) =>
      new Promise<AdditionResult>((answer) => held.push({ form, fingerprint, tell, answer })),
  );
});

describe('the form', () => {
  it('suggests the hosts of ~/.ssh/config matching what is typed, and a pick fills the host', async () => {
    dashboard.openDialog('add-machine');
    render(AddMachineDialog);
    const host = await found('#add-machine-host');
    await fireEvent.focus(host);
    await waitFor(() => expect(document.querySelectorAll('#add-machine-suggestions button')).toHaveLength(2));
    expect($('#add-machine-suggestions')).toHaveTextContent('build-box ~/.ssh/config');
    await fireEvent.input(host, { target: { value: 'gpu' } });
    expect(
      [...document.querySelectorAll<HTMLElement>('#add-machine-suggestions button')].map((b) => b.dataset.host),
    ).toEqual(['gpu-vm']);
    await fireEvent.click($('#add-machine-suggestions button')!);
    expect(host).toHaveValue('gpu-vm');
    expect($('#add-machine-suggestions')).toBeNull();
  });

  it('says what is wrong with what was typed, and reaches no machine', async () => {
    dashboard.openDialog('add-machine');
    render(AddMachineDialog);
    await fireEvent.input(await found('#add-machine-host'), { target: { value: 'box' } });
    await fireEvent.input($('#add-machine-port')!, { target: { value: '99999' } });
    await fireEvent.click($('#add-machine-connect')!);
    expect(await found('#add-machine-problem')).toHaveTextContent('99999 isn’t a port: 1 to 65535.');
    expect(api.addMachine).not.toHaveBeenCalled();
  });
});

describe('connecting the first time', () => {
  it('shows each step in place, then the machine added, renamed on Done', async () => {
    await connect('build-box.lan', 'me');
    expect(held[0].form).toEqual({ host: 'build-box.lan', user: 'me' });
    expect(await found('#add-machine-connecting')).toHaveTextContent('Connecting to build-box…');

    held[0].tell({ state: { kind: 'installing', attempt: 1, sent: 1048576, total: 2097152 }, words: null });
    await tick();
    expect($('#add-machine-connecting')).toHaveTextContent('Installing corridor on build-box');
    expect($('#add-machine-connecting')).toHaveTextContent('Uploading corridor’s bridge (1 of 2 MB)');
    expect($<HTMLProgressElement>('#add-machine-progress')!.value).toBe(1048576);

    held[0].tell({ state: { kind: 'awaiting_approval', url: 'https://login.tailscale.com/a/1' }, words: null });
    await tick();
    await fireEvent.click(await found('#add-machine-approve'));
    expect(shell.openUrl).toHaveBeenCalledWith('https://login.tailscale.com/a/1');

    held[0].answer(added);
    expect(await found('#add-machine-added')).toHaveTextContent('build-box is added');
    expect($('#add-machine-added')).toHaveTextContent('atm 0.50.0 answered there.');
    await fireEvent.input($('#add-machine-name')!, { target: { value: ' Build box ' } });
    await fireEvent.click($('#add-machine-done')!);
    await waitFor(() => expect(api.renameMachine).toHaveBeenCalledWith('build-box', 'Build box'));
    await waitFor(() => expect(dashboard.dialog).toBeNull());
    // The Workspaces screen's machines list it now (ATM-1042)
    expect(api.machinesInUse).toHaveBeenCalled();
  });

  it('keeps the name it has when it isn’t changed, and says why a rename was refused', async () => {
    await connect('build-box');
    held[0].answer(added);
    await fireEvent.click(await found('#add-machine-done'));
    expect(api.renameMachine).not.toHaveBeenCalled();
    expect(dashboard.dialog).toBeNull();

    await connect('build-box');
    held[1].answer(added);
    api.renameMachine.mockResolvedValueOnce({ ok: false, message: 'a name is at most 64 characters' });
    await fireEvent.input(await found('#add-machine-name'), { target: { value: 'other' } });
    await fireEvent.click($('#add-machine-done')!);
    await waitFor(() => expect($('#add-machine-added')).toHaveTextContent('a name is at most 64 characters'));
    expect(dashboard.dialog).toBe('add-machine');
  });

  it('asks to confirm a new host key, and connects trusting the one confirmed', async () => {
    await connect('build-box');
    held[0].answer({ ok: true, outcome: 'host_key_unknown', fingerprint: 'ED25519 SHA256:3fK1Qe9w' });
    expect(await found('#add-machine-host-key')).toHaveTextContent('build-box’s key isn’t known yet');
    expect($('#add-machine-fingerprint')).toHaveTextContent('ED25519 SHA256:3fK1Qe9w');
    await fireEvent.click($('#add-machine-trust')!);
    await waitFor(() => expect(held).toHaveLength(2));
    expect(held[1].form).toEqual({ host: 'build-box' });
    expect(held[1].fingerprint).toBe('ED25519 SHA256:3fK1Qe9w');
    held[1].answer(added);
    await found('#add-machine-added');
  });

  it.each([
    [{ kind: 'host_key_changed' as const }, 'build-box’s host key changed'],
    [{ kind: 'auth_failed' as const, reason: 'publickey' }, 'Authentication failed'],
    [{ kind: 'unsupported_platform' as const, os: 'FreeBSD', arch: 'amd64' }, 'No build for FreeBSD on amd64'],
    [{ kind: 'endpoint_unavailable' as const }, 'atm isn’t running on build-box'],
    [
      { kind: 'version_mismatch' as const, update: 'machine' as const, here: 3, there: 2 },
      'atm on build-box is too old',
    ],
    [{ kind: 'failed' as const, message: 'lost' }, 'Couldn’t reach build-box'],
  ])('a failure, %o, stops with its title and what to do; Try again keeps what was typed', async (state, title) => {
    await connect('build-box', 'me');
    held[0].tell({ state, words: 'what the app says to do' });
    await tick();
    expect($('#add-machine-connecting')).toHaveTextContent(title);
    expect($('#add-machine-connecting')).toHaveTextContent('what the app says to do');
    held[0].answer({ ok: false, message: 'what the app says to do' });
    const failure = await found('#add-machine-failure');
    expect(failure.querySelector('h4')).toHaveTextContent(title);
    expect(failure).toHaveTextContent('what the app says to do');
    await fireEvent.click($('#add-machine-retry')!);
    expect(await found('#add-machine-host')).toHaveValue('build-box');
    expect($('#add-machine-user')).toHaveValue('me');
  });

  it('a refusal before any connection says it couldn’t add the machine, and why', async () => {
    await connect('build-box');
    held[0].answer({ ok: false, message: 'atm reaches a machine on port 22 only' });
    const failure = await found('#add-machine-failure');
    expect(failure.querySelector('h4')).toHaveTextContent('Couldn’t add build-box');
    expect(failure).toHaveTextContent('atm reaches a machine on port 22 only');
  });

  // ATM-1060: what a machine needs, step by step, is a click away from any failure
  it('a failure links to Help’s topic on machines, the dialog closed to show it', async () => {
    const openHelp = vi.spyOn(dashboard, 'openHelp').mockImplementation(() => {});
    await connect('build-box');
    held[0].tell({
      state: { kind: 'reconnecting', retry_in: 0, why: 'ssh: Could not resolve hostname build-box' },
      words: 'build-box offline · retrying…',
    });
    held[0].answer({ ok: false, message: 'build-box wasn’t found: check its name' });
    const failure = await found('#add-machine-failure');
    // Lost while retrying: the step that failed is the app's message, under a plain title
    expect(failure.querySelector('h4')).toHaveTextContent('Couldn’t add build-box');
    expect(failure).toHaveTextContent('build-box wasn’t found: check its name');
    await fireEvent.click($('#add-machine-help')!);
    expect(openHelp).toHaveBeenCalledWith('projects-on-another-machine');
    expect(dashboard.dialog).toBeNull();
    openHelp.mockRestore();
  });

  it('closed while connecting, what the connection later tells is left unread', async () => {
    await connect('build-box');
    await fireEvent.click($('#add-machine-panel .detail-close')!);
    expect(dashboard.dialog).toBeNull();
    held[0].tell({ state: { kind: 'auth_failed', reason: 'no' }, words: 'no' });
    held[0].answer({ ok: false, message: 'no' });
    await tick();
    dashboard.openDialog('add-machine');
    await tick();
    expect(await found('#add-machine-form')).toBeInTheDocument();
    expect($('#add-machine-failure')).toBeNull();
  });
});

describe('opened for a workspace (ATM-1038)', () => {
  it('for a machine added before, starts at choosing its projects, and closes once they are added', async () => {
    const reload = vi.spyOn(dashboard.loader, 'reloadWorkspaces').mockResolvedValue();
    openAddMachine({ workspace: 'work', machine: { id: 'box', name: 'Build box' } });
    render(AddMachineDialog);
    expect(await found('#add-machine-panel h3')).toHaveTextContent('Add projects from Build box to work');
    await waitFor(() => expect(api.machineCatalog).toHaveBeenCalledWith('box', 'work'));
    expect(api.machineSuggestions).not.toHaveBeenCalled();
    await fireEvent.click(await found('[data-project="atm"]'));
    await fireEvent.click($('#machine-projects-add')!);
    await waitFor(() => expect(dashboard.dialog).toBeNull());
    expect(api.addRemoteProjects).toHaveBeenCalledWith('work', 'box', 'default', [
      { id: 'atm', name: 'ATM', path: '/src/atm' },
    ]);
    expect(reload).toHaveBeenCalled();
    reload.mockRestore();
  });

  it('for a new machine, goes on to choosing its projects once it is added, by the name it was given', async () => {
    openAddMachine({ workspace: 'work' });
    render(AddMachineDialog);
    await fireEvent.input(await found('#add-machine-host'), { target: { value: 'build-box' } });
    await fireEvent.click($('#add-machine-connect')!);
    await tick();
    held[0].answer(added);
    expect(await found('#add-machine-added')).toHaveTextContent('Next, choose its projects for work.');
    await fireEvent.input($('#add-machine-name')!, { target: { value: 'Build box' } });
    expect($('#add-machine-done')).toHaveTextContent('Choose its projects');
    await fireEvent.click($('#add-machine-done')!);
    expect(await found('#machine-projects')).toBeInTheDocument();
    expect($('#add-machine-panel h3')).toHaveTextContent('Add projects from Build box to work');
    expect(api.machineCatalog).toHaveBeenCalledWith('build-box', 'work');
    // Cancel there closes the dialog: the machine stays added
    await fireEvent.click(await found('#machine-projects .workspace-button:not(.primary)'));
    expect(dashboard.dialog).toBeNull();
  });
});
