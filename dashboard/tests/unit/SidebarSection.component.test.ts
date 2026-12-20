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
    dashboard.setSidebarTabLayout('pinned', 'titled');
    dashboard.setSidebarTabLayout('open', 'titled');
    dashboard.setSidebarTabSize('minimal');
  });

  it('shows the choices made, and a sidebar of two projects whose tabs each say their project', () => {
    const { container } = render(SidebarSection);
    expect(container.querySelector<HTMLInputElement>('#sidebar-stripe-check')!.checked).toBe(true);
    expect(checked(container, 'sidebar-names')).toBe('Both');
    expect(checked(container, 'sidebar-tabs-pinned')).toBe('Project in each title');
    expect(checked(container, 'sidebar-tabs-open')).toBe('Project in each title');
    expect(rowNames(container)).toEqual(['ATM · Agentic Task Manager', 'WEB · Website']);
    expect(sample(container)).toEqual([
      'ATM - Tasks',
      'WEB - Documents',
      'ATM - Code Reviews',
      'WEB - CR-12',
      'ATM-1110',
      'All - Overview',
      'ATM - sidebar-design.md',
    ]);
    expect(container.querySelectorAll('#sidebar-sample [data-sample-tab] .sample-mark')).toHaveLength(6);
    expect(checked(container, 'sidebar-size')).toBe('Minimal');
    expect(container.querySelector('#sidebar-sample [data-sample-card]')).toBeNull();
  });

  it('tab size card: a review’s, a task’s and a document’s tab show their title, the first two their status, and it is kept', async () => {
    const { container } = render(SidebarSection);
    await fireEvent.click(container.querySelector('#sidebar-size-card')!);
    expect(dashboard.sidebarTabSize).toBe('card');
    expect(checked(container, 'sidebar-size')).toBe('Card');
    expect(JSON.parse(localStorage.getItem('atm-dashboard')!).sidebarTabSize).toBe('card');
    const cards = [...container.querySelectorAll<HTMLElement>('#sidebar-sample .sample-tab.card')].map((el) => [
      el.querySelector('.sample-name')!.textContent,
      el.querySelector('[data-sample-card]')!.textContent,
      !!el.querySelector('.sample-status'),
    ]);
    expect(cards).toEqual([
      ['WEB - CR-12', 'The pricing page’s new copy', true],
      ['ATM-1110', 'Settings ▸ Sidebar: minimal or card tabs', true],
      ['ATM - sidebar-design.md', 'Sidebar design', false],
    ]);
    // The pages with no title of their own stay one line
    expect(container.querySelectorAll('#sidebar-sample .sample-tab:not(.card)')).toHaveLength(4);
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

  it('Pinned grouped alone: its tabs under their project, Open’s still titled, and it is kept (ATM-1151)', async () => {
    const { container } = render(SidebarSection);
    await fireEvent.click(container.querySelector('#sidebar-tabs-pinned-grouped')!);
    expect(dashboard.sidebarTabLayouts).toEqual({ pinned: 'grouped', open: 'titled' });
    expect(checked(container, 'sidebar-tabs-pinned')).toBe('Grouped by project');
    expect(checked(container, 'sidebar-tabs-open')).toBe('Project in each title');
    expect(JSON.parse(localStorage.getItem('atm-dashboard')!).sidebarTabLayouts).toEqual({
      pinned: 'grouped',
      open: 'titled',
    });
    expect(sample(container)).toEqual([
      '[ATM · Agentic Task Manager]',
      'Tasks',
      'Code Reviews',
      '[WEB · Website]',
      'Documents',
      'WEB - CR-12',
      'ATM-1110',
      'All - Overview',
      'ATM - sidebar-design.md',
    ]);
  });

  it('both grouped by project: each project’s tabs under its name, titled without it; All Projects’ under Other', async () => {
    const { container } = render(SidebarSection);
    await fireEvent.click(container.querySelector('#sidebar-tabs-pinned-grouped')!);
    await fireEvent.click(container.querySelector('#sidebar-tabs-open-grouped')!);
    expect(dashboard.sidebarTabLayouts).toEqual({ pinned: 'grouped', open: 'grouped' });
    expect(sample(container)).toEqual([
      '[ATM · Agentic Task Manager]',
      'Tasks',
      'Code Reviews',
      '[WEB · Website]',
      'Documents',
      '[WEB · Website]',
      'CR-12',
      '[ATM · Agentic Task Manager]',
      'ATM-1110',
      'sidebar-design.md',
      '[Other]',
      'All - Overview',
    ]);
  });
});
