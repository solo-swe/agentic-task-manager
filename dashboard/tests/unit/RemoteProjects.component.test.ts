import { render } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import RemoteProjects from '../../src/lib/overview/RemoteProjects.svelte';
import type { RemoteProject } from '../../src/lib/load';

const entry = (fields: Partial<RemoteProject>): RemoteProject => ({
  machine: 'box',
  machineName: 'Build box',
  workspace: 'default',
  all: false,
  id: 'atm',
  name: 'ATM',
  ...fields,
});

const rows = (container: HTMLElement) =>
  [...container.querySelectorAll('.remote-project')].map((row) => row.textContent?.replace(/\s+/g, ' ').trim());

describe('RemoteProjects (ATM-1043)', () => {
  it('a row per remote project, on its machine, to open in the app', () => {
    const { container } = render(RemoteProjects, {
      remote: [entry({}), entry({ machine: 'home', machineName: 'home', workspace: 'work', all: true, id: null })],
    });
    expect(container.querySelector('#remote-projects-title')?.textContent).toBe('On other machines');
    expect(rows(container)).toEqual([
      'ATM on Build box: open it in the app',
      'All projects of work on home: open it in the app',
    ]);
    expect([...container.querySelectorAll('.remote-project')].map((r) => r.getAttribute('data-machine'))).toEqual([
      'box',
      'home',
    ]);
    // Listed only: nothing in it opens a page
    expect(container.querySelector('#remote-projects a, #remote-projects button')).toBeNull();
  });

  it('nothing at all without remote projects', () => {
    expect(render(RemoteProjects, { remote: [] }).container.querySelector('#remote-projects')).toBeNull();
  });
});
