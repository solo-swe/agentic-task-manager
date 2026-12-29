import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import CrumbBar from '../../src/lib/shell/zoom/CrumbBar.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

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

  it('the landing page showing the one project: its crumbs, as its own address would have them', () => {
    dashboard.address = '/';
    dashboard.route = { page: 'project', id: 'fixture' };
    const { container } = render(CrumbBar);
    expect(crumbs(container).map(([level]) => level)).toEqual(['workspace', 'project', 'view']);
  });
});
