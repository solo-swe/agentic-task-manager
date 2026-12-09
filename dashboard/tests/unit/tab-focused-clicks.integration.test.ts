import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { appTabs } from '../../src/lib/app-tabs.svelte';
import { currentAddress } from '../../src/lib/navigation';
import { dashboard } from '../../src/lib/state.svelte';
import type { Task } from '../../src/lib/types';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

// ATM-809 (docs/tab-focused-layout-design.md §5.2, §8.2): tab-focused, a task and a document open their own page in the
// tab; project-focused, as on the web, the details and the viewer over the page. The layouts are the app's. The
// dashboard's state, navigation and the app's tabs together, on a real page's history
vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  inApp: true,
}));

const BOARD = '/projects/fixture/kanban';

describe('what a task’s and a document’s click opens, by layout (ATM-809)', () => {
  beforeEach(() => {
    sessionStorage.clear();
    loadIntoDashboard(standard);
    dashboard.route = { page: 'project', id: 'fixture' };
    dashboard.projectId = 'fixture';
    dashboard.peeking = false;
    history.replaceState(null, '', BOARD);
    appTabs.start(BOARD);
  });
  afterEach(() => {
    dashboard.layoutChoice = 'project';
    dashboard.detailOpen = false;
    dashboard.docRef = null;
  });

  it('tab-focused, a card opens the task’s page in the tab, and its link names that page; no panel over the board', () => {
    dashboard.layoutChoice = 'tab';
    const task = dashboard.findTask('T-001') as Task;
    expect(dashboard.taskAddress(task)).toBe('/projects/fixture/tasks/T-001');
    dashboard.showDetail('T-001');
    expect(currentAddress()).toBe('/projects/fixture/tasks/T-001');
    expect(dashboard.detailOpen).toBe(false);
  });

  it('tab-focused, a document opens its page in the tab; no viewer over the page', () => {
    dashboard.layoutChoice = 'tab';
    dashboard.openDocument({ path: 'docs/plan.md' });
    expect(currentAddress()).toBe('/projects/fixture/documents/docs/plan.md');
    expect(dashboard.docRef).toBeNull();
  });

  it('project-focused, the details and the viewer over the page, as on the web', () => {
    const task = dashboard.findTask('T-001') as Task;
    expect(dashboard.taskAddress(task)).toMatch(/\?task=T-001$/);
    dashboard.showDetail('T-001');
    expect(currentAddress()).toMatch(/^\/projects\/fixture\/kanban\?task=T-001$/);
    expect(dashboard.detailOpen).toBe(true);
    dashboard.openDocument({ path: 'docs/plan.md' });
    expect(dashboard.docRef).toEqual({ path: 'docs/plan.md' });
  });

  it('tab-focused, a task opened from All projects (peeking) still opens over the page', () => {
    dashboard.layoutChoice = 'tab';
    dashboard.route = { page: 'overview' };
    dashboard.showDetail('T-001');
    expect(currentAddress()).toBe(BOARD);
    expect(dashboard.detailOpen).toBe(true);
  });
});
