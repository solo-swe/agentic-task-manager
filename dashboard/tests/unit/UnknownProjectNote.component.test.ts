import { fireEvent, render, screen } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

// What the landing page says of a project the address names that the workspace doesn't list (ATM-1040,
// docs/remote-projects-design.md §5.3): the page's state, whether it is the app's, the app's machines and the Add
// machine dialog faked
const f = vi.hoisted(() => ({
  dashboard: { openWorkspaces: vi.fn() },
  inApp: true,
  machines: [{ id: 'box', name: 'Build box', host: 'box.lan' }],
  listMachines: vi.fn(),
  openAddMachine: vi.fn(),
}));
vi.mock('../../src/lib/state.svelte', () => ({ dashboard: f.dashboard }));
vi.mock('../../src/lib/api/http', () => ({
  get inApp() {
    return f.inApp;
  },
}));
vi.mock('../../src/lib/api/machines', () => ({ listMachines: f.listMachines }));
vi.mock('../../src/lib/machines/target.svelte', () => ({ openAddMachine: f.openAddMachine }));

const UnknownProjectNote = (await import('../../src/lib/shell/UnknownProjectNote.svelte')).default;
const $ = (selector: string) => document.querySelector<HTMLElement>(selector);

beforeEach(() => {
  f.inApp = true;
  f.listMachines.mockReset();
  f.listMachines.mockResolvedValue(f.machines);
  f.openAddMachine.mockReset();
  f.dashboard.openWorkspaces.mockReset();
});

describe('a project the page can’t show', () => {
  it('here: no project by its ID, and no machine asked', () => {
    render(UnknownProjectNote, { id: 'zz' });
    expect($('#unknown-project h2')).toHaveTextContent('No project “zz”');
    expect(f.listMachines).not.toHaveBeenCalled();
  });

  it('on a machine the app doesn’t list: says so, and Add a machine… opens its dialog', async () => {
    render(UnknownProjectNote, { id: 'atm@home' });
    expect(await screen.findByText('No machine “home”')).toBeInTheDocument();
    expect($('#unknown-machine')).toHaveTextContent("the project atm on a machine this app doesn't list");
    await fireEvent.click($('#unknown-machine-add')!);
    expect(f.openAddMachine).toHaveBeenCalledOnce();
  });

  it('on a machine the app lists: by its name, and Configure Workspaces… adds it', async () => {
    render(UnknownProjectNote, { id: 'atm@box' });
    expect(await screen.findByText('No project “atm” on Build box')).toBeInTheDocument();
    expect($('#unknown-machine')).toBeNull();
    await fireEvent.click($('#unknown-project-configure')!);
    expect(f.dashboard.openWorkspaces).toHaveBeenCalledOnce();
  });

  it('in the browser: opened in the app, and no machine asked', () => {
    f.inApp = false;
    render(UnknownProjectNote, { id: 'atm@box' });
    expect($('#unknown-project h2')).toHaveTextContent('“atm” is on box');
    expect($('#unknown-project')).toHaveTextContent('Projects on other machines open in the atm app.');
    expect(f.listMachines).not.toHaveBeenCalled();
  });
});
