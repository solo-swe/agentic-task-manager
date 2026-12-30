import { fireEvent, render } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const where = vi.hoisted(() => ({ app: false }));
vi.mock('../../src/lib/api/http', async (actual) => ({
  ...(await actual<typeof import('../../src/lib/api/http')>()),
  get inApp() {
    return where.app;
  },
}));

const { DEFAULT_CHOICE } = await import('../../src/lib/needs-you-choice');
const { dashboard } = await import('../../src/lib/state.svelte');
const NotificationsSettings = (await import('../../src/lib/settings/NotificationsSettings.svelte')).default;

const checked = (container: HTMLElement, id: string) => container.querySelector<HTMLInputElement>(`#${id}`)!.checked;
const switches = (container: HTMLElement, group: string) =>
  [...container.querySelectorAll(`[aria-labelledby=${group}] label`)].map((l) => l.textContent!.trim());

beforeEach(() => {
  where.app = false;
  dashboard.setNeedsYouChoice(DEFAULT_CHOICE);
  dashboard.setNeedsYouTitle(true);
  dashboard.setNeedsYouTab(true);
  dashboard.setNeedsYouBadge(true);
  dashboard.setNeedsYouNotify(true);
});

describe('Settings ▸ General ▸ Notifications (ATM-1094)', () => {
  it('the four kinds, each on until turned off, and its switch changes the choice', async () => {
    const { container } = render(NotificationsSettings);
    expect(switches(container, 'notify-what-title')).toEqual([
      'Tasks in review',
      'Code reviews needing your input',
      'Blocked tasks',
      'Tasks to be done with you',
    ]);
    for (const kind of ['review', 'code_reviews', 'blocked', 'together'] as const) {
      expect(checked(container, `notify-kind-${kind}`)).toBe(true);
      await fireEvent.click(container.querySelector(`#notify-kind-${kind}`)!);
      expect(dashboard.needsYouChoice[kind]).toBe(false);
      expect(checked(container, `notify-kind-${kind}`)).toBe(false);
    }
  });

  it('the scope: the active sprint until all sprints are chosen (ATM-1411), one checked at a time', async () => {
    const { container } = render(NotificationsSettings);
    const scope = (id: string) => container.querySelector(`#notify-scope-${id}`)!;
    expect([scope('all'), scope('active')].map((b) => b.getAttribute('aria-checked'))).toEqual(['false', 'true']);
    await fireEvent.click(scope('all'));
    expect(dashboard.needsYouChoice.active_sprint_only).toBe(false);
    expect([scope('all'), scope('active')].map((b) => b.getAttribute('aria-checked'))).toEqual(['true', 'false']);
    await fireEvent.click(scope('active'));
    expect(dashboard.needsYouChoice.active_sprint_only).toBe(true);
  });

  it('in the browser, the title bar and a project’s tab; the icon and the notification are the app’s', async () => {
    const { container } = render(NotificationsSettings);
    expect(switches(container, 'notify-where-title')).toEqual([
      'The count on the title bar',
      'The count on a project’s tab',
    ]);
    expect(container.querySelector('#notifications-app-only')).toHaveTextContent('The atm app can also show');
    await fireEvent.click(container.querySelector('#needs-you-title-check')!);
    await fireEvent.click(container.querySelector('#needs-you-tab-check')!);
    expect([dashboard.needsYouTitle, dashboard.needsYouTab]).toEqual([false, false]);
  });

  it('in the app, the four places, each its own switch', async () => {
    where.app = true;
    const { container } = render(NotificationsSettings);
    expect(switches(container, 'notify-where-title')).toEqual([
      'The count on the app’s icon',
      'The count on the title bar',
      'The count on a project’s tab',
      'A notification',
    ]);
    expect(container.querySelector('#notifications-app-only')).toBeNull();
    await fireEvent.click(container.querySelector('#needs-you-badge-check')!);
    await fireEvent.click(container.querySelector('#needs-you-notify-check')!);
    expect([dashboard.needsYouBadge, dashboard.needsYouNotify, dashboard.needsYouTitle]).toEqual([false, false, true]);
  });
});
