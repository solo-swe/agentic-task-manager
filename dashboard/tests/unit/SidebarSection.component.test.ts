import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import SidebarSection from '../../src/lib/settings/SidebarSection.svelte';
import { dashboard } from '../../src/lib/state.svelte';

// Settings ▸ Sidebar (settings/SidebarSection.svelte, ATM-1091): its choices, kept as the dashboard keeps them, and the
// sample sidebar beside them following each at once
/** The sample's Pinned and Open: a project's header as `[name]`, a tab by its title */
const sample = (container: HTMLElement) =>
  [
    ...container.querySelectorAll<HTMLElement>(
      '#sidebar-sample [data-sample-group], #sidebar-sample [data-sample-tab]',
    ),
  ].map((el) => (el.hasAttribute('data-sample-group') ? `[${el.textContent!.trim()}]` : el.textContent!.trim()));
const rowNames = (container: HTMLElement) =>
  [...container.querySelectorAll('#sidebar-sample [data-sample-row] .sample-name')].map((el) => el.textContent!.trim());
const checked = (container: HTMLElement, group: string) =>
  container.querySelector(`#${group} [aria-checked="true"]`)?.textContent?.trim();

describe('SidebarSection', () => {
  beforeEach(() => localStorage.clear());
  afterEach(() => {
    dashboard.setSidebarStripe(true);
    dashboard.setSidebarProjectName('both');
    dashboard.setSidebarTabLayout('titled');
  });

  it('shows the choices made, and a sidebar of two projects whose tabs each say their project', () => {
    const { container } = render(SidebarSection);
    expect(container.querySelector<HTMLInputElement>('#sidebar-stripe-check')!.checked).toBe(true);
    expect(checked(container, 'sidebar-names')).toBe('Both');
    expect(checked(container, 'sidebar-tabs')).toBe('Project in each title');
    expect(rowNames(container)).toEqual(['ATM · Agentic Task Manager', 'WEB · Website']);
    expect(sample(container)).toEqual([
      'ATM - Tasks',
      'WEB - Documents',
      'ATM - Code Reviews',
      'WEB - CR-12',
      'All - Overview',
      'ATM - sidebar-design.md',
    ]);
    expect(container.querySelectorAll('#sidebar-sample [data-sample-tab] .sample-mark')).toHaveLength(5);
  });

  it('the color stripe off: no tab in the sample has it, and it is kept', async () => {
    const { container } = render(SidebarSection);
    await fireEvent.click(container.querySelector('#sidebar-stripe-check')!);
    expect(dashboard.sidebarStripe).toBe(false);
    expect(container.querySelector('#sidebar-sample .sample-mark')).toBeNull();
    expect(JSON.parse(localStorage.getItem('atm-dashboard')!).sidebarStripe).toBe(false);
  });

  it.each([
    ['Key', 'key', 'ATM', 'ATM - Tasks'],
    ['Name', 'name', 'Agentic Task Manager', 'Agentic Task Ma… - Tasks'],
    ['Both', 'both', 'ATM · Agentic Task Manager', 'ATM - Tasks'],
  ])('project names %s: a row %j, a tab %j', async (label, value, rowName, tab) => {
    dashboard.setSidebarProjectName(value === 'both' ? 'key' : 'both');
    const { container } = render(SidebarSection);
    await fireEvent.click(container.querySelector(`#sidebar-names-${value}`)!);
    expect(dashboard.sidebarProjectName).toBe(value);
    expect(checked(container, 'sidebar-names')).toBe(label);
    expect(rowNames(container)[0]).toBe(rowName);
    expect(sample(container)[0]).toBe(tab);
  });

  it('grouped by project: each project’s tabs under its name, titled without it; All Projects’ under Other', async () => {
    const { container } = render(SidebarSection);
    await fireEvent.click(container.querySelector('#sidebar-tabs-grouped')!);
    expect(dashboard.sidebarTabLayout).toBe('grouped');
    expect(sample(container)).toEqual([
      '[ATM · Agentic Task Manager]',
      'Tasks',
      'Code Reviews',
      '[WEB · Website]',
      'Documents',
      '[WEB · Website]',
      'CR-12',
      '[Other]',
      'All - Overview',
      '[ATM · Agentic Task Manager]',
      'sidebar-design.md',
    ]);
  });
});
