import { render } from '@testing-library/svelte';
import { createRawSnippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { appTabs } from '../../src/lib/app-tabs.svelte';
import { defaultCustomization, withFeature } from '../../src/lib/customization';
import { customization } from '../../src/lib/customization.svelte';
import { DEFAULT_CHOICE } from '../../src/lib/needs-you-choice';
import { queueWalk } from '../../src/lib/shell/zoom/queue.svelte';
import { switcherPlacement } from '../../src/lib/shell/zoom/switcher.svelte';
import Toolbar from '../../src/lib/shell/zoom/Toolbar.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';
import { summary } from './summary.helpers';

const settings = createRawSnippet(() => ({ render: () => '<button id="settings-btn">⋯</button>' }));

function waitingTasks(keys: string[]) {
  return { ...summary(), needs_you_tasks: keys.map((key) => ({ id: key, key, name: key, reason: 'blocked' })) };
}

describe('the toolbar under the tabs (ATM-1449)', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
    appTabs.start('/projects/fixture/kanban');
    dashboard.layout = 'tab';
    customization.value = withFeature(
      withFeature(defaultCustomization(), 'zoom_shell', true),
      'project_switcher',
      true,
    );
    dashboard.address = '/projects/fixture/kanban';
    dashboard.needsYouChoice = DEFAULT_CHOICE;
  });
  afterEach(() => {
    queueWalk.leave();
    switcherPlacement.set({ dock: 'bottom', x: 0.5 });
    customization.value = defaultCustomization();
    dashboard.address = '/';
  });

  it('holds Back and Forward, the crumbs, what needs you, the docked switcher and the ⋯, in that order', () => {
    dashboard.projects = [
      { id: 'a', name: 'A', path: '/a', missing: false, summary: waitingTasks(['A-1']) },
      { id: 'b', name: 'B', path: '/b', missing: false, summary: waitingTasks([]) },
    ] as unknown as typeof dashboard.projects;
    dashboard.workspace = 'default';
    dashboard.address = '/projects/a/kanban';
    switcherPlacement.set({ dock: 'bar' });
    const { container } = render(Toolbar, { end: settings });
    const row = container.querySelector('#toolbar')!;
    const parts = ['#app-back', '#app-forward', '#crumb-bar', '#queue-start', '#project-switcher', '#settings-btn'];
    expect([...row.querySelectorAll(parts.join())].map((el) => `#${el.id}`)).toEqual(parts);
    expect(row.querySelector('#crumb-bar')).toHaveTextContent('Kanban');
  });

  it('with nothing handed over, no ⋯ and nothing waiting: only the arrows and the crumbs', () => {
    dashboard.projects = [];
    const { container } = render(Toolbar);
    const row = container.querySelector('#toolbar')!;
    expect(row.querySelector('#app-back')).not.toBeNull();
    expect(row.querySelector('#crumb-bar')).not.toBeNull();
    expect(row.querySelector('#queue-start')).toBeNull();
    expect(row.querySelector('#project-switcher')).toBeNull();
    expect(row.querySelector('#settings-btn')).toBeNull();
  });
});
