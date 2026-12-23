import { describe, expect, it } from 'vitest';
import type { MachineProject, MachineWorkspace } from '$generated/api';
import {
  NO_PICKS,
  addLabel,
  additionsOf,
  pickAll,
  pickProject,
  serverWorkspaceName,
  unlistedHint,
  unlistedWhy,
} from '../../src/lib/machine-projects';

// ATM-1038: choosing a machine's projects for a workspace here
const project = (id: string, fields: Partial<MachineProject> = {}): MachineProject => ({
  id,
  name: id.toUpperCase(),
  key: null,
  path: `/src/${id}`,
  missing: false,
  listed: false,
  ...fields,
});

describe('a machine’s workspace', () => {
  it('is called by its name there, else its ID', () => {
    const workspace: MachineWorkspace = { id: 'work', name: 'Work', all_listed: false, projects: [] };
    expect(serverWorkspaceName(workspace)).toBe('Work');
    expect(serverWorkspaceName({ ...workspace, name: null })).toBe('work');
  });
});

describe('the additions picked', () => {
  const catalog: MachineWorkspace[] = [
    { id: 'default', name: 'Default', all_listed: false, projects: [project('atm', { listed: true }), project('fig')] },
    { id: 'work', name: 'Work', all_listed: false, projects: [project('lab'), project('web')] },
    { id: 'old', name: null, all_listed: true, projects: [project('x')] },
  ];

  it('are none until something is picked', () => {
    expect(additionsOf(catalog, NO_PICKS)).toEqual([]);
    expect(addLabel([])).toBe('Add');
  });

  it('are the projects picked in each workspace, in its order, but those listed already', () => {
    let picks = pickProject(NO_PICKS, 'default', 'atm', true);
    picks = pickProject(picks, 'default', 'fig', true);
    picks = pickProject(picks, 'work', 'web', true);
    picks = pickProject(picks, 'work', 'lab', true);
    picks = pickProject(picks, 'work', 'lab', false);
    const additions = additionsOf(catalog, picks);
    expect(additions).toEqual([
      { serverWorkspace: 'default', name: 'Default', projects: [{ id: 'fig', name: 'FIG', path: '/src/fig' }] },
      { serverWorkspace: 'work', name: 'Work', projects: [{ id: 'web', name: 'WEB', path: '/src/web' }] },
    ]);
    expect(addLabel(additions)).toBe('Add 2 projects');
    expect(addLabel(additions.slice(0, 1))).toBe('Add 1 project');
  });

  it('take a workspace whole over its projects picked, unless the workspace here lists it whole', () => {
    let picks = pickProject(NO_PICKS, 'work', 'lab', true);
    picks = pickAll(picks, 'work', true);
    picks = pickAll(picks, 'old', true);
    picks = pickProject(picks, 'default', 'fig', true);
    const additions = additionsOf(catalog, picks);
    expect(additions).toEqual([
      { serverWorkspace: 'default', name: 'Default', projects: [{ id: 'fig', name: 'FIG', path: '/src/fig' }] },
      { serverWorkspace: 'work', name: 'Work', projects: null },
    ]);
    expect(addLabel(additions)).toBe('Add all of Work and 1 project');
    expect(addLabel(additions.slice(1))).toBe('Add all of Work');
    expect(additionsOf(catalog, pickAll(picks, 'work', false))).toHaveLength(2);
    expect(additionsOf(catalog, pickAll(picks, 'work', false))[1].projects).toEqual([
      { id: 'lab', name: 'LAB', path: '/src/lab' },
    ]);
  });

  it('name a workspace without a name there by its ID', () => {
    const nameless: MachineWorkspace[] = [{ id: 'games', name: null, all_listed: false, projects: [project('go')] }];
    expect(additionsOf(nameless, pickAll(NO_PICKS, 'games', true))).toEqual([
      { serverWorkspace: 'games', name: 'games', projects: null },
    ]);
  });
});

describe('a project that isn’t listed', () => {
  it('is how to get it there, and why, naming the machine', () => {
    expect(unlistedHint('build-box')).toBe(
      'Don’t see your project? Run atm db migrate once in its folder on build-box.',
    );
    expect(unlistedWhy('build-box')).toContain('atm on build-box lists only the projects it has met there.');
    expect(unlistedWhy('build-box')).toContain('atm db init for a folder with no tasks yet');
  });
});
