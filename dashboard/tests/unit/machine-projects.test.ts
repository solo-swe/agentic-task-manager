import { describe, expect, it } from 'vitest';
import {
  NO_PICKS,
  addLabel,
  additionsOf,
  catalogOf,
  pickAll,
  pickProject,
  unlistedHint,
  unlistedWhy,
  type MachineWorkspace,
} from '../../src/lib/machine-projects';

// ATM-1038: choosing a machine's projects for a workspace here
const project = (id: string, fields: Partial<MachineWorkspace['projects'][number]> = {}) => ({
  id,
  name: id.toUpperCase(),
  key: null,
  path: `/src/${id}`,
  missing: false,
  listed: false,
  ...fields,
});

describe('the machine’s catalog', () => {
  it('is its workspaces with their projects, as the app answers', () => {
    expect(
      catalogOf({
        workspaces: [
          {
            id: 'default',
            name: 'Default',
            all_listed: false,
            projects: [
              { id: 'atm', name: 'ATM', key: 'ATM', path: '/src/atm', missing: false, listed: true },
              { id: 'lab', path: '/src/lab', missing: true },
            ],
          },
          { id: 'work', all_listed: true, projects: [] },
        ],
      }),
    ).toEqual([
      {
        id: 'default',
        name: 'Default',
        allListed: false,
        projects: [
          { id: 'atm', name: 'ATM', key: 'ATM', path: '/src/atm', missing: false, listed: true },
          { id: 'lab', name: 'lab', key: null, path: '/src/lab', missing: true, listed: false },
        ],
      },
      { id: 'work', name: 'work', allListed: true, projects: [] },
    ]);
  });

  it('leaves out what has no ID or folder, and reads a malformed answer as none', () => {
    expect(
      catalogOf({
        workspaces: [
          { name: 'no id' },
          null,
          { id: 'w', projects: [{ id: 'no-path' }, { path: '/no/id' }, 'text', { id: 'ok', path: '/ok' }] },
        ],
      }),
    ).toEqual([
      {
        id: 'w',
        name: 'w',
        allListed: false,
        projects: [{ id: 'ok', name: 'ok', key: null, path: '/ok', missing: false, listed: false }],
      },
    ]);
    for (const answer of [null, 'text', {}, { workspaces: 'w' }, { workspaces: [{ id: 'w', projects: 'p' }] }])
      expect(catalogOf(answer).flatMap((w) => w.projects)).toEqual([]);
  });
});

describe('the additions picked', () => {
  const catalog: MachineWorkspace[] = [
    { id: 'default', name: 'Default', allListed: false, projects: [project('atm', { listed: true }), project('fig')] },
    { id: 'work', name: 'Work', allListed: false, projects: [project('lab'), project('web')] },
    { id: 'old', name: 'Old', allListed: true, projects: [project('x')] },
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
