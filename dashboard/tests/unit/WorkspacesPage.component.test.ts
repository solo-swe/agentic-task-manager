import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { setRemoteHomes } from '../../src/lib/api/remote';
import type { WorkspaceMember } from '../../src/lib/api/workspace-changes';
import type { RemoteProject } from '../../src/lib/load';
import { machineLinks } from '../../src/lib/machines/links.svelte';
import { machineList } from '../../src/lib/machines/machine-list.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import WorkspacesPage from '../../src/lib/workspaces/WorkspacesPage.svelte';

// The Workspaces screen (ATM-844, docs/workspaces-sidebar-design.md §5.1): its address the page's, its changes and its
// members' reads a fake's, recording what it was asked
const navigate = vi.hoisted(() => vi.fn((to: string) => history.pushState(null, '', to)));
vi.mock('../../src/lib/navigation', async (actual) => ({ ...(await actual()), navigate }));
// The web app unless a test says the app (ATM-907: the web's way to another workspace is Open workspace)
const page = vi.hoisted(() => ({ inApp: false }));
vi.mock('../../src/lib/api/http', async (actual) => ({
  ...(await actual()),
  get inApp() {
    return page.inApp;
  },
}));
const api = vi.hoisted(() => ({
  members: {} as Record<string, WorkspaceMember[]>,
  loadMembers: vi.fn(async (id: string) => api.members[id] ?? []),
  remote: {} as Record<string, RemoteProject[]>,
  loadRemoteMembers: vi.fn(async (id: string) => api.remote[id] ?? []),
  createWorkspace: vi.fn(async () => ({ ok: true as const, body: {} })),
  editWorkspace: vi.fn(async () => ({ ok: true as const, body: {} })),
  deleteWorkspace: vi.fn(async () => ({ ok: true as const, body: {} })),
  addKnownProject: vi.fn(async () => ({ ok: true as const, body: {} })),
  removeProject: vi.fn(async () => ({ ok: true as const, body: {} })),
  removeRemoteEntry: vi.fn(async () => ({ ok: true as const, body: { removed: true } })),
  pruneWorkspace: vi.fn(async () => ({ ok: false as const, message: 'the app’s' })),
  addFolder: vi.fn(async () => ({ ok: false as const, message: 'A folder is added in the atm app.' })),
  setUpFolder: vi.fn(async () => ({ ok: false as const, message: 'A folder is added in the atm app.' })),
}));
vi.mock('../../src/lib/api/workspace-changes', () => api);
// The machines' commands (ATM-1042): none unless a test lists some; each watch recorded, its notices told by the test
const machines = vi.hoisted(() => ({
  listed: { machines: [] as unknown[], uses: [] as unknown[] },
  machinesInUse: vi.fn(async () => machines.listed),
  machineFacts: vi.fn(async (): Promise<unknown> => null),
  removeMachine: vi.fn(async (): Promise<unknown> => ({ ok: true, workspaces: ['work'] })),
  renameMachine: vi.fn(async (): Promise<unknown> => ({ ok: true })),
  retryMachine: vi.fn(async (): Promise<unknown> => ({ ok: true })),
  watchers: {} as Record<string, (notice: unknown) => void>,
  watchMachine: vi.fn((machine: string, told: (notice: unknown) => void) => {
    machines.watchers[machine] = told;
    return () => delete machines.watchers[machine];
  }),
}));
vi.mock('../../src/lib/api/machines', async (actual) => ({ ...(await actual()), ...machines }));

const member = (id: string, name: string, missing = false): WorkspaceMember => ({
  id,
  name,
  path: `/p/${id}`,
  missing,
});
/** The screen at the page's address */
const show = () => render(WorkspacesPage, { address: location.pathname + location.search });

describe('WorkspacesPage', () => {
  beforeEach(() => {
    dashboard.workspaces = [
      { id: 'default', projects: 2 },
      { id: 'work', projects: 2, name: 'Work', icon: 'briefcase', color: 'blue' },
    ];
    dashboard.workspace = 'default';
    api.members = {
      default: [member('a', 'Alpha'), member('b', 'Beta')],
      work: [member('a', 'Alpha'), member('g', 'Gone', true)],
    };
    api.remote = {};
    vi.spyOn(dashboard.loader, 'reloadWorkspaces').mockResolvedValue();
    for (const fn of Object.values(api)) if (typeof fn === 'function') (fn as ReturnType<typeof vi.fn>).mockClear();
    navigate.mockClear();
    page.inApp = false;
    history.replaceState(null, '', '/workspaces?w=work');
  });
  afterEach(() => {
    vi.restoreAllMocks();
    history.replaceState(null, '', '/');
    dashboard.workspaces = [{ id: 'default', projects: 0 }];
    dashboard.workspace = 'default';
  });

  const rows = (c: HTMLElement) => [...c.querySelectorAll<HTMLElement>('#workspaces-list .workspace-row')];

  it('lists every workspace by its mark and name, the shown one marked active, the selected one open', async () => {
    const { container } = show();
    expect(rows(container).map((r) => r.querySelector('.workspace-row-name')?.textContent)).toEqual([
      'default',
      'Work',
    ]);
    expect(rows(container)[0]).toHaveTextContent('active');
    expect(rows(container)[1]).toHaveAttribute('aria-current', 'true');
    expect(container.querySelector('#workspace-editor')).toHaveAttribute('data-id', 'work');
    expect(container.querySelector('#workspace-open')).toBeEnabled();
    // Its projects, a missing one marked; the webapp has no folder to add from, and prunes through the app
    await waitFor(() => expect(container.querySelectorAll('#workspace-projects li')).toHaveLength(2));
    expect(container.querySelector('#workspace-projects li.missing')).toHaveTextContent('missing');
    expect(container.querySelector('#workspace-prune')).toBeDisabled();
    expect(container.querySelector('.workspace-sub')).toHaveTextContent('2 projects, 1 missing');
    await fireEvent.click(rows(container)[0]);
    expect(navigate).toHaveBeenLastCalledWith('/workspaces?w=default', { replace: true });
  });

  it('the shown workspace says so, with neither Open workspace nor Make active; default has no Delete', async () => {
    for (const app of [false, true]) {
      page.inApp = app;
      history.replaceState(null, '', '/workspaces');
      const { container, unmount } = show();
      expect(container.querySelector('#workspace-editor')).toHaveAttribute('data-id', 'default');
      expect(container.querySelector('.workspace-active-badge')).toHaveTextContent('Active in this window');
      expect(container.querySelector('#workspace-open')).toBeNull();
      expect(container.querySelector('#workspace-make-active')).toBeNull();
      expect(container.querySelector('#workspace-delete')).toBeNull();
      unmount();
    }
  });

  it('in another workspace than default, its steps stay in it: a row chosen, New workspace (ATM-907)', async () => {
    dashboard.workspace = 'work';
    history.replaceState(null, '', '/w/work/workspaces?w=work');
    const { container } = show();
    await fireEvent.click(rows(container)[0]);
    expect(navigate).toHaveBeenLastCalledWith('/w/work/workspaces?w=default', { replace: true });
    await fireEvent.click(container.querySelector('#workspaces-new')!);
    expect(navigate.mock.lastCall?.[0]).toMatch(/^\/w\/work\/workspaces\?.*draft/);
  });

  it('in the app, Add a machine opens its dialog; the web app has none (ATM-1037)', async () => {
    const opened = vi.spyOn(dashboard, 'openDialog').mockImplementation(() => {});
    const web = show();
    expect(web.container.querySelector('#workspaces-add-machine')).toBeNull();
    web.unmount();
    page.inApp = true;
    const { container } = show();
    await fireEvent.click(container.querySelector('#workspaces-add-machine')!);
    expect(opened).toHaveBeenCalledWith('add-machine');
  });

  describe('the machines, in the app (ATM-1042)', () => {
    const box = { id: 'box', name: 'Build box', host: 'build-box.lan', user: 'me', route: 'ssh' };
    const home = { id: 'home', name: 'home-server', host: 'home-server', route: 'ssh' };
    const entry = (machine: string, extra: Record<string, unknown>) => ({
      machine,
      machine_name: machine,
      workspace: 'default',
      all: false,
      ...extra,
    });
    const tell = (machine: string, state: unknown, words: string | null = null) =>
      machines.watchers[machine]?.({ machine, state, words });
    const machineRows = (c: HTMLElement) => [...c.querySelectorAll<HTMLElement>('#machines-list .machine-row')];

    beforeEach(() => {
      page.inApp = true;
      machines.listed = {
        machines: [box, home],
        uses: [
          {
            workspace: 'work',
            entries: [entry('box', { id: 'atm', name: 'ATM' }), entry('box', { id: 'lab', name: 'LAB' })],
          },
          { workspace: 'default', entries: [entry('box', { all: true })] },
        ],
      };
      for (const fn of Object.values(machines))
        if (typeof fn === 'function') (fn as ReturnType<typeof vi.fn>).mockClear();
      machines.watchers = {};
      // The singletons the screen shares with the rest of the page
      machineLinks.states = {};
      machineLinks.problem = null;
      machineList.facts = {};
      machineList.notice = null;
      machineList.problem = null;
    });
    afterEach(() => {
      machines.listed = { machines: [], uses: [] };
    });

    it('lists each machine with its route and state, each watched while the screen shows', async () => {
      const { container, unmount } = show();
      await waitFor(() => expect(machineRows(container)).toHaveLength(2));
      expect(machineRows(container).map((r) => r.textContent?.replace(/\s+/g, ' ').trim())).toEqual([
        'Build box ssh · not connected',
        'home-server ssh · not connected',
      ]);
      await waitFor(() => expect(Object.keys(machines.watchers).sort()).toEqual(['box', 'home']));
      tell('box', { kind: 'connected' });
      tell('home', { kind: 'offline' }, 'home-server is offline');
      await waitFor(() => expect(machineRows(container)[0]).toHaveTextContent('ssh · connected'));
      expect(machineRows(container)[1]).toHaveTextContent('ssh · offline');
      expect(machineRows(container)[0].querySelector('.machine-row-mark')).toHaveAttribute('data-state', 'connected');
      unmount();
      expect(machines.watchers).toEqual({});
    });

    it('the web app lists none, and asks the app nothing', async () => {
      page.inApp = false;
      const { container } = show();
      await Promise.resolve();
      expect(container.querySelector('#machines-list')).toBeNull();
      expect(machines.machinesInUse).not.toHaveBeenCalled();
    });

    it('a row opens the machine at its address, in place of a workspace', async () => {
      const { container } = show();
      await waitFor(() => expect(machineRows(container)).toHaveLength(2));
      await fireEvent.click(machineRows(container)[0]);
      expect(navigate).toHaveBeenLastCalledWith('/workspaces?machine=box', { replace: true });
    });

    it('a machine shows how it is reached, its state, what atm there says once connected, and the workspaces using it', async () => {
      history.replaceState(null, '', '/workspaces?machine=box');
      machines.machineFacts.mockResolvedValue({ version: '0.48.0', os: 'linux', arch: 'aarch64' });
      const { container } = show();
      await waitFor(() => expect(container.querySelector('#machine-detail')).toHaveAttribute('data-id', 'box'));
      expect(container.querySelector('#workspace-editor[data-id="work"]')).toBeNull();
      expect(machineRows(container)[0]).toHaveAttribute('aria-current', 'true');
      expect(container.querySelector('.workspace-title-name')).toHaveTextContent('Build box');
      expect(container.querySelector('#machine-line')).toHaveTextContent('SSH · me@build-box.lan');
      expect(machines.machineFacts).not.toHaveBeenCalled();
      tell('box', { kind: 'offline' }, 'build box is offline: retrying in 30 s');
      await waitFor(() => expect(container.querySelector('#machine-words')).toHaveTextContent('retrying in 30 s'));
      expect(container.querySelector('#machine-state')).toHaveTextContent('offline');
      tell('box', { kind: 'connected' });
      await waitFor(() =>
        expect(container.querySelector('#machine-line')).toHaveTextContent(
          'SSH · me@build-box.lan · atm 0.48.0 · Linux arm64',
        ),
      );
      expect(machines.machineFacts).toHaveBeenCalledWith('box');
      expect(container.querySelector('#machine-words')).toBeNull();
      expect(
        [...container.querySelectorAll('#machine-uses li')].map((li) => li.textContent?.replace(/\s+/g, ' ').trim()),
      ).toEqual(['Work ATM, LAB', 'default all projects']);
    });

    it('a machine no workspace uses says how to add its projects', async () => {
      history.replaceState(null, '', '/workspaces?machine=home');
      const { container } = show();
      await waitFor(() => expect(container.querySelector('#machine-unused')).toHaveTextContent('From another machine'));
    });

    it('Reconnect connects again, and watches the new connection', async () => {
      history.replaceState(null, '', '/workspaces?machine=box');
      const { container } = show();
      await waitFor(() => expect(machines.watchMachine).toHaveBeenCalledTimes(2));
      await fireEvent.click(container.querySelector('#machine-reconnect')!);
      expect(machines.retryMachine).toHaveBeenCalledWith('box');
      await waitFor(() => expect(machines.watchMachine.mock.calls.length).toBeGreaterThanOrEqual(4));
    });

    it('Rename renames it in place: Enter saves, Escape leaves it', async () => {
      history.replaceState(null, '', '/workspaces?machine=box');
      const reload = vi.spyOn(dashboard.loader, 'reload').mockResolvedValue();
      const { container } = show();
      await waitFor(() => expect(container.querySelector('#machine-rename')).not.toBeNull());
      await fireEvent.click(container.querySelector('#machine-rename')!);
      const box_ = container.querySelector<HTMLInputElement>('#machine-name')!;
      expect(box_).toHaveFocus();
      await fireEvent.input(box_, { target: { value: 'Other' } });
      await fireEvent.keyDown(box_, { key: 'Escape' });
      expect(container.querySelector('#machine-name')).toBeNull();
      expect(machines.renameMachine).not.toHaveBeenCalled();
      await fireEvent.click(container.querySelector('#machine-rename')!);
      const again = container.querySelector<HTMLInputElement>('#machine-name')!;
      await fireEvent.input(again, { target: { value: 'Builder' } });
      await fireEvent.keyDown(again, { key: 'Enter' });
      await waitFor(() => expect(machines.renameMachine).toHaveBeenCalledWith('box', 'Builder'));
      await waitFor(() => expect(reload).toHaveBeenCalled());
    });

    it('Remove machine removes it at once, then says what it did on the screen', async () => {
      history.replaceState(null, '', '/workspaces?machine=box');
      const reload = vi.spyOn(dashboard.loader, 'reload').mockResolvedValue();
      const { container } = show();
      await waitFor(() => expect(container.querySelector('#machine-remove')).not.toBeNull());
      machines.listed = { machines: [home], uses: [] };
      await fireEvent.click(container.querySelector('#machine-remove')!);
      await waitFor(() => expect(machines.removeMachine).toHaveBeenCalledWith('box'));
      await waitFor(() => expect(navigate).toHaveBeenLastCalledWith('/workspaces?w=default', { replace: true }));
      expect(dashboard.loader.reloadWorkspaces).toHaveBeenCalled();
      expect(reload).toHaveBeenCalled();
      // The screen at its new address says what was done
      const after = show();
      await waitFor(() =>
        expect(after.container.querySelector('#machine-removed')).toHaveTextContent(
          'Build box is removed, and its projects from Work. Nothing on Build box changed.',
        ),
      );
      await waitFor(() => expect(machineRows(after.container)).toHaveLength(1));
    });

    it('a refused removal says why and keeps the machine', async () => {
      history.replaceState(null, '', '/workspaces?machine=box');
      machines.removeMachine.mockResolvedValueOnce({ ok: false, message: 'no machine box' });
      const { container } = show();
      await waitFor(() => expect(container.querySelector('#machine-remove')).not.toBeNull());
      await fireEvent.click(container.querySelector('#machine-remove')!);
      await waitFor(() =>
        expect(container.querySelector('#machine-detail [role="alert"]')).toHaveTextContent('no machine box'),
      );
      expect(navigate).not.toHaveBeenCalled();
    });

    it('a machine that isn’t listed says so', async () => {
      history.replaceState(null, '', '/workspaces?machine=gone');
      const { container } = show();
      await waitFor(() =>
        expect(container.querySelector('#machine-none')).toHaveTextContent('There is no machine gone.'),
      );
    });
  });

  it('in the web app, which has no switcher, Open workspace opens its page (ATM-907)', async () => {
    const open = vi.spyOn(dashboard, 'openWorkspace').mockImplementation(() => {});
    const { container } = show();
    expect(container.querySelector('#workspace-make-active')).toBeNull();
    await fireEvent.click(container.querySelector('#workspace-open')!);
    expect(open).toHaveBeenCalledWith('work');
  });

  it('in the app, Make active shows it in this window, the screen staying on it', async () => {
    page.inApp = true;
    const { container } = show();
    expect(container.querySelector('#workspace-open')).toBeNull();
    await fireEvent.click(container.querySelector('#workspace-make-active')!);
    expect(navigate).toHaveBeenLastCalledWith('/w/work/workspaces?w=work');
  });

  it('renames it in place: the pen, then Enter saves; Escape leaves it as it was', async () => {
    const { container } = show();
    await fireEvent.click(container.querySelector('#workspace-rename')!);
    let nameBox = container.querySelector<HTMLInputElement>('#workspace-name')!;
    expect(document.activeElement).toBe(nameBox);
    expect(nameBox.value).toBe('Work');
    await fireEvent.input(nameBox, { target: { value: 'Nope' } });
    await fireEvent.keyDown(nameBox, { key: 'Escape' });
    expect(container.querySelector('#workspace-name')).toBeNull();
    await fireEvent.click(container.querySelector('#workspace-rename')!);
    nameBox = container.querySelector<HTMLInputElement>('#workspace-name')!;
    await fireEvent.input(nameBox, { target: { value: ' Office ' } });
    await fireEvent.keyDown(nameBox, { key: 'Enter' });
    expect(api.editWorkspace.mock.calls).toEqual([['work', { name: 'Office' }]]);
    // The same name again isn't a change
    await fireEvent.click(container.querySelector('#workspace-rename')!);
    await fireEvent.blur(container.querySelector('#workspace-name')!);
    expect(api.editWorkspace).toHaveBeenCalledTimes(1);
  });

  it('picks its color and icon by a click on its mark, then on one', async () => {
    const { container } = show();
    await fireEvent.click(container.querySelector('#workspace-look-trigger')!);
    const menu = await waitFor(() => {
      const found = document.querySelector<HTMLElement>('#workspace-look-menu');
      expect(found).not.toBeNull();
      return found!;
    });
    expect(menu.querySelector('.workspace-swatch[data-color="blue"]')).toHaveAttribute('aria-pressed', 'true');
    expect(menu.querySelector('.workspace-icon-choice[data-icon="briefcase"]')).toHaveAttribute('aria-pressed', 'true');
    // ATM-885: every workspace icon, drawn, named for people, in the workspace's color; its initial first
    const choices = [...menu.querySelectorAll<HTMLElement>('.workspace-icon-choice')];
    // Its initial, the hundred, and the machines' six (ATM-1092)
    expect(choices).toHaveLength(107);
    expect(menu.querySelector('.workspace-icon-choice[data-icon="grid-2x2"]')).toHaveAttribute('title', 'Grid 2x2');
    expect(choices[0].dataset.icon).toBe('');
    expect(choices.slice(1).every((c) => c.querySelector('svg'))).toBe(true);
    expect(menu.querySelector('.workspace-icon-choice[data-icon="building-2"]')).toHaveAttribute('title', 'Building 2');
    expect(menu.querySelector<HTMLElement>('.workspace-icons')!.style.getPropertyValue('--icon-color')).toBe(
      'var(--project-2)',
    );
    await fireEvent.click(menu.querySelector('.workspace-swatch[data-color=""]')!);
    await fireEvent.click(menu.querySelector('.workspace-icon-choice[data-icon="rocket"]')!);
    await fireEvent.click(menu.querySelector('.workspace-icon-choice[data-icon=""]')!);
    expect(api.editWorkspace.mock.calls).toEqual([
      ['work', { color: '' }],
      ['work', { icon: 'rocket' }],
      ['work', { icon: '' }],
    ]);
  });

  it('an icon from before ATM-885 (an emoji) counts as none: its initial is the one picked', async () => {
    dashboard.workspaces = dashboard.workspaces.map((w) => (w.id === 'work' ? { ...w, icon: '💼' } : w));
    const { container } = show();
    expect(container.querySelector('#workspace-look-trigger .workspace-mark')).toHaveTextContent('W');
    await fireEvent.click(container.querySelector('#workspace-look-trigger')!);
    const menu = await waitFor(() => document.querySelector<HTMLElement>('#workspace-look-menu')!);
    expect(menu.querySelector('.workspace-icon-choice[data-icon=""]')).toHaveAttribute('aria-pressed', 'true');
  });

  it('removes a project after asking, saying its folder and tasks stay', async () => {
    const { container } = show();
    await waitFor(() => expect(container.querySelectorAll('#workspace-projects li')).toHaveLength(2));
    await fireEvent.click(screen.getByRole('button', { name: 'Remove Alpha from Work' }));
    expect(api.removeProject).not.toHaveBeenCalled();
    expect(document.querySelector('#workspace-remove-panel')).toHaveTextContent(
      'Alpha leaves Work only. Its folder and its tasks stay',
    );
    await fireEvent.click(document.querySelector('#workspace-remove-confirm')!);
    expect(api.removeProject).toHaveBeenCalledWith('work', 'a');
  });

  it('asks in the project’s card, not over the page: Cancel has the focus, Escape is Cancel', async () => {
    const { container } = show();
    await waitFor(() => expect(container.querySelectorAll('#workspace-projects li')).toHaveLength(2));
    await fireEvent.click(screen.getByRole('button', { name: 'Remove Alpha from Work' }));
    const asking = container.querySelector('#workspace-projects li[data-id="a"] #workspace-remove-panel')!;
    expect(asking).not.toBeNull();
    expect(document.querySelector('.detail-overlay')).toBeNull();
    expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus();
    await fireEvent.keyDown(screen.getByRole('button', { name: 'Cancel' }), { key: 'Escape' });
    expect(document.querySelector('#workspace-remove-panel')).toBeNull();
    await fireEvent.click(container.querySelector('#workspace-delete')!);
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(document.querySelector('#workspace-delete-dialog-panel')).toBeNull();
    expect(api.removeProject).not.toHaveBeenCalled();
    expect(api.deleteWorkspace).not.toHaveBeenCalled();
  });

  it('&remove=<project> asks to remove that project once its projects are read (a project’s right-click)', async () => {
    history.replaceState(null, '', '/workspaces?w=work&remove=a');
    const { container, unmount } = show();
    await waitFor(() =>
      expect(container.querySelector('#workspace-projects li[data-id="a"] #workspace-remove-panel')).toHaveTextContent(
        'Remove Alpha?',
      ),
    );
    expect(api.removeProject).not.toHaveBeenCalled();
    unmount();
    // One it doesn't list: nothing asked
    history.replaceState(null, '', '/workspaces?w=work&remove=zzz');
    const other = show();
    await waitFor(() => expect(other.container.querySelectorAll('#workspace-projects li')).toHaveLength(2));
    expect(document.querySelector('#workspace-remove-panel')).toBeNull();
  });

  it('&delete opens it asking to delete it (the sidebar switcher’s Delete workspace…); never default', async () => {
    history.replaceState(null, '', '/workspaces?w=work&delete');
    const { unmount } = show();
    await waitFor(() =>
      expect(document.querySelector('#workspace-delete-dialog-panel')).toHaveTextContent('Delete Work?'),
    );
    expect(api.deleteWorkspace).not.toHaveBeenCalled();
    unmount();
    history.replaceState(null, '', '/workspaces?w=default&delete');
    show();
    await waitFor(() => expect(document.querySelector('#workspace-editor')).toHaveAttribute('data-id', 'default'));
    expect(document.querySelector('#workspace-delete-dialog-panel')).toBeNull();
  });

  it('deletes the workspace after asking, saying how many projects it lists', async () => {
    const { container } = show();
    await waitFor(() => expect(container.querySelectorAll('#workspace-projects li')).toHaveLength(2));
    await fireEvent.click(container.querySelector('#workspace-delete')!);
    expect(document.querySelector('#workspace-delete-dialog-panel')).toHaveTextContent(
      'It lists 2 projects. They stay',
    );
    await fireEvent.click(document.querySelector('#workspace-delete-confirm')!);
    await waitFor(() => expect(api.deleteWorkspace).toHaveBeenCalledWith('work'));
    // Not the one shown: the screen goes on, on the one shown
    await waitFor(() => expect(navigate).toHaveBeenLastCalledWith('/workspaces?w=default', { replace: true }));
  });

  it('adds a project atm knows from another workspace; not one it has, nor a missing one', async () => {
    history.replaceState(null, '', '/workspaces?w=work&add');
    show();
    await waitFor(() => expect(document.querySelectorAll('.workspace-known-project')).toHaveLength(1));
    const offered = document.querySelector<HTMLElement>('.workspace-known-project')!;
    expect(offered).toHaveTextContent('Beta');
    // The browser adds no folder: the app does
    expect(document.querySelector('#workspace-folder-app')).toHaveTextContent('A folder is added in the atm app.');
    expect(document.querySelector('#workspace-folder-path')).toBeNull();
    await fireEvent.click(offered);
    await waitFor(() => expect(api.addKnownProject).toHaveBeenCalledWith('work', 'default', 'b'));
  });

  it('Add project says when every project atm knows is in it already', async () => {
    api.members.default = [member('a', 'Alpha')];
    history.replaceState(null, '', '/workspaces?w=work&add');
    show();
    await waitFor(() =>
      expect(document.querySelector('#workspace-known-none')).toHaveTextContent(
        'Every project atm knows is in this workspace.',
      ),
    );
  });

  // ATM-1053: its remote projects, after its own, by machine; counted with them
  it('lists its remote projects by machine after its own, a machine not connected saying so, and counts them', async () => {
    const remote = (machine: string, machineName: string, over: Partial<RemoteProject> = {}): RemoteProject => ({
      machine,
      machineName,
      workspace: 'default',
      all: false,
      id: 'atm',
      name: 'ATM',
      ...over,
    });
    api.remote.work = [
      remote('box', 'Build box'),
      remote('home', 'home-server', { all: true, id: null, name: null }),
      remote('box', 'Build box', { id: 'lab', name: 'Lab' }),
    ];
    machineLinks.states = {
      box: { state: { kind: 'connected' }, words: null, toldAt: 0 },
      home: { state: { kind: 'offline' }, words: 'home-server is offline', toldAt: 0 },
    };
    const { container } = show();
    const groups = () => [...container.querySelectorAll<HTMLElement>('.workspace-machine-group')];
    await waitFor(() => expect(groups()).toHaveLength(2));
    expect(groups().map((g) => g.querySelector('h3')?.textContent)).toEqual([
      'On Build box',
      'On home-server · offline',
    ]);
    expect([...groups()[0].querySelectorAll('.workspace-project-name')].map((n) => n.textContent)).toEqual([
      'ATM',
      'Lab',
    ]);
    expect(groups()[1]).toHaveTextContent('All projects of its default workspace');
    expect(container.querySelector('#workspace-project-count')).toHaveTextContent('5');
    expect(container.querySelector('.workspace-sub')).toHaveTextContent('5 projects, 1 missing');
    expect(api.loadRemoteMembers).toHaveBeenCalledWith('work');
    machineLinks.states = {};
  });

  // ATM-1107: a remote entry removed from its row, or from a remote project's right-click, after the same question
  describe('a remote entry removed', () => {
    beforeEach(() => {
      api.remote.work = [
        { machine: 'box', machineName: 'Build box', workspace: 'default', all: false, id: 'atm', name: 'ATM' },
        { machine: 'box', machineName: 'Build box', workspace: 'work', all: true, id: null, name: null },
      ];
    });
    afterEach(() => setRemoteHomes([]));
    const asking = () => document.querySelector('#workspace-remove-panel');

    it('its row asks in place, saying nothing on the machine changes, then removes it by its ID there', async () => {
      const { container } = show();
      await waitFor(() => expect(container.querySelectorAll('.workspace-project.remote')).toHaveLength(2));
      await fireEvent.click(screen.getByRole('button', { name: 'Remove ATM on Build box from Work' }));
      expect(
        container.querySelector('.workspace-project.remote[data-entry="default atm"] #workspace-remove-panel'),
      ).not.toBeNull();
      expect(asking()).toHaveTextContent(
        'Remove ATM on Build box? It leaves Work only. Nothing on Build box changes, and the machine stays in your machines.',
      );
      expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus();
      expect(api.removeRemoteEntry).not.toHaveBeenCalled();
      await fireEvent.click(document.querySelector('#workspace-remove-confirm')!);
      await waitFor(() =>
        expect(api.removeRemoteEntry).toHaveBeenCalledWith('work', {
          machine: 'box',
          workspace: 'default',
          project: 'atm',
        }),
      );
      expect(dashboard.loader.reloadWorkspaces).toHaveBeenCalled();
    });

    it('all of a machine workspace’s is removed as one entry; Escape asks nothing more', async () => {
      const { container } = show();
      await waitFor(() => expect(container.querySelectorAll('.workspace-project.remote')).toHaveLength(2));
      const all = 'Remove All projects of its work workspace on Build box from Work';
      await fireEvent.click(screen.getByRole('button', { name: all }));
      expect(asking()).toHaveTextContent('They leave Work only.');
      await fireEvent.keyDown(screen.getByRole('button', { name: 'Cancel' }), { key: 'Escape' });
      expect(asking()).toBeNull();
      await fireEvent.click(screen.getByRole('button', { name: all }));
      await fireEvent.click(document.querySelector('#workspace-remove-confirm')!);
      await waitFor(() =>
        expect(api.removeRemoteEntry).toHaveBeenCalledWith('work', {
          machine: 'box',
          workspace: 'work',
          project: null,
        }),
      );
    });

    it('one question at a time: a local project’s replaces a remote one’s', async () => {
      const { container } = show();
      await waitFor(() => expect(container.querySelectorAll('.workspace-project.remote')).toHaveLength(2));
      await fireEvent.click(screen.getByRole('button', { name: 'Remove ATM on Build box from Work' }));
      await fireEvent.click(screen.getByRole('button', { name: 'Remove Alpha from Work' }));
      expect(document.querySelectorAll('#workspace-remove-panel')).toHaveLength(1);
      expect(asking()).toHaveTextContent('Remove Alpha?');
    });

    it('a refusal is said on the screen', async () => {
      api.removeRemoteEntry.mockResolvedValueOnce({ ok: false, message: 'no workspace work' } as never);
      const { container } = show();
      await waitFor(() => expect(container.querySelectorAll('.workspace-project.remote')).toHaveLength(2));
      await fireEvent.click(screen.getByRole('button', { name: 'Remove ATM on Build box from Work' }));
      await fireEvent.click(document.querySelector('#workspace-remove-confirm')!);
      await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('no workspace work'));
    });

    it.each([
      ['its own entry', 'atm@box', 'default', 'atm', 'default atm'],
      ['the entry of all of its machine workspace’s, without one of its own', 'ci@box', 'work', 'ci', 'work *'],
    ])('&remove=<page ID> asks for %s', async (_, page, workspace, project, key) => {
      setRemoteHomes([[page, { machine: 'box', machineName: 'Build box', workspace, project }]]);
      history.replaceState(null, '', `/workspaces?w=work&remove=${encodeURIComponent(page)}`);
      const { container } = show();
      await waitFor(() =>
        expect(
          container.querySelector(`.workspace-project.remote[data-entry="${key}"] #workspace-remove-panel`),
        ).not.toBeNull(),
      );
      expect(api.removeRemoteEntry).not.toHaveBeenCalled();
    });

    it('&remove=<page ID> of a project no entry lists asks nothing', async () => {
      setRemoteHomes([['x@box', { machine: 'box', machineName: 'Build box', workspace: 'games', project: 'x' }]]);
      history.replaceState(null, '', '/workspaces?w=work&remove=x%40box');
      const { container } = show();
      await waitFor(() => expect(container.querySelectorAll('.workspace-project.remote')).toHaveLength(2));
      expect(asking()).toBeNull();
    });
  });

  it('a workspace with only remote projects lists them, without saying it has none', async () => {
    api.members.work = [];
    api.remote.work = [{ machine: 'box', machineName: 'box', workspace: 'default', all: true, id: null, name: null }];
    const { container } = show();
    await waitFor(() => expect(container.querySelector('.workspace-machine-group')).not.toBeNull());
    expect(container.querySelector('.workspace-machine-group h3')).toHaveTextContent('On box');
    expect(container.querySelector('.workspace-empty')).toBeNull();
    expect(container.querySelector('#workspace-project-count')).toHaveTextContent('1');
  });

  it('reads its projects again when the workspaces are, so a project added elsewhere shows', async () => {
    api.members.work = [];
    const { container } = show();
    await waitFor(() => expect(container.querySelector('.workspace-empty')).not.toBeNull());
    // The Add machine dialog adds one, then reloads the workspaces
    api.remote.work = [
      { machine: 'gone', machineName: 'gone', workspace: 'default', all: false, id: 'om', name: 'omega' },
    ];
    dashboard.workspaces = dashboard.workspaces.map((w) => ({ ...w }));
    await waitFor(() => expect(container.querySelector('.workspace-machine-group h3')).toHaveTextContent('On gone'));
    expect(container.querySelector('#workspace-project-count')).toHaveTextContent('1');
  });

  it('a workspace with no projects says how to add one', async () => {
    api.members.work = [];
    const { container } = show();
    await waitFor(() =>
      expect(container.querySelector('.workspace-empty')).toHaveTextContent('No projects yet. Add one atm knows'),
    );
    expect(container.querySelector('#workspace-prune')).toBeNull();
  });

  it('moves a workspace with Alt and the arrows', async () => {
    const { container } = show();
    await fireEvent.keyDown(rows(container)[1], { key: 'ArrowUp', altKey: true });
    expect(api.editWorkspace).toHaveBeenCalledWith('work', { order: { before: 'default' } });
    await fireEvent.keyDown(rows(container)[0], { key: 'ArrowUp', altKey: true });
    expect(api.editWorkspace).toHaveBeenCalledTimes(1);
  });

  it('a workspace that isn’t there says so', () => {
    history.replaceState(null, '', '/workspaces?w=nope');
    const { container } = show();
    expect(container.querySelector('#workspaces-none')).toHaveTextContent('There is no workspace nope.');
  });
});

describe('WorkspacesPage: a new workspace', () => {
  beforeEach(() => {
    dashboard.workspaces = [
      { id: 'default', projects: 1 },
      { id: 'work', projects: 0, name: 'Work', color: 'green' },
    ];
    dashboard.workspace = 'default';
    api.members = { default: [member('a', 'Alpha')], work: [] };
    vi.spyOn(dashboard.loader, 'reloadWorkspaces').mockResolvedValue();
    api.createWorkspace.mockClear();
    api.addKnownProject.mockClear();
    navigate.mockClear();
    history.replaceState(null, '', '/workspaces?draft');
  });
  afterEach(() => {
    vi.restoreAllMocks();
    history.replaceState(null, '', '/');
  });

  it('is unsaved, its name focused and required, its mark its initial on the first unused color', async () => {
    const { container } = show();
    expect(container.querySelector('#workspace-draft-row')).toHaveTextContent('New workspace');
    expect(document.activeElement).toBe(container.querySelector('#workspace-draft-name'));
    expect(container.querySelector('#workspace-draft-create')).toBeDisabled();
    const mark = () => container.querySelector('#workspace-draft-look-trigger .workspace-mark')!;
    expect(mark()).toHaveAttribute('data-color', 'blue');
    expect(container.querySelector('#workspaces-new')).toBeDisabled();
    await fireEvent.input(container.querySelector('#workspace-draft-name')!, { target: { value: 'home' } });
    expect(mark()).toHaveTextContent('H');
  });

  it('a name taken already is refused, saying so', async () => {
    const { container } = show();
    await fireEvent.input(container.querySelector('#workspace-draft-name')!, { target: { value: 'work' } });
    expect(container.querySelector('#workspace-draft-problem')).toHaveTextContent(
      'There is a workspace called work already.',
    );
    expect(container.querySelector('#workspace-draft-create')).toBeDisabled();
  });

  it('Create makes it with its look and the projects picked, then shows it in this window', async () => {
    const { container } = show();
    await fireEvent.input(container.querySelector('#workspace-draft-name')!, { target: { value: 'Side projects' } });
    await fireEvent.click(container.querySelector('#workspace-draft-look-trigger')!);
    await waitFor(() => expect(document.querySelector('#workspace-draft-look-menu')).not.toBeNull());
    await fireEvent.click(document.querySelector('#workspace-draft-look-menu [data-icon="flask-conical"]')!);
    await fireEvent.click(document.querySelector('#workspace-draft-look-menu [data-color="pink"]')!);
    await waitFor(() => expect(container.querySelectorAll('.workspace-pick')).toHaveLength(1));
    const card = container.querySelector('.workspace-pick')!;
    await fireEvent.click(card);
    expect(card).toHaveAttribute('aria-pressed', 'true');
    expect(container.querySelector('.workspace-sub')).toHaveTextContent('1 project picked');
    await fireEvent.click(container.querySelector('#workspace-draft-create')!);
    await waitFor(() => expect(navigate).toHaveBeenLastCalledWith('/w/side-projects/workspaces?w=side-projects'));
    expect(api.createWorkspace).toHaveBeenCalledWith('side-projects', {
      name: 'Side projects',
      color: 'pink',
      icon: 'flask-conical',
    });
    expect(api.addKnownProject).toHaveBeenCalledWith('side-projects', 'default', 'a');
  });

  it('Cancel drops it, nothing written', async () => {
    const { container } = show();
    await fireEvent.input(container.querySelector('#workspace-draft-name')!, { target: { value: 'Home' } });
    await fireEvent.click(container.querySelector('#workspace-draft-cancel')!);
    expect(navigate).toHaveBeenLastCalledWith('/workspaces?w=default', { replace: true });
    expect(api.createWorkspace).not.toHaveBeenCalled();
  });
});
