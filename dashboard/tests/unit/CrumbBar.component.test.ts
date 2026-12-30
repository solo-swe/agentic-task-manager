import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization, everything, shownProjectTabs } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import { learnDocuments } from '../../src/lib/known-documents.svelte';
import { reviewFiles } from '../../src/lib/reviews/shown-files.svelte';
import CrumbBar from '../../src/lib/shell/zoom/CrumbBar.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';
import { file } from './review-components.helpers';

const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', async (actual) => ({ ...(await actual()), navigate }));

const crumbs = (container: HTMLElement) =>
  [...container.querySelectorAll<HTMLElement>('#crumb-bar .crumb')].map((c) => [
    c.dataset.level,
    c.textContent,
    c.getAttribute('href'),
  ]);

describe('CrumbBar (ATM-1392)', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
    navigate.mockClear();
  });
  afterEach(() => {
    dashboard.address = '/';
  });

  it('the crumbs of the address, each a link to its level but the last, where you are', () => {
    dashboard.address = '/projects/fixture/list';
    const { container } = render(CrumbBar);
    const name = dashboard.nameOf('fixture') ?? 'fixture';
    expect(crumbs(container)).toEqual([
      ['workspace', 'atm', '/projects'],
      ['project', name, '/projects/fixture'],
      ['view', 'Task List', null],
    ]);
    expect(container.querySelector('#crumb-bar [aria-current="page"]')).toHaveTextContent('Task List');
  });

  it('a click on a crumb goes to its level in this tab', async () => {
    dashboard.address = '/projects/fixture/reviews/CR-7';
    const { container } = render(CrumbBar);
    await fireEvent.click(container.querySelector('#crumb-bar a[data-level="view"]')!);
    expect(navigate).toHaveBeenCalledWith('/projects/fixture/reviews');
    expect(container.querySelector('#crumb-bar .crumb.current')).toHaveTextContent('CR-7');
  });

  it('a document’s page (ATM-1410): its file’s name until its title is known, then its title', async () => {
    dashboard.address = '/projects/fixture/documents/docs/crumb-test.md';
    const { container } = render(CrumbBar);
    expect(container.querySelector('#crumb-bar .crumb.current')).toHaveTextContent('crumb-test.md');
    learnDocuments('fixture', [{ path: 'docs/crumb-test.md', title: 'The crumb design' }]);
    await tick();
    expect(container.querySelector('#crumb-bar .crumb.current')).toHaveTextContent('The crumb design');
    learnDocuments('elsewhere', [{ path: 'docs/other.md', title: 'Another project’s' }]);
    dashboard.address = '/projects/fixture/documents/docs/other.md';
    await tick();
    expect(container.querySelector('#crumb-bar .crumb.current')).toHaveTextContent('other.md');
  });

  describe('the atm mark’s menu (ATM-1411): what a first user, who sees no workspace, adds from', () => {
    const openMarkMenu = async (container: HTMLElement) => {
      await fireEvent.keyDown(container.querySelector('#crumb-mark-more')!, { key: 'Enter' });
      return waitFor(() => document.querySelector<HTMLElement>('#crumb-mark-menu')!);
    };

    it.each([
      ['add-project', '/projects?add'],
      ['new-workspace', '/workspaces?draft'],
    ])('beside the mark at every level: %s', async (action, address) => {
      dashboard.address = '/projects/fixture/kanban';
      const { container } = render(CrumbBar);
      const menu = await openMarkMenu(container);
      expect([...menu.querySelectorAll<HTMLElement>('.crumb-sibling')].map((r) => r.dataset.action)).toEqual([
        'add-project',
        'new-workspace',
        'settings',
      ]);
      await fireEvent.click(menu.querySelector(`[data-action="${action}"]`)!);
      expect(navigate).toHaveBeenCalledWith(address);
    });

    it('Settings opens the settings', async () => {
      const settings = vi.spyOn(dashboard, 'openSettings').mockImplementation(() => {});
      dashboard.address = '/projects';
      const { container } = render(CrumbBar);
      const menu = await openMarkMenu(container);
      await fireEvent.click(menu.querySelector('[data-action="settings"]')!);
      expect(settings).toHaveBeenCalled();
      settings.mockRestore();
    });
  });

  describe('the view crumb’s siblings (ATM-1419)', () => {
    afterEach(() => {
      customization.value = defaultCustomization();
    });

    const openMenu = async (container: HTMLElement) => {
      await fireEvent.keyDown(container.querySelector('#crumb-siblings')!, { key: 'Enter' });
      return waitFor(() => document.querySelector<HTMLElement>('#crumb-siblings-menu')!);
    };

    it('a chevron beside the view’s crumb lists the project’s shown views, the current one marked', async () => {
      customization.value = everything();
      dashboard.address = '/projects/fixture/list';
      const { container } = render(CrumbBar);
      const menu = await openMenu(container);
      const rows = [...menu.querySelectorAll<HTMLElement>('.crumb-sibling')];
      expect(rows.map((r) => r.dataset.view)).toEqual(shownProjectTabs(customization.value));
      expect(rows.filter((r) => r.classList.contains('current')).map((r) => r.dataset.view)).toEqual(['list']);
    });

    it('choosing one opens it; on an item’s page, the item’s view is the current one', async () => {
      customization.value = everything();
      dashboard.address = '/projects/fixture/reviews/CR-7';
      const { container } = render(CrumbBar);
      const menu = await openMenu(container);
      expect(menu.querySelector('.crumb-sibling.current')).toHaveAttribute('data-view', 'reviews');
      await fireEvent.click(menu.querySelector('.crumb-sibling[data-view="graph"]')!);
      expect(navigate).toHaveBeenCalledWith('/projects/fixture/graph');
    });

    it('no chevron with one view shown, nor above the view level', () => {
      dashboard.address = '/projects/fixture/kanban';
      const { container } = render(CrumbBar);
      expect(container.querySelector('#crumb-siblings')).toBeNull();
      customization.value = everything();
      dashboard.address = '/projects/fixture';
      const other = render(CrumbBar);
      expect(other.container.querySelector('#crumb-siblings')).toBeNull();
    });
  });

  describe('a review’s file in view (ATM-1422)', () => {
    const show = vi.fn();
    const files = [file('src/lib/store.rs'), file('src/main.rs'), file('README.md')];
    beforeEach(() => {
      show.mockClear();
      dashboard.address = '/projects/fixture/reviews/CR-7';
    });
    const held = (review: string, shown: typeof files, atFile: string | null) =>
      reviewFiles.hold(review, { files: shown, atFile, show });
    afterEach(() => ['CR-7', 'CR-8'].forEach((r) => reviewFiles.release(r)));

    it('a crumb after the review’s, its file’s name; a click unfolds the tree, a file chosen shown on the page', async () => {
      held('CR-7', files, 'src/main.rs');
      const { container } = render(CrumbBar);
      const fileCrumb = container.querySelector<HTMLElement>('#crumb-file')!;
      expect(fileCrumb).toHaveTextContent('main.rs');
      expect(container.querySelector('#crumb-bar .crumb.current')).toHaveTextContent('CR-7');
      await fireEvent.keyDown(fileCrumb, { key: 'Enter' });
      const menu = await waitFor(() => document.querySelector<HTMLElement>('#crumb-files-menu')!);
      expect(
        [...menu.querySelectorAll<HTMLElement>('.crumb-tree-folder, .crumb-tree-file')].map((r) => [
          r.textContent?.trim(),
          r.style.getPropertyValue('--depth'),
        ]),
      ).toEqual([
        ['src', '0'],
        ['lib', '1'],
        ['store.rs', '2'],
        ['main.rs', '1'],
        ['README.md', '0'],
      ]);
      expect(menu.querySelector('.crumb-tree-file.current')).toHaveAttribute('data-file', 'src/main.rs');
      await fireEvent.click(menu.querySelector('.crumb-tree-file[data-file="README.md"]')!);
      expect(show).toHaveBeenCalledWith('README.md');
    });

    it('before a file is in view, how many files; as the page scrolls, the file it is at', async () => {
      held('CR-7', files, null);
      const { container } = render(CrumbBar);
      expect(container.querySelector('#crumb-file')).toHaveTextContent('3 files');
      held('CR-7', files, 'src/lib/store.rs');
      await tick();
      expect(container.querySelector('#crumb-file')).toHaveTextContent('store.rs');
    });

    it.each([
      ['only another review’s files', () => held('CR-8', files, 'README.md')],
      ['a review of no files', () => held('CR-7', [], null)],
      ['the page left', () => (held('CR-7', files, null), reviewFiles.release('CR-7'))],
      ['a task’s page', () => (held('CR-7', files, null), (dashboard.address = '/projects/fixture/tasks/T-001'))],
    ])('no file crumb with %s', (_, arrange) => {
      arrange();
      const { container } = render(CrumbBar);
      expect(container.querySelector('#crumb-file')).toBeNull();
    });
  });

  it('the landing page showing the one project: its crumbs, as its own address would have them', () => {
    dashboard.address = '/';
    dashboard.route = { page: 'project', id: 'fixture' };
    const { container } = render(CrumbBar);
    expect(crumbs(container).map(([level]) => level)).toEqual(['workspace', 'project', 'view']);
  });
});
