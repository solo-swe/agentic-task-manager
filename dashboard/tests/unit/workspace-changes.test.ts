import { beforeEach, describe, expect, it, vi } from 'vitest';

// A folder added to a workspace (ATM-844): the app's commands, a fake recording what it was asked; the browser has no
// way to it
const app = vi.hoisted(() => ({ inApp: true, invoke: vi.fn() }));
vi.mock('../../src/lib/api/http', async (actual) => ({
  ...(await actual()),
  get inApp() {
    return app.inApp;
  },
}));
vi.mock('@tauri-apps/api/core', async (actual) => ({ ...(await actual()), invoke: app.invoke }));

const { addFolder, chooseFolder, setUpFolder } = await import('../../src/lib/api/workspace-changes');

describe('a folder added to a workspace', () => {
  beforeEach(() => {
    app.inApp = true;
    app.invoke.mockReset();
  });

  it.each([
    ['added', { result: 'added', project: 'site' }, { ok: true, setUp: false }],
    ['there already', { result: 'already', project: 'site' }, { ok: true, setUp: false }],
    ['no project yet', { result: 'no_project', folder: '/code/site' }, { ok: true, setUp: true, folder: '/code/site' }],
  ])('%s', async (_, answer, expected) => {
    app.invoke.mockResolvedValue(answer);
    expect(await addFolder('work', '/code/site')).toEqual(expected);
    expect(app.invoke).toHaveBeenCalledWith('add_workspace_project', {
      workspace: 'work',
      from: { kind: 'folder', path: '/code/site' },
    });
  });

  it('refused by the app: its message', async () => {
    app.invoke.mockRejectedValue({ kind: 'invalid', message: 'not a folder: /nope' });
    expect(await addFolder('work', '/nope')).toEqual({ ok: false, message: 'not a folder: /nope' });
  });

  it('set up after the user’s word, by its own command', async () => {
    app.invoke.mockResolvedValue({ result: 'added', set_up: true });
    expect(await setUpFolder('work', '/code/new')).toEqual({ ok: true, body: { result: 'added', set_up: true } });
    expect(app.invoke).toHaveBeenCalledWith('set_up_workspace_project', { workspace: 'work', path: '/code/new' });
  });

  it.each([
    ['in the browser', false, 'work'],
    ['for an ID that is . or ..', true, '..'],
  ])('neither is sent %s', async (_, inApp, id) => {
    app.inApp = inApp;
    expect((await addFolder(id, '/code/site')).ok).toBe(false);
    expect((await setUpFolder(id, '/code/site')).ok).toBe(false);
    expect(app.invoke).not.toHaveBeenCalled();
  });
});

describe('a folder chosen in the system’s dialog', () => {
  beforeEach(() => {
    app.inApp = true;
    app.invoke.mockReset();
  });

  it.each([
    ['picked', '/code/site', { ok: true, path: '/code/site' }],
    ['canceled', null, { ok: true, path: null }],
  ])('%s', async (_, answer, expected) => {
    app.invoke.mockResolvedValue(answer);
    expect(await chooseFolder()).toEqual(expected);
    expect(app.invoke).toHaveBeenCalledWith('choose_folder');
  });

  it('the app failing: its message', async () => {
    app.invoke.mockRejectedValue({ kind: 'failed', message: 'not a path on disk' });
    expect(await chooseFolder()).toEqual({ ok: false, message: 'not a path on disk' });
  });

  it('in the browser: none, and nothing asked', async () => {
    app.inApp = false;
    expect(await chooseFolder()).toEqual({ ok: false, message: 'A folder is added in the atm app.' });
    expect(app.invoke).not.toHaveBeenCalled();
  });
});
