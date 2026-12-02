import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import WorkspaceAddProject from '../../src/lib/workspaces/WorkspaceAddProject.svelte';

// Add project… in the app (ATM-844): a folder by its path, and one with no project yet set up only after the user's
// word. The app's commands are a fake's, recording what it was asked
vi.mock('../../src/lib/api/http', async (actual) => ({ ...(await actual()), inApp: true }));
const api = vi.hoisted(() => ({
  addKnownProject: vi.fn(async () => ({ ok: true as const, body: {} })),
  addFolder: vi.fn(
    async (): Promise<
      { ok: true; setUp: false } | { ok: true; setUp: true; folder: string } | { ok: false; message: string }
    > => ({ ok: true, setUp: false }),
  ),
  setUpFolder: vi.fn(async (): Promise<{ ok: true; body: object } | { ok: false; message: string }> => ({
    ok: true,
    body: {},
  })),
  chooseFolder: vi.fn(async (): Promise<{ ok: true; path: string | null } | { ok: false; message: string }> => ({
    ok: true,
    path: null,
  })),
}));
vi.mock('../../src/lib/api/workspace-changes', () => api);

describe('WorkspaceAddProject in the app', () => {
  const onchanged = vi.fn(async () => {});
  beforeEach(() => {
    for (const fn of [...Object.values(api), onchanged]) fn.mockClear();
  });

  /** The menu open, a path typed and Add pressed */
  async function addPath(path: string) {
    render(WorkspaceAddProject, { workspace: 'work', known: [], opened: true, onchanged });
    const box = await waitFor(() => {
      const found = document.querySelector<HTMLInputElement>('#workspace-folder-path');
      expect(found).not.toBeNull();
      return found!;
    });
    expect(document.querySelector('#workspace-folder-add')).toBeDisabled();
    await fireEvent.input(box, { target: { value: ` ${path} ` } });
    await fireEvent.click(document.querySelector('#workspace-folder-add')!);
  }

  it('adds a folder with a project by its path', async () => {
    await addPath('/code/site');
    await waitFor(() => expect(onchanged).toHaveBeenCalledWith({ ok: true }));
    expect(api.addFolder).toHaveBeenCalledWith('work', '/code/site');
    expect(api.setUpFolder).not.toHaveBeenCalled();
  });

  it('a folder with no project yet asks first, naming it; Set up sets one up there', async () => {
    api.addFolder.mockResolvedValueOnce({ ok: true, setUp: true, folder: '/code/new' });
    await addPath('/code/new');
    const asking = await waitFor(() => {
      const found = document.querySelector('#workspace-set-up');
      expect(found).not.toBeNull();
      return found!;
    });
    expect(asking).toHaveTextContent('/code/new has no atm project yet. Set one up there?');
    expect(api.setUpFolder).not.toHaveBeenCalled();
    expect(onchanged).not.toHaveBeenCalled();
    await fireEvent.click(document.querySelector('#workspace-set-up-confirm')!);
    await waitFor(() => expect(api.setUpFolder).toHaveBeenCalledWith('work', '/code/new'));
    expect(onchanged).toHaveBeenCalledWith({ ok: true, body: {} });
  });

  /** The menu open and Choose a folder… pressed */
  async function choose() {
    render(WorkspaceAddProject, { workspace: 'work', known: [], opened: true, onchanged });
    const button = await waitFor(() => {
      const found = document.querySelector<HTMLButtonElement>('#workspace-folder-choose');
      expect(found).not.toBeNull();
      return found!;
    });
    await fireEvent.click(button);
  }

  it('a folder chosen in the system’s dialog is added as a typed one is', async () => {
    api.chooseFolder.mockResolvedValueOnce({ ok: true, path: '/code/site' });
    await choose();
    await waitFor(() => expect(onchanged).toHaveBeenCalledWith({ ok: true }));
    expect(api.addFolder).toHaveBeenCalledWith('work', '/code/site');
  });

  it('a chosen folder with no project yet asks first, as a typed one does', async () => {
    api.chooseFolder.mockResolvedValueOnce({ ok: true, path: '/code/new' });
    api.addFolder.mockResolvedValueOnce({ ok: true, setUp: true, folder: '/code/new' });
    await choose();
    await waitFor(() => expect(document.querySelector('#workspace-set-up')).toHaveTextContent('/code/new'));
    expect(api.setUpFolder).not.toHaveBeenCalled();
  });

  it('the dialog canceled adds nothing; the app failing says why', async () => {
    await choose();
    await waitFor(() => expect(api.chooseFolder).toHaveBeenCalled());
    expect(api.addFolder).not.toHaveBeenCalled();
    expect(onchanged).not.toHaveBeenCalled();
    api.chooseFolder.mockResolvedValueOnce({ ok: false, message: 'not a path on disk' });
    await fireEvent.click(document.querySelector('#workspace-folder-choose')!);
    await waitFor(() =>
      expect(document.querySelector('#workspace-add-panel [role="alert"]')).toHaveTextContent('not a path on disk'),
    );
    expect(api.addFolder).not.toHaveBeenCalled();
  });

  it('a folder refused says why, and nothing changes', async () => {
    api.addFolder.mockResolvedValueOnce({ ok: false, message: 'not a folder: /nope' });
    await addPath('/nope');
    await waitFor(() =>
      expect(document.querySelector('#workspace-add-panel [role="alert"]')).toHaveTextContent('not a folder: /nope'),
    );
    expect(onchanged).not.toHaveBeenCalled();
  });
});
