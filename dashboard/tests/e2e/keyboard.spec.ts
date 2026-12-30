import type { Page } from '@playwright/test';
import { ALL_FEATURES, EVERYTHING, expect, projectDocument, test, type TasksServer } from './helpers';
import { ReviewFake } from './review-fake';

const ZOOM = {
  ...EVERYTHING,
  features: ALL_FEATURES.map((f) => (f.feature === 'zoom_shell' ? { ...f, on: true } : f)),
};

const STOPS = 40;

async function inTheApp(tasksServer: TasksServer) {
  await tasksServer.asApp();
  await tasksServer.customize(ZOOM);
  tasksServer.use('standard');
  tasksServer.addProject('second', 'minimal', 'Second Project');
  tasksServer.setDocument(projectDocument('docs/design.md', '# The design\n\nOne [part](docs/other.md).\n'));
}

type Stop = { at: number; what: string; visible: boolean; ring: boolean };

async function walk(page: Page): Promise<Stop[]> {
  await page.locator('body').click({ position: { x: 1, y: 1 } });
  const stops: Stop[] = [];
  for (let i = 0; i < STOPS; i++) {
    await page.keyboard.press('Tab');
    stops.push(
      await page.evaluate(() => {
        const w = window as unknown as { seen?: WeakMap<Element, number>; count?: number };
        w.seen ??= new WeakMap();
        const el = document.activeElement as HTMLElement | null;
        if (!el || el === document.body) return { at: 0, what: 'body', visible: true, ring: true };
        if (!w.seen.has(el)) w.seen.set(el, (w.count = (w.count ?? 0) + 1));
        const track = el.nextElementSibling?.classList.contains('toggle-track') ? el.nextElementSibling : null;
        const shown = track ?? el;
        const r = shown.getBoundingClientRect();
        const visible =
          r.width > 0 && r.height > 0 && r.bottom > 0 && r.right > 0 && r.top < innerHeight && r.left < innerWidth;
        const probe = document.createElement('span');
        probe.style.color = 'var(--accent)';
        document.body.append(probe);
        const accent = getComputedStyle(probe).color;
        probe.remove();
        const drawn = (e: Element | null) => {
          if (!e) return false;
          const s = getComputedStyle(e);
          return (
            (s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) > 0) ||
            s.boxShadow !== 'none' ||
            s.borderTopColor === accent
          );
        };
        const ring = [el, track, el.parentElement, el.closest('.task-card, .kanban-card')].some(drawn);
        const name = el.getAttribute('aria-label') ?? el.textContent?.trim().slice(0, 30) ?? '';
        return {
          at: w.seen.get(el)!,
          what: `${el.tagName.toLowerCase()}${el.id ? '#' + el.id : ''} ${name}`,
          visible,
          ring,
        };
      }),
    );
  }
  return stops;
}

const SCREENS = (id: string) => [
  ['Workspaces', '/workspaces'],
  ['a workspace', '/projects'],
  ['a project', `/projects/${id}`],
  ['Kanban', `/projects/${id}/kanban`],
  ['Task List', `/projects/${id}/list`],
  ['Dependencies', `/projects/${id}/graph`],
  ['Code Reviews', `/projects/${id}/reviews`],
  ['Documents', `/projects/${id}/documents`],
  ['a document', `/projects/${id}/documents/docs/design.md`],
  ['Inbox', `/projects/${id}/inbox`],
  ['a task', `/projects/${id}/tasks/T-001`],
  ['Settings', '/settings'],
];

async function escapeReturns(page: Page, opener: string, opened: string) {
  await page.locator(opener).focus();
  await page.keyboard.press('Enter');
  await expect(page.locator(opened)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator(opened)).toBeHidden();
  await expect(page.locator(opener)).toBeFocused();
}

test.describe('dialogs and menus by keys (ATM-1433): Escape closes them, focus back where it was', () => {
  test('the shell’s menus: all tabs, the atm mark’s', async ({ page, tasksServer }) => {
    await inTheApp(tasksServer);
    await page.goto('/projects');
    await escapeReturns(page, '#tab-strip-all', '#tab-strip-all-menu');
    await escapeReturns(page, '#crumb-mark-more', '#crumb-mark-menu');
  });

  test('a review’s: its MORE popup, Submit’s form', async ({ page, tasksServer }) => {
    await tasksServer.customize(ZOOM);
    const review = new ReviewFake(page, tasksServer);
    await review.open('', { realClock: true });
    await escapeReturns(page, '#review-about-open', '#review-about-panel');
    await escapeReturns(page, '#review-submit', 'section.review-submit');
  });
});

test.describe('every screen by keys alone (ATM-1433)', () => {
  for (const [name, at] of SCREENS('fixture')) {
    test(`${name}: Tab moves on every press, each stop on screen with its focus ring`, async ({
      page,
      tasksServer,
    }) => {
      await inTheApp(tasksServer);
      await page.goto(at.replace('fixture', tasksServer.projectId));
      await page.waitForLoadState('networkidle');
      const stops = await walk(page);
      const stuck = stops.filter((s, i) => i > 0 && s.at !== 0 && s.at === stops[i - 1].at);
      const hidden = stops.filter((s) => !s.visible).map((s) => s.what);
      const ringless = stops.filter((s) => s.visible && !s.ring).map((s) => s.what);
      expect({
        stuck: stuck.map((s) => s.what),
        hidden: [...new Set(hidden)],
        ringless: [...new Set(ringless)],
      }).toEqual({ stuck: [], hidden: [], ringless: [] });
    });
  }
});
