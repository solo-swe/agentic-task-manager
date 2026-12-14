import { describe, expect, it } from 'vitest';
import { unknownProject } from '../../src/lib/unknown-project';

// ATM-1040 (docs/remote-projects-design.md §5.3): the page for a project the address names that the workspace doesn't
// list, here or on another machine
const machines = [{ id: 'box', name: 'Build box' }];

describe('a project the page can’t show', () => {
  it.each([
    ['a project here', 'zz'],
    ['an @ with no machine’s ID after it', 'zz@'],
    ['an @ with nothing before it', '@box'],
    ['a machine’s ID atm doesn’t take', 'zz@-box'],
    ['two @s', 'zz@box@other'],
  ])('%s is a project here', (_, id) => {
    expect(unknownProject(id, machines, true)).toEqual({ kind: 'here', id });
  });

  it('on a machine the app doesn’t list: added first', () => {
    expect(unknownProject('atm@home', machines, true)).toEqual({ kind: 'no-machine', project: 'atm', machine: 'home' });
    expect(unknownProject('atm@home', [], true)).toEqual({ kind: 'no-machine', project: 'atm', machine: 'home' });
  });

  it('on a machine the app lists: by its name, the workspace not listing it', () => {
    expect(unknownProject('atm@box', machines, true)).toEqual({
      kind: 'not-listed',
      project: 'atm',
      machine: 'box',
      machineName: 'Build box',
    });
  });

  it('the machines not known yet: none is said to be missing', () => {
    expect(unknownProject('atm@home', null, true)).toEqual({
      kind: 'not-listed',
      project: 'atm',
      machine: 'home',
      machineName: 'home',
    });
  });

  it('in the browser, which reaches no machine: opened in the app', () => {
    expect(unknownProject('atm@box', machines, false)).toEqual({ kind: 'in-browser', project: 'atm', machine: 'box' });
  });
});
