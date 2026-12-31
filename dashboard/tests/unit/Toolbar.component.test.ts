import { render } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { appTabs } from '../../src/lib/app-tabs.svelte';
import { defaultCustomization, withFeature } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import { DEFAULT_CHOICE } from '../../src/lib/needs-you-choice';
import { queueWalk } from '../../src/lib/shell/zoom/queue.svelte';
import Toolbar from '../../src/lib/shell/zoom/Toolbar.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';
import { summary } from './summary.helpers';

const settings = createRawSnippet(() => ({ render: () => '<button id="settings-btn">⋯</button>' }));

function waitingTasks(keys: string[]) {
  return { ...summary(), needs_you_tasks: keys.map((key) => ({ id: key, key, name: key, reason: 'blocked' })) };
}

const order = (row: Element, selectors: string[]) =>
  selectors.map((s) => [...row.querySelectorAll('*')].indexOf(row.querySelector(s)!));

describe('the toolbar under the tabs (ATM-1449)', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
    appTabs.start('/projects/fixture/kanban');
    dashboard.layout = 'tab';
    customization.value = withFeature(defaultCustomization(), 'zoom_shell', true);
    dashboard.address = '/projects/fixture/kanban';
    dashboard.needsYouChoice = DEFAULT_CHOICE;
  });
  afterEach(() => {
    queueWalk.leave();
    customization.value = defaultCustomization();
    dashboard.address = '/';
  });

  it('holds Back and Forward, the crumbs, what needs you and the ⋯, in that order', () => {
    dashboard.projects = [
      { id: 'a', name: 'A', path: '/a', missing: false, summary: waitingTasks(['A-1']) },
    ] as unknown as typeof dashboard.projects;
    const { container } = render(Toolbar, { end: settings });
    const row = container.querySelector('#app-subtitlebar')!;
    const parts = ['#app-back', '#app-forward', '#crumb-bar', '#queue-start', '#settings-btn'];
    for (const part of parts) expect(row.querySelector(part), part).not.toBeNull();
    const at = order(row, parts);
    expect(at).toEqual([...at].sort((a, b) => a - b));
    expect(row.querySelector('#crumb-bar')).toHaveTextContent('Kanban');
  });

  it('keeps what is the window’s at its end, off the dragged space', () => {
    const { container } = render(Toolbar, { end: settings });
    const end = container.querySelector('#app-subtitlebar-end')!;
    expect(end.hasAttribute('data-no-drag')).toBe(true);
    expect(end.querySelector('#settings-btn')).not.toBeNull();
  });

  it('with nothing handed over, no ⋯ and nothing waiting: only the arrows and the crumbs', () => {
    dashboard.projects = [];
    const { container } = render(Toolbar);
    const row = container.querySelector('#app-subtitlebar')!;
    expect(row.querySelector('#app-back')).not.toBeNull();
    expect(row.querySelector('#crumb-bar')).not.toBeNull();
    expect(row.querySelector('#queue-start')).toBeNull();
    expect(row.querySelector('#settings-btn')).toBeNull();
  });
});
