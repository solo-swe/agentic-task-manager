import { describe, expect, it } from 'vitest';
import type { Place } from '../../src/lib/address';
import { footerCountsAt } from '../../src/lib/shell/footer-counts';

const project = { kind: 'project', id: 'p1' } as const;
const all = { kind: 'all' } as const;

describe('footerCountsAt', () => {
  it.each<[string, Place, ReturnType<typeof footerCountsAt>]>([
    ['a project’s Kanban', { level: 'view', workspace: 'default', scope: project, view: 'kanban' }, 'tasks'],
    ['a project’s List', { level: 'view', workspace: 'default', scope: project, view: 'list' }, 'tasks'],
    ['a project’s Graph', { level: 'view', workspace: 'default', scope: project, view: 'graph' }, 'tasks'],
    ['a project’s Inbox', { level: 'view', workspace: 'default', scope: project, view: 'inbox' }, 'tasks'],
    ['a project’s Code Reviews', { level: 'view', workspace: 'default', scope: project, view: 'reviews' }, null],
    ['a project’s Documents', { level: 'view', workspace: 'default', scope: project, view: 'documents' }, null],
    ['a project’s Progress', { level: 'view', workspace: 'default', scope: project, view: 'progress' }, null],
    ['a project’s Agents', { level: 'view', workspace: 'default', scope: project, view: 'agents' }, null],
    ['a project’s Timeline', { level: 'view', workspace: 'default', scope: project, view: 'timeline' }, null],
    ['All projects’ Board', { level: 'view', workspace: 'default', scope: all, view: 'board' }, 'projects'],
    ['All projects’ List', { level: 'view', workspace: 'default', scope: all, view: 'list' }, 'projects'],
    ['All projects’ Overview', { level: 'view', workspace: 'default', scope: all, view: 'projects' }, null],
    ['All projects’ Code Reviews', { level: 'view', workspace: 'default', scope: all, view: 'reviews' }, null],
    ['a project’s level', { level: 'project', workspace: 'default', scope: project }, null],
    ['All projects’ level', { level: 'project', workspace: 'default', scope: all }, null],
    ['the Workspaces level', { level: 'workspaces' }, null],
    ['a workspace’s page', { level: 'workspace', workspace: 'default' }, null],
    [
      'a task’s page',
      { level: 'item', workspace: 'default', project: 'p1', item: { kind: 'task', key: 'ATM-1' } },
      null,
    ],
    [
      'a review’s page',
      { level: 'item', workspace: 'default', project: 'p1', item: { kind: 'review', id: 'CR-1' } },
      null,
    ],
    [
      'a document’s page',
      { level: 'item', workspace: 'default', project: 'p1', item: { kind: 'document', path: 'a.md' } },
      null,
    ],
    ['Settings', { level: 'page', page: 'settings' }, null],
  ])('%s should count %j', (_, place, counted) => {
    expect(footerCountsAt(place)).toBe(counted);
  });
});
