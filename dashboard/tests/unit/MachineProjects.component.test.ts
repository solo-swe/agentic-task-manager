import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import MachineProjects from '../../src/lib/machines/MachineProjects.svelte';
import { unlistedHint, unlistedWhy } from '../../src/lib/machine-projects';

// Choosing a machine's projects for a workspace here (ATM-1038): the app's commands a fake's
const api = vi.hoisted(() => ({
  machineCatalog: vi.fn(),
  addRemoteProjects: vi.fn(),
}));
vi.mock('../../src/lib/api/machines', () => api);

const project = (id: string, fields: Record<string, unknown> = {}) => ({
  id,
  name: id.toUpperCase(),
  key: id.toUpperCase(),
  path: `/home/me/${id}`,
  missing: false,
  listed: false,
  ...fields,
});

const machine = { id: 'build-box', name: 'build-box' };
const $ = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);
const box = (selector: string) => $<HTMLInputElement>(selector)!;

function show() {
  const oncancel = vi.fn();
  const onadded = vi.fn();
  render(MachineProjects, { machine, workspace: 'work', workspaceName: 'Work', oncancel, onadded });
  return { oncancel, onadded };
}

beforeEach(() => {
  api.machineCatalog.mockReset();
  api.addRemoteProjects.mockReset();
  api.addRemoteProjects.mockResolvedValue({ ok: true, added: 1 });
});

describe('a machine with one workspace', () => {
  beforeEach(() =>
    api.machineCatalog.mockResolvedValue({
      ok: true,
      answer: {
        workspaces: [
          {
            id: 'default',
            name: 'default',
            all_listed: false,
            projects: [project('atm'), project('fig'), project('lab', { listed: true })],
          },
        ],
      },
    }),
  );

  it('lists its projects, those in the workspace already checked and disabled, and ends with the hint', async () => {
    show();
    await waitFor(() => expect(document.querySelectorAll('[data-project]')).toHaveLength(3));
    expect(api.machineCatalog).toHaveBeenCalledWith('build-box', 'work');
    expect(box('[data-project="lab"]')).toBeChecked();
    expect(box('[data-project="lab"]')).toBeDisabled();
    expect(box('[data-project="lab"]').closest('label')).toHaveTextContent('already in Work');
    expect(box('[data-project="atm"]')).not.toBeChecked();
    expect($('[data-all="default"]')!.closest('label')).toHaveTextContent('All projects on build-box, now and later');
    expect($('legend')).toBeNull();
    // The hint, always, with why in its tooltip
    const hint = $('#machine-projects-hint')!;
    expect(hint).toHaveTextContent(unlistedHint('build-box'));
    expect(hint).toHaveAttribute('title', unlistedWhy('build-box'));
    expect($('#machine-projects-why')).toHaveAccessibleName('About projects that aren’t listed');
    expect($('#machine-projects-why-text')).toBeNull();
    await fireEvent.click($('#machine-projects-why')!);
    await waitFor(() => expect(document.body).toHaveTextContent(unlistedWhy('build-box')));
  });

  it('adds the projects picked; Add waits for one', async () => {
    const { onadded } = show();
    await waitFor(() => expect($('#machine-projects-add')).toBeDisabled());
    await fireEvent.click(box('[data-project="fig"]'));
    expect($('#machine-projects-add')).toHaveTextContent('Add 1 project');
    await fireEvent.click($('#machine-projects-add')!);
    await waitFor(() => expect(onadded).toHaveBeenCalledWith(1));
    expect(api.addRemoteProjects).toHaveBeenCalledWith('work', 'build-box', 'default', [
      { id: 'fig', name: 'FIG', path: '/home/me/fig' },
    ]);
  });

  it('All takes the workspace whole, now and later, its projects checked with it', async () => {
    const { onadded } = show();
    await waitFor(() => expect($('[data-all="default"]')).not.toBeNull());
    await fireEvent.click(box('[data-all="default"]'));
    expect(box('[data-project="atm"]')).toBeChecked();
    expect(box('[data-project="atm"]')).toBeDisabled();
    expect($('#machine-projects-add')).toHaveTextContent('Add all of default');
    await fireEvent.click($('#machine-projects-add')!);
    await waitFor(() => expect(onadded).toHaveBeenCalled());
    expect(api.addRemoteProjects).toHaveBeenCalledWith('work', 'build-box', 'default', null);
  });

  it('says why an addition was refused, and stays', async () => {
    api.addRemoteProjects.mockResolvedValueOnce({ ok: false, message: 'no workspace work' });
    const { onadded } = show();
    await waitFor(() => expect($('[data-project="atm"]')).not.toBeNull());
    await fireEvent.click(box('[data-project="atm"]'));
    await fireEvent.click($('#machine-projects-add')!);
    await waitFor(() => expect($('#machine-projects')).toHaveTextContent('no workspace work'));
    expect(onadded).not.toHaveBeenCalled();
  });
});

describe('a machine with several workspaces', () => {
  it('groups its projects by them, a project in two listed under each, a workspace listed whole marked', async () => {
    api.machineCatalog.mockResolvedValue({
      ok: true,
      answer: {
        workspaces: [
          { id: 'default', name: 'default', projects: [project('atm'), project('fig')] },
          { id: 'home', name: 'Home', all_listed: true, projects: [project('atm')] },
          { id: 'empty', name: 'Empty', projects: [] },
        ],
      },
    });
    const { onadded } = show();
    await waitFor(() => expect(document.querySelectorAll('fieldset')).toHaveLength(3));
    expect([...document.querySelectorAll('legend')].map((l) => l.textContent)).toEqual(['default', 'Home', 'Empty']);
    const home = $('[data-workspace="home"]')!;
    expect(home.querySelector('[data-all="home"]')).toBeChecked();
    expect(home.querySelector('[data-all="home"]')).toBeDisabled();
    expect(home).toHaveTextContent('All of Home on build-box, now and later · already in Work');
    expect(home.querySelector('[data-project="atm"]')).toBeDisabled();
    expect(home.querySelector('.machine-project-name')).toHaveTextContent('ATM · ATM');
    expect($('[data-workspace="empty"]')).toHaveTextContent('No projects in it yet.');
    await fireEvent.click($('[data-workspace="default"] [data-project="atm"]')!);
    await fireEvent.click($('[data-all="empty"]')!);
    expect($('#machine-projects-add')).toHaveTextContent('Add all of Empty and 1 project');
    await fireEvent.click($('#machine-projects-add')!);
    await waitFor(() => expect(onadded).toHaveBeenCalledWith(2));
    expect(api.addRemoteProjects.mock.calls).toEqual([
      ['work', 'build-box', 'default', [{ id: 'atm', name: 'ATM', path: '/home/me/atm' }]],
      ['work', 'build-box', 'empty', null],
    ]);
  });
});

describe('a machine with no projects', () => {
  it('says how to get one there in place of the list', async () => {
    api.machineCatalog.mockResolvedValue({
      ok: true,
      answer: { workspaces: [{ id: 'default', name: 'default', projects: [] }] },
    });
    show();
    await waitFor(() => expect($('#machine-projects-hint')).not.toBeNull());
    expect($('fieldset')).toBeNull();
    expect($('#machine-projects-hint')).toHaveClass('alone');
    expect($('#machine-projects-hint')).toHaveTextContent(unlistedHint('build-box'));
    expect($('#machine-projects-why-text')).toHaveTextContent(unlistedWhy('build-box'));
    expect($('#machine-projects-why')).toBeNull();
    expect($('#machine-projects-add')).toBeDisabled();
  });
});

describe('a machine that can’t be read', () => {
  it('says why, and reads it again on Try again; Cancel cancels', async () => {
    api.machineCatalog.mockResolvedValueOnce({ ok: false, message: 'build-box offline · retrying in 30 s' });
    api.machineCatalog.mockResolvedValueOnce({
      ok: true,
      answer: { workspaces: [{ id: 'default', projects: [project('atm')] }] },
    });
    const { oncancel } = show();
    expect(await waitFor(() => $('#machine-projects-loading') ?? $('#machine-projects-failure'))).not.toBeNull();
    await waitFor(() =>
      expect($('#machine-projects-failure')).toHaveTextContent('build-box offline · retrying in 30 s'),
    );
    await fireEvent.click($('#machine-projects-retry')!);
    await waitFor(() => expect($('[data-project="atm"]')).not.toBeNull());
    expect(api.machineCatalog).toHaveBeenCalledTimes(2);
    await fireEvent.click([...document.querySelectorAll('button')].find((b) => b.textContent === 'Cancel')!);
    expect(oncancel).toHaveBeenCalled();
  });
});
