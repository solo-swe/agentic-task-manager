import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import TaskGrid from '../../src/lib/tasks/TaskGrid.svelte';
import { machineLinks } from '../../src/lib/machines/links.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import type { TasksFile } from '../../src/lib/types';
import archive from '../fixtures/archive.json';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

// A remote project's home: atm@box is on the machine Build box
vi.mock('../../src/lib/api/remote', async (actual) => ({
  ...(await actual<typeof import('../../src/lib/api/remote')>()),
  remoteHome: (id: string) =>
    id === 'atm@box' ? { machine: 'box', machineName: 'Build box', workspace: 'default', project: 'atm' } : undefined,
}));

// ATM-1243: an older atm doesn't page, so a remote project's List waits for its atm to fit this app's
describe('TaskGrid: a remote project whose atm doesn’t fit', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
    dashboard.projectId = 'atm@box';
  });
  afterEach(() => {
    dashboard.projectId = null;
    machineLinks.fits = {};
  });

  it('says its machine runs an older atm, in place of the groups', () => {
    machineLinks.fits = { box: 'server-older' };
    const { container } = render(TaskGrid);
    expect(container.querySelector('.views-held')).toHaveTextContent(
      'Build box runs an older atm: update it to see its tasks here.',
    );
    expect(container.querySelector('.list-groups')).toBeNull();
  });

  it('fitting, or not known yet: the List, and no notice', () => {
    machineLinks.fits = { box: 'compatible' };
    expect(render(TaskGrid).container.querySelector('.views-held')).toBeNull();
    machineLinks.fits = {};
    expect(render(TaskGrid).container.querySelector('.list-groups')).not.toBeNull();
  });
});

// The List's end: the archive one click away (T-354)
describe('TaskGrid: the archived tasks hidden', () => {
  const withArchived = (n: number) => ({ ...standard, meta: { ...standard.meta, archived: n } });
  beforeEach(() => loadIntoDashboard(standard));

  it('says how many archived tasks the List leaves out, and a click shows them', async () => {
    loadIntoDashboard(withArchived(3), archive as TasksFile);
    const { container } = render(TaskGrid);
    const note = container.querySelector('#list-archived-toggle')!;
    expect(note).toHaveTextContent('3 archived tasks hidden · show');
    await fireEvent.click(note);
    expect(dashboard.includeArchived).toBe(true);
    // Shown: nothing hidden, so no note
    expect(container.querySelector('#list-archived-toggle')).toBeNull();
  });

  it('one archived task is "task"', () => {
    loadIntoDashboard(withArchived(1), archive as TasksFile);
    const { container } = render(TaskGrid);
    expect(container.querySelector('#list-archived-toggle')).toHaveTextContent('1 archived task hidden · show');
  });

  it('no note without an archive, nor while Include archived is on', () => {
    expect(render(TaskGrid).container.querySelector('#list-archived-toggle')).toBeNull();
    loadIntoDashboard(withArchived(3), archive as TasksFile);
    dashboard.includeArchived = true;
    expect(render(TaskGrid).container.querySelector('#list-archived-toggle')).toBeNull();
  });
});
