import { beforeEach, describe, expect, it, vi } from 'vitest';
import { makeActive } from '../../src/lib/workspaces/active';

// Making a workspace the window's (lib/workspaces/active.ts, ATM-844). Whether the page is in the app, the app's tabs,
// navigation and the dashboard's switch of workspace are other modules': faked, recording what they were asked
const fakes = vi.hoisted(() => ({ inApp: false, perWorkspace: false, did: [] as string[] }));
vi.mock('../../src/lib/api/http', () => ({
  get inApp() {
    return fakes.inApp;
  },
}));
vi.mock('../../src/lib/app-tabs.svelte', () => ({
  appTabs: {
    get perWorkspace() {
      return fakes.perWorkspace;
    },
  },
}));
vi.mock('../../src/lib/navigation', () => ({
  navigate: (address: string) => void fakes.did.push(`navigate ${address}`),
}));
vi.mock('../../src/lib/state.svelte', () => ({
  dashboard: { openWorkspace: (id: string) => void fakes.did.push(`openWorkspace ${id}`) },
}));

beforeEach(() => {
  fakes.inApp = false;
  fakes.perWorkspace = false;
  fakes.did = [];
});

describe('makeActive', () => {
  it('in the app with tabs per workspace: the dashboard switches to its tabs', () => {
    fakes.inApp = true;
    fakes.perWorkspace = true;
    makeActive('work');
    expect(fakes.did).toEqual(['openWorkspace work']);
  });

  it.each([
    ['in the browser', false, true],
    ['in the app, one set of tabs', true, false],
  ])('%s: the Workspaces screen stays, in that workspace', (_, inApp, perWorkspace) => {
    fakes.inApp = inApp;
    fakes.perWorkspace = perWorkspace;
    makeActive('work');
    expect(fakes.did).toEqual(['navigate /w/work/workspaces?w=work']);
  });
});
