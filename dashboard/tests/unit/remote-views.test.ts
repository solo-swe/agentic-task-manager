import { beforeEach, describe, expect, it, vi } from 'vitest';

// ATM-1041 (docs/remote-projects-design.md §5.4): the views across projects with the remote ones. This server's search
// and timeline, and each machine's answers, faked
const f = vi.hoisted(() => ({
  askMachine: vi.fn(),
  searchProjects: vi.fn(),
  loadAllTimeline: vi.fn(),
}));
vi.mock('../../src/lib/api/remote', async (actual) => ({ ...(await actual()), askMachine: f.askMachine }));
vi.mock('../../src/lib/load', async (actual) => ({ ...(await actual()), searchProjects: f.searchProjects }));
vi.mock('../../src/lib/api/timeline', async (actual) => ({ ...(await actual()), loadAllTimeline: f.loadAllTimeline }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(), isTauri: () => false }));

const { loadWorkspaceTimeline, remoteLanes, remoteMatches, remoteWorkspaces, searchWorkspace } =
  await import('../../src/lib/remote-views');
const { remoteEntries } = await import('../../src/lib/remote-projects');

const local = { id: 'p1', name: 'P1', path: '/p1', missing: false, summary: null, worktrees: [] };
const onBox = remoteEntries(
  {
    machine: 'box',
    machineName: 'Build box',
    workspace: 'work',
    all: false,
    projects: [
      { id: 'atm', name: 'ATM' },
      { id: 'lfb', name: 'LFB' },
    ],
  },
  null,
);
const onMini = remoteEntries(
  { machine: 'mini', machineName: 'Mini', workspace: 'default', all: false, projects: [{ id: 'x', name: 'X' }] },
  null,
);
const projects = [local, ...onBox, ...onMini];
const [box, mini] = remoteWorkspaces(projects);

const sprint = { name: 'S1', start: '2026-12-01T00:00:00Z' };
const lane = (id: string, name: string) => ({ id, name, sprints: [sprint], releases: [] });

beforeEach(() => {
  f.askMachine.mockReset();
  f.searchProjects.mockReset();
  f.loadAllTimeline.mockReset();
});

describe('the machines’ workspaces of the remote projects', () => {
  it('each with its projects there by page ID, in the order they come; local projects none', () => {
    expect(remoteWorkspaces(projects)).toEqual([
      {
        machine: 'box',
        machineName: 'Build box',
        workspace: 'work',
        pages: new Map([
          ['atm', 'atm@box'],
          ['lfb', 'lfb@box'],
        ]),
      },
      { machine: 'mini', machineName: 'Mini', workspace: 'default', pages: new Map([['x', 'x@mini']]) },
    ]);
    expect(remoteWorkspaces([local])).toEqual([]);
  });
});

describe('a machine’s answers', () => {
  it('its search: the projects listed here, by page ID; others, and what isn’t an ID, left out', () => {
    expect(remoteMatches(box, { atm: ['ATM-1', 7, 'ATM-2'], other: ['O-1'], lfb: 'LFB-1' })).toEqual(
      new Map([['atm@box', new Set(['ATM-1', 'ATM-2'])]]),
    );
    for (const odd of [null, [], 'x', 5]) expect(remoteMatches(box, odd)).toEqual(new Map());
  });

  it('its timeline: the lanes of the projects listed here, by page ID, named with the machine', () => {
    const answer = { from: 'a', to: 'b', projects: [lane('atm', 'ATM'), lane('other', 'OTHER'), { id: 'lfb' }] };
    expect(remoteLanes(box, answer, 'a', 'b')).toEqual([{ ...lane('atm@box', 'ATM @ Build box') }]);
    expect(remoteLanes(box, null, 'a', 'b')).toEqual([]);
  });
});

describe('search across the workspace', () => {
  it('this server’s matches and each machine’s, asked its workspace’s search there', async () => {
    f.searchProjects.mockResolvedValue(new Map([['p1', new Set(['T-1'])]]));
    f.askMachine.mockImplementation(async (machine: string) =>
      machine === 'box' ? { atm: ['ATM-1'] } : { x: ['X-9'] },
    );
    const found = await searchWorkspace('fix login', [box, mini]);
    expect(found).toEqual(
      new Map([
        ['p1', new Set(['T-1'])],
        ['atm@box', new Set(['ATM-1'])],
        ['x@mini', new Set(['X-9'])],
      ]),
    );
    expect(f.askMachine.mock.calls).toEqual([
      ['box', 'api/v2/workspaces/work/search?q=fix+login'],
      ['mini', 'api/v2/workspaces/default/search?q=fix+login'],
    ]);
  });

  it('a machine that doesn’t answer adds nothing; this server failing fails it, as before', async () => {
    f.searchProjects.mockResolvedValue(new Map([['p1', new Set(['T-1'])]]));
    f.askMachine.mockResolvedValue(null);
    expect(await searchWorkspace('x', [box])).toEqual(new Map([['p1', new Set(['T-1'])]]));
    f.searchProjects.mockRejectedValue(new Error('api/search: HTTP 500'));
    await expect(searchWorkspace('x', [box])).rejects.toThrow('HTTP 500');
  });

  it('no remote project: this server alone, no machine asked', async () => {
    f.searchProjects.mockResolvedValue(new Map());
    await searchWorkspace('x', []);
    expect(f.askMachine).not.toHaveBeenCalled();
  });
});

describe('All projects’ timeline across the workspace', () => {
  const here = { from: 'a', to: 'b', projects: [lane('p1', 'P1')] };

  it('no remote project: this server’s, asked with its tag; unchanged stays unchanged', async () => {
    f.loadAllTimeline.mockResolvedValue({ unchanged: true });
    expect(await loadWorkspaceTimeline('a', 'b', [], { etag: '"t"' })).toEqual({ unchanged: true });
    expect(f.loadAllTimeline).toHaveBeenCalledWith('a', 'b', undefined, { etag: '"t"' });
    expect(f.askMachine).not.toHaveBeenCalled();
  });

  it('with remote ones: this server’s lanes, then each machine’s for its projects, asked every time', async () => {
    f.loadAllTimeline.mockResolvedValue({ unchanged: false, timeline: here, validators: { etag: '"t2"' } });
    f.askMachine.mockImplementation(async (machine: string) =>
      machine === 'box' ? { projects: [lane('lfb', 'LFB')] } : null,
    );
    const result = await loadWorkspaceTimeline('a', 'b', [box, mini], { etag: '"t"' });
    expect(result).toEqual({
      unchanged: false,
      timeline: { ...here, projects: [lane('p1', 'P1'), lane('lfb@box', 'LFB @ Build box')] },
      validators: { etag: '"t2"' },
    });
    // Without the tag: the machines' answers have none to go with it
    expect(f.loadAllTimeline).toHaveBeenCalledWith('a', 'b', undefined);
    expect(f.askMachine.mock.calls).toEqual([
      ['box', 'api/v2/workspaces/work/timeline?from=a&to=b'],
      ['mini', 'api/v2/workspaces/default/timeline?from=a&to=b'],
    ]);
  });
});
