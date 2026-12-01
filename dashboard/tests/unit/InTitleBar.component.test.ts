import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { render } from '@testing-library/svelte';
import { createRawSnippet, flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { resetAppShell } from '../../src/lib/api/shell';
import { appTabs } from '../../src/lib/app-tabs.svelte';
import AppTitleBar from '../../src/lib/shell/AppTitleBar.svelte';
import InTitleBar from '../../src/lib/shell/InTitleBar.svelte';
import { titleBar } from '../../src/lib/shell/title-bar.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

// A page's bar in the app's title bar (ATM-830, shell/title-bar.svelte.ts): tab-focused, InTitleBar hands its content
// to AppTitleBar; elsewhere it stays where it is. The app's, so `inApp`
vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  inApp: true,
}));

const part = (id: string, text: string) =>
  createRawSnippet(() => ({ render: () => `<span id="${id}">${text}</span>` }));

describe('InTitleBar (ATM-830)', () => {
  beforeEach(() => {
    resetAppShell();
    mockIPC((command) => (command === 'shell' ? { system_menu_bar: true, system_window_buttons: true } : null));
    loadIntoDashboard(standard);
    appTabs.start('/projects/fixture/kanban');
    dashboard.layoutChoice = 'tab';
  });
  afterEach(() => {
    clearMocks();
    dashboard.layoutChoice = 'project';
  });

  it('tab-focused: its content in the title bar, after the tab’s title, in the order given; gone with the page', () => {
    const bar = render(AppTitleBar, { title: 'Standard Project' });
    const first = render(InTitleBar, { children: part('first-part', 'Board · List') });
    const second = render(InTitleBar, { children: part('second-part', 'Search') });
    flushSync();
    // Not where the page is…
    expect(first.container.querySelector('#first-part')).toBeNull();
    // …but in the bar, beside the tab's title
    const page = bar.container.querySelector('#app-titlebar-page')!;
    expect([...page.querySelectorAll('span[id]')].map((s) => s.id)).toEqual(['first-part', 'second-part']);
    expect(bar.container.querySelector('#dashboard-title')).toHaveTextContent('fixture - Tasks');
    first.unmount();
    flushSync();
    expect(page.querySelector('#first-part')).toBeNull();
    // The rest of the bar untouched: the other part, the title
    expect(page.querySelector('#second-part')).toHaveTextContent('Search');
    expect(bar.container.querySelector('#dashboard-title')).not.toBeNull();
    second.unmount();
    flushSync();
    expect(titleBar.parts).toHaveLength(0);
  });

  it('a title bar drawn anew takes in the parts already there', () => {
    const old = render(AppTitleBar, { title: 'Standard Project' });
    const sub = render(InTitleBar, { children: part('kept-part', 'Board · List') });
    flushSync();
    old.unmount();
    const bar = render(AppTitleBar, { title: 'All projects' });
    flushSync();
    expect(bar.container.querySelector('#app-titlebar-page #kept-part')).toHaveTextContent('Board · List');
    sub.unmount();
    flushSync();
    expect(bar.container.querySelector('#kept-part')).toBeNull();
  });

  it('a page’s own title and actions take the title’s place', () => {
    const bar = render(AppTitleBar, { title: 'Standard Project' });
    const review = render(InTitleBar, { children: part('review-title-part', 'CR-7 A review'), replacesTitle: true });
    flushSync();
    expect(bar.container.querySelector('#app-titlebar-title')).toBeNull();
    expect(bar.container.querySelector('#review-title-part')).toHaveTextContent('CR-7 A review');
    review.unmount();
    flushSync();
    expect(bar.container.querySelector('#app-titlebar-title')).not.toBeNull();
  });

  it('project-focused: in place, nothing handed to the title bar', () => {
    dashboard.layoutChoice = 'project';
    const { container } = render(InTitleBar, { children: part('in-place', 'Board · List') });
    flushSync();
    expect(container.querySelector('#in-place')).toHaveTextContent('Board · List');
    expect(titleBar.parts).toHaveLength(0);
  });

  it('the tab’s search, summary and pills on the bar’s line, the summary as the subtitle', () => {
    const { container } = render(AppTitleBar, {
      title: 'Standard Project',
      lead: part('lead-part', 'Filters'),
      summary: part('summary-part', '12 tasks'),
      trail: part('trail-part', 'Progress'),
    });
    const page = container.querySelector('#app-titlebar-page')!;
    expect(page.querySelector('.app-titlebar-lead #lead-part')).not.toBeNull();
    expect(page.querySelector('#subtitle #summary-part')).not.toBeNull();
    expect(page.querySelector('#in-tab-trail #trail-part')).not.toBeNull();
  });
});
