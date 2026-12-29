import { fireEvent, render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { appTabs } from '../../src/lib/app-tabs.svelte';
import { learnDocuments } from '../../src/lib/known-documents.svelte';
import CrumbPins from '../../src/lib/shell/zoom/CrumbPins.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

const navigate = vi.hoisted(() => vi.fn());
vi.mock('../../src/lib/navigation', async (actual) => ({ ...(await actual()), navigate }));

const pins = (container: HTMLElement) =>
  [...container.querySelectorAll<HTMLElement>('#crumb-pins .crumb-pin[data-address]')].map((p) => [
    p.dataset.address,
    p.textContent?.trim(),
  ]);

describe('CrumbPins (ATM-1416)', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
    navigate.mockClear();
    appTabs.start('/projects/fixture/kanban', { addresses: ['/projects/fixture/kanban'], active: 0 }, {});
  });
  afterEach(() => {
    dashboard.address = '/';
  });

  it('Pin on an item’s page pins it, at its own address; a page that is no item has no Pin', async () => {
    dashboard.address = '/projects/fixture/kanban';
    const { container } = render(CrumbPins);
    expect(container.querySelector('#crumb-pin-add')).toBeNull();
    dashboard.address = '/projects/fixture/reviews/CR-2/diffs?round=2';
    await tick();
    await fireEvent.click(container.querySelector('#crumb-pin-add')!);
    expect(pins(container)).toEqual([['/projects/fixture/reviews/CR-2', 'CR-2']]);
    expect(container.querySelector('#crumb-pin-add')).toBeNull();
    expect(container.querySelector('#crumb-pins [aria-current="page"]')).toHaveAttribute(
      'data-address',
      '/projects/fixture/reviews/CR-2',
    );
  });

  it('each pin named for its item, a document by its title; a click goes to it from anywhere', async () => {
    appTabs.pin('/projects/fixture/tasks/T-001');
    appTabs.pin('/projects/fixture/documents/docs/plan.md');
    learnDocuments('fixture', [{ path: 'docs/plan.md', title: 'The plan' }]);
    dashboard.address = '/board';
    const { container } = render(CrumbPins);
    expect(pins(container)).toEqual([
      ['/projects/fixture/tasks/T-001', 'T-001'],
      ['/projects/fixture/documents/docs/plan.md', 'The plan'],
    ]);
    await fireEvent.click(container.querySelector('#crumb-pins [data-address="/projects/fixture/tasks/T-001"]')!);
    expect(navigate).toHaveBeenCalledWith('/projects/fixture/tasks/T-001');
  });

  it('a pinned tab of a project or a view is no pin here', () => {
    appTabs.place(appTabs.tabs[0].id, true);
    const { container } = render(CrumbPins);
    expect(pins(container)).toEqual([]);
  });
});
