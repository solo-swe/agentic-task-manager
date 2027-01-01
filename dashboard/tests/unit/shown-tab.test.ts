import { beforeEach, describe, expect, it, vi } from 'vitest';

const app = vi.hoisted(() => ({ inApp: false, active: '' }));
vi.mock('../../src/lib/api/http', () => ({
  get inApp() {
    return app.inApp;
  },
}));
vi.mock('../../src/lib/app-tabs.svelte', () => ({
  appTabs: {
    get active() {
      return app.active;
    },
  },
}));

const { shownTab } = await import('../../src/lib/shown-tab');
const { THE_BROWSER_PAGE } = await import('../../src/lib/tab-parked');

describe('the tab a page is shown on', () => {
  beforeEach(() => {
    app.inApp = false;
    app.active = '';
  });

  it('in the app should be its active tab', () => {
    app.inApp = true;
    app.active = 'tab-3';
    expect(shownTab()).toBe('tab-3');
  });

  it('in the app before a tab is active, or in a browser, should be the browser’s page', () => {
    app.inApp = true;
    expect(shownTab()).toBe(THE_BROWSER_PAGE);
    app.inApp = false;
    app.active = 'tab-3';
    expect(shownTab()).toBe(THE_BROWSER_PAGE);
  });
});
