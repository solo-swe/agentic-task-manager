import type { Page } from '@playwright/test';
import { expect, loadFixture, openDashboard, test } from './helpers';

const overlay = (page: Page) => page.locator('#detail-overlay');
const panel = (page: Page) => page.locator('#detail-panel');
const section = (page: Page, label: string) =>
  panel(page)
    .locator('.detail-section')
    .filter({ has: page.locator('.label', { hasText: new RegExp(`^${label}$`) }) });
async function openFromCard(page: Page, id: string) {
  await page.locator(`.task-card[data-id="${id}"] .task-name`).click();
  await expect(page.locator('#detail-description .compmd')).toHaveAttribute('data-compmd', 'ready');
}

test.describe('detail panel', () => {
  test.beforeEach(async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard', { tab: 'list' });
  });

  test('is closed initially and opens from a card name', async ({ page }) => {
    await expect(overlay(page)).toBeHidden();
    await openFromCard(page, 'T-004');
    await expect(overlay(page)).toHaveClass(/open/);
    await expect(overlay(page)).toBeVisible();
    await expect(panel(page).locator('h3')).toHaveText('T-004 User login');
  });

  test('shows all task fields', async ({ page }) => {
    await openFromCard(page, 'T-004');
    await expect(panel(page).locator('.task-meta > *')).toHaveText(['feature', 'Done', 'Phase 1', 'P2']);
    await expect(section(page, 'Description').locator('.value')).toHaveText('Description of T-004: User login.');
    await expect(section(page, 'Use Cases').locator('.detail-ref')).toHaveText(['UC-001']);
    await expect(section(page, 'Requirements').locator('.detail-ref')).toHaveText(['FR-1.1', 'FR-1.2']);
    await expect(section(page, 'Timestamps')).toContainText('Created: 3/31/2026, 8:00:00 AM');
    await expect(section(page, 'Timestamps')).toContainText('Updated: 4/3/2026, 11:00:00 AM');
    await expect(section(page, 'Files').locator('.detail-files div')).toHaveText(['src/auth/login.ts']);
  });

  test('lists dependencies both ways with their statuses', async ({ page }) => {
    await openFromCard(page, 'T-004');
    const dependsOn = section(page, 'Depends On').locator('.detail-dep-item');
    await expect(dependsOn).toHaveCount(2);
    await expect(dependsOn.first()).toContainText('T-002 Write contributing guide');
    await expect(dependsOn.first().locator('.badge')).toHaveText('Done');
    const requiredBy = section(page, 'Required By').locator('.detail-dep-item');
    await expect(requiredBy).toHaveCount(2);
    await expect(requiredBy.nth(0)).toContainText('T-005 Post editor');
    await expect(requiredBy.nth(0).locator('.badge')).toHaveText('In Progress');
    await expect(requiredBy.nth(1)).toContainText('T-006 Fix session timeout');
  });

  test('dependency entries navigate to that task', async ({ page }) => {
    await openFromCard(page, 'T-004');
    await section(page, 'Required By').locator('.detail-dep-item', { hasText: 'T-005' }).click();
    await expect(panel(page).locator('h3')).toHaveText('T-005 Post editor');
    await section(page, 'Depends On').locator('.detail-dep-item', { hasText: 'T-004' }).click();
    await expect(panel(page).locator('h3')).toHaveText('T-004 User login');
  });

  test('how it ended, duplicates and related tasks, both ways and linked (SR-7.6)', async ({ page, tasksServer }) => {
    const data = loadFixture('standard');
    const set = (id: string, fields: Record<string, unknown>) =>
      Object.assign(
        data.tasks.find((t) => t.id === id)!,
        fields,
      );
    set('T-001', { related: ['T-004'] });
    set('T-009', { status: 'skipped', resolution: 'duplicate', duplicate_of: 'T-004' });
    tasksServer.use(data);
    await page.locator('#reload-btn').click();
    await openFromCard(page, 'T-004');
    await expect(section(page, 'Related').locator('.detail-dep-item')).toContainText(['T-001 Set up repository']);
    await expect(section(page, 'Duplicated By').locator('.detail-dep-item')).toContainText(['T-009']);
    await section(page, 'Duplicated By').locator('.detail-dep-item').click();
    await expect(panel(page).locator('h3')).toHaveText(/^T-009 /);
    await expect(panel(page).locator('#detail-resolution')).toHaveText('duplicate');
    await section(page, 'Duplicate Of').locator('.detail-dep-item').click();
    await expect(panel(page).locator('h3')).toHaveText('T-004 User login');
  });

  test('a task in review links to its code review; the click opens its page, ⌘-click a tab of its own', async ({
    page,
    tasksServer,
  }) => {
    const data = loadFixture('standard');
    Object.assign(
      data.tasks.find((t) => t.id === 'T-004')!,
      {
        status: 'in_review',
        code_reviews: [
          { id: 'u1', ref: 'CR-1' },
          { id: 'u2', ref: 'CR-2' },
        ],
      },
    );
    tasksServer.use(data);
    await page.locator('#reload-btn').click();
    await openFromCard(page, 'T-004');
    const latest = page.locator('#detail-review .review-link.prominent');
    await expect(latest).toHaveAttribute('data-review', 'CR-2');
    await expect(page.locator('#detail-review .review-link:not(.prominent)')).toHaveAttribute('data-review', 'CR-1');
    const reviews = `/projects/${tasksServer.projectId}/reviews`;
    const [tab] = await Promise.all([
      page.context().waitForEvent('page'),
      latest.click({ modifiers: [process.platform === 'darwin' ? 'Meta' : 'Control'] }),
    ]);
    await expect.poll(() => new URL(tab.url()).pathname).toBe(`${reviews}/CR-2`);
    await tab.close();
    await expect(overlay(page)).toHaveClass(/open/);
    await latest.click();
    await expect.poll(() => new URL(page.url()).pathname).toBe(`${reviews}/CR-2`);
    expect(new URL(page.url()).searchParams.get('task')).toBeNull();
  });

  test('placeholders for missing optional fields', async ({ page }) => {
    await openFromCard(page, 'T-009');
    await expect(section(page, 'Use Cases').locator('.detail-refs')).toHaveText('None');
    await expect(section(page, 'Requirements').locator('.detail-refs')).toHaveText('None');
    await expect(section(page, 'Files').locator('.detail-files')).toHaveText('None specified');
    await expect(section(page, 'Timestamps')).toHaveCount(0);
  });

  test('a task with no relations has no dependency sections', async ({ page }) => {
    await openFromCard(page, 'T-010');
    await expect(section(page, 'Depends On')).toHaveCount(0);
    await expect(section(page, 'Required By')).toHaveCount(0);
  });

  test('a short task that fits opens with Info active, not the last group', async ({ page }) => {
    await openFromCard(page, 'T-004');
    await expect(page.locator('#detail-rail .detail-rail-item.active')).toHaveAttribute('data-group', 'info');
    await expect(page.locator('#detail-panel .kanban-more')).toHaveCount(0);
  });

  test('closes with the × button', async ({ page }) => {
    await openFromCard(page, 'T-004');
    await page.locator('#detail-panel .detail-close').click();
    await expect(overlay(page)).toBeHidden();
  });

  test('closes when clicking the backdrop, not the panel', async ({ page }) => {
    await openFromCard(page, 'T-004');
    await panel(page).locator('h3').click();
    await expect(overlay(page)).toBeVisible();
    await overlay(page).click({ position: { x: 5, y: 5 } });
    await expect(overlay(page)).toBeHidden();
  });

  test('closes with Escape', async ({ page }) => {
    await openFromCard(page, 'T-004');
    await page.keyboard.press('Escape');
    await expect(overlay(page)).toBeHidden();
  });

  test('opens from a dependency graph node', async ({ page }) => {
    await page.locator('#tab-graph').click();
    await page.locator('#dep-graph g', { hasText: 'T-007' }).click();
    await expect(overlay(page)).toBeVisible();
    await expect(panel(page).locator('h3')).toHaveText('T-007 Extract auth service');
  });
});

test.describe('a task’s page', () => {
  const taskPage = (page: Page) => page.locator('#task-page');

  test('opens at its address: the task’s header, chips and sections, no ×, no panel over it', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/tasks/T-004`);
    await expect(taskPage(page).locator('h3')).toHaveText('T-004 User login');
    await expect(taskPage(page).locator('.task-meta > *')).toHaveText(['feature', 'Done', 'Phase 1', 'P2']);
    await expect(taskPage(page).locator('#detail-description')).toHaveText('Description of T-004: User login.');
    await expect(taskPage(page).locator('#detail-rail .detail-rail-item').first()).toHaveAttribute(
      'data-group',
      'info',
    );
    await expect(taskPage(page).locator('.detail-close')).toHaveCount(0);
    await expect(overlay(page)).toBeHidden();
    const width = await taskPage(page)
      .locator('.task-page-panel')
      .evaluate((el) => el.getBoundingClientRect().width);
    expect(width).toBeGreaterThan(700);
  });

  test('the panel links to it; Back returns to the page it was opened from', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard', { tab: 'list' });
    await openFromCard(page, 'T-004');
    const link = panel(page).locator('#detail-open-page');
    await expect(link).toHaveAttribute('href', `/projects/${tasksServer.projectId}/tasks/T-004`);
    await link.click();
    await expect(page).toHaveURL(new RegExp(`/projects/${tasksServer.projectId}/tasks/T-004(\\?|$)`));
    await expect(taskPage(page).locator('h3')).toHaveText('T-004 User login');
    await expect(overlay(page)).toBeHidden();
    await page.goBack();
    await expect(taskPage(page)).toHaveCount(0);
    await expect(page.locator('#panel-list')).toBeVisible();
  });

  test('a reference that names no task says so', async ({ page, tasksServer }) => {
    tasksServer.use('standard');
    await page.goto(`/projects/${tasksServer.projectId}/tasks/T-999`);
    await expect(page.locator('#task-page-missing')).toContainText('No task T-999');
  });
});

test.describe('detail panel scroll', () => {
  const long = Array.from({ length: 60 }, (_, i) => `Paragraph ${i + 1} of a long description.`).join('\n\n');
  const task = (id: string, name: string, extra: Record<string, unknown> = {}) => ({
    id,
    name,
    phase: 0,
    type: 'feature',
    description: long,
    status: 'todo',
    ...extra,
  });
  const data = (name = 'Long one') => ({
    meta: { project: 'Scroll' },
    tasks: [task('T-1', name), task('T-2', 'Another long one', { dependencies: ['T-1'] })],
  });
  const body = (page: Page) => page.locator('#detail-body');
  const scrollTop = (page: Page) => body(page).evaluate((el) => el.scrollTop);
  async function openScrolled(page: Page) {
    await openFromCard(page, 'T-1');
    await body(page).evaluate((el) => (el.scrollTop = el.scrollHeight));
    expect(await scrollTop(page)).toBeGreaterThan(200);
  }

  test(
    'the × is the element under the pointer and closes at once, right after opening and after a scroll',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await openDashboard(page, tasksServer, data(), { tab: 'list' });
      const close = page.locator('#detail-panel .detail-close');
      const covering = (ms: number) =>
        page.evaluate(async (ms) => {
          const frame = () => new Promise((r) => requestAnimationFrame(r));
          const seen = new Set<string>();
          const end = performance.now() + ms;
          while (performance.now() < end) {
            const button = document.querySelector<HTMLElement>('#detail-panel .detail-close');
            if (button) {
              const box = button.getBoundingClientRect();
              const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
              if (hit && hit !== button && !button.contains(hit))
                seen.add(`${hit.tagName.toLowerCase()}#${hit.id}.${[...hit.classList].join('.')}`);
            }
            await frame();
          }
          return [...seen];
        }, ms);
      const clickMiddle = async () => {
        const box = (await close.boundingBox())!;
        await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
      };

      await page.locator('.task-card[data-id="T-1"] .task-name').click();
      expect(await covering(500), 'as it opens').toEqual([]);
      await clickMiddle();
      await expect(overlay(page)).toBeHidden();

      await openFromCard(page, 'T-1');
      const at = (await body(page).boundingBox())!;
      await page.mouse.move(at.x + at.width / 2, at.y + at.height / 2);
      await page.mouse.wheel(0, 2000);
      await expect.poll(() => scrollTop(page)).toBeGreaterThan(200);
      expect(await covering(300), 'after a scroll').toEqual([]);
      await clickMiddle();
      await expect(overlay(page)).toBeHidden();
    },
  );

  test(
    'the × closes at once after the wheel scrolled over a diagram’s frame',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      const diagram = '```mermaid {alt="A, then B"}\nflowchart TD\n  a[A] --> b[B]\n```\n';
      const described = `${diagram}\n${long}\n\n${diagram}`;
      await openDashboard(
        page,
        tasksServer,
        { meta: { project: 'Scroll' }, tasks: [task('T-1', 'With a diagram', { description: described })] },
        { tab: 'list' },
      );
      await openFromCard(page, 'T-1');
      const frame = page.locator('#detail-description iframe').first();
      await expect(page.frameLocator('#detail-description iframe').first().locator('svg').first()).toBeVisible({
        timeout: 15_000,
      });
      const box = (await frame.boundingBox())!;
      await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      await page.mouse.wheel(0, 120);
      await page.mouse.wheel(0, -120);
      const close = (await page.locator('#detail-panel .detail-close').boundingBox())!;
      await page.mouse.move(close.x + close.width / 2, close.y + close.height / 2, { steps: 2 });
      await page.mouse.down();
      await page.mouse.up();
      await expect(overlay(page)).toBeHidden();
    },
  );

  test('a rail entry brings its group to the top, even a short last group', async ({ page, tasksServer }) => {
    const activity = { created_at: '2026-01-02T10:00:00Z', notes: [{ kind: 'note', text: 'A note.' }] };
    await openDashboard(
      page,
      tasksServer,
      { ...data(), tasks: [task('T-1', 'Long one', activity), task('T-2', 'Another', { dependencies: ['T-1'] })] },
      { tab: 'list' },
    );
    await openFromCard(page, 'T-1');
    for (const group of ['activity', 'ref', 'notes', 'dependencies', 'info']) {
      await page.locator(`#detail-rail [data-group="${group}"]`).click();
      await expect(page.locator(`#detail-rail [data-group="${group}"]`)).toHaveClass(/active/);
      const hint = group === 'info' ? 0 : 28;
      await expect
        .poll(
          () =>
            body(page).evaluate(
              (el, g) =>
                Math.round(
                  el.querySelector(`[data-group="${g}"]`)!.getBoundingClientRect().top - el.getBoundingClientRect().top,
                ),
              group,
            ),
          { message: `the ${group} group's top` },
        )
        .toBe(hint);
      if (hint)
        expect(
          await page.locator('#detail-panel .kanban-more.top').evaluate((el) => (el as HTMLElement).offsetHeight),
        ).toBe(hint);
    }
  });

  test('another task opens at its top', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, data(), { tab: 'list' });
    await openScrolled(page);
    await section(page, 'Required By').locator('.detail-dep-item', { hasText: 'T-2' }).click();
    await expect(panel(page).locator('h3')).toHaveText('T-2 Another long one');
    expect(await scrollTop(page)).toBe(0);
  });

  test('the same task re-rendered by a change atm tells keeps its position', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, data(), { tab: 'list' });
    await openScrolled(page);
    const before = await scrollTop(page);
    await expect.poll(() => tasksServer.waitsForChanges).toBeGreaterThan(0);
    tasksServer.use(data('Long one, renamed')).changed();
    await expect(panel(page).locator('h3')).toHaveText('T-1 Long one, renamed');
    expect(await scrollTop(page)).toBe(before);
  });
});

test.describe('task text with CompMD', () => {
  const withText = (description: string, extra: Record<string, unknown> = {}) => ({
    meta: { project: 'CompMD' },
    tasks: [{ id: 'T-1', name: 'Rich text', phase: 0, type: 'feature', status: 'todo', description, ...extra }],
  });
  const description = (page: Page) => page.locator('#detail-description');

  test('GFM renders: a table, a task list, strikethrough; and the task’s own data', async ({ page, tasksServer }) => {
    await openDashboard(
      page,
      tasksServer,
      withText(
        '## Plan\n\n| Step | Who |\n|---|---|\n| Draft | agent |\n| Review | Hakan |\n\n' +
          '- [x] drafted\n- [ ] reviewed\n\n~~old idea~~\n\n' +
          'This is {{md.data.task.id}}, ready: :value[unknown]{of=(string(md.data.task.ready))}.',
      ),
      { tab: 'list' },
    );
    await openFromCard(page, 'T-1');
    await expect(description(page).locator('h2')).toHaveText('Plan');
    await expect(description(page).locator('table tbody tr')).toHaveCount(2);
    await expect(description(page).locator('.compmd-task input[type=checkbox]')).toHaveCount(2);
    await expect(description(page).locator('del')).toHaveText('old idea');
    await expect(description(page)).toContainText('This is T-1, ready: true.');
  });

  test('math typesets, inline and as a block, not as its TeX (CompMD 0.4.0, T-398)', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, withText('Area $x^2$ of a square.\n\n$$\n\\frac{a}{b}\n$$\n'), {
      tab: 'list',
    });
    await openFromCard(page, 'T-1');
    await expect(description(page).locator('math')).toHaveCount(2);
    await expect(description(page).locator('math[display="block"] mfrac')).toHaveCount(1);
    await expect(description(page).locator('math').first().locator('msup')).toHaveCount(1);
    await expect(description(page)).not.toContainText('$x^2$');
    await expect(description(page)).not.toContainText('\\frac');
  });

  test('raw HTML, scripts and javascript: links run nothing', async ({ page, tasksServer }) => {
    await openDashboard(
      page,
      tasksServer,
      withText(
        '<img src=x onerror="window.ranOnerror=1"> <script>window.ranScript=1</script> ' +
          '<b onclick="window.ranClick=1">bold?</b> [click](javascript:window.ranLink=1)',
      ),
      { tab: 'list' },
    );
    await openFromCard(page, 'T-1');
    await expect(description(page).locator('script, b, [onerror], [onclick]')).toHaveCount(0);
    await expect(description(page).locator('a')).toHaveCount(0);
    await expect(description(page)).toContainText('<b onclick="window.ranClick=1">bold?</b> click');
    await description(page).locator('p').click();
    const ran = await page.evaluate(() => {
      const w = window as unknown as Record<string, unknown>;
      return [w.ranOnerror, w.ranScript, w.ranClick, w.ranLink];
    });
    expect(ran).toEqual([undefined, undefined, undefined, undefined]);
  });

  test('an image from elsewhere shows at once; web links open in a new tab', async ({ page, tasksServer }) => {
    const remote = 'http://localhost:9/chart.png';
    const png = Buffer.from(
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=',
      'base64',
    );
    await page.route('http://localhost:9/**', (route) => route.fulfill({ contentType: 'image/png', body: png }));
    await openDashboard(
      page,
      tasksServer,
      withText(`![a chart](${remote}) <img src="http://localhost:9/x.png"> [docs](https://example.com)`),
      { tab: 'list' },
    );
    await openFromCard(page, 'T-1');
    const img = description(page).locator('img');
    await expect(img).toHaveCount(2);
    await expect(img.first()).toHaveAttribute('src', remote);
    await expect(img.last()).toHaveAttribute('src', 'http://localhost:9/x.png');
    await expect.poll(() => img.first().evaluate((el) => (el as HTMLImageElement).naturalWidth)).toBe(1);
    await expect(page.getByRole('dialog').filter({ hasText: 'show images from' })).toHaveCount(0);
    await expect(description(page).locator('a')).toHaveAttribute('target', '_blank');
    await expect(description(page).locator('a')).toHaveAttribute('rel', 'noopener noreferrer');
  });

  test('notes, the review note and questions render with CompMD too', async ({ page, tasksServer }) => {
    await openDashboard(
      page,
      tasksServer,
      withText('Plain.', {
        status: 'blocked',
        waiting_on: 'user',
        questions: ['Keep `--force`?'],
        notes: [{ at: '2026-04-01T08:00:00Z', by: 'Hakan', kind: 'note', text: '| a |\n|---|\n| 1 |' }],
      }),
      { tab: 'list' },
    );
    await openFromCard(page, 'T-1');
    await expect(panel(page).locator('.note-text table td')).toHaveText('1');
    await expect(panel(page).locator('.block-questions li code')).toHaveText('--force');
  });

  test('when CompMD can’t load, the text shows as written', async ({ page, tasksServer }) => {
    await page.route('**/assets/compmd/**', (route) => route.fulfill({ status: 404, body: 'not found' }));
    await openDashboard(page, tasksServer, withText('## Plan\n\nStep **one**.'), { tab: 'list' });
    await page.locator('.task-card[data-id="T-1"] .task-name').click();
    await expect(description(page).locator('.compmd')).toHaveAttribute('data-compmd', 'failed');
    await expect(description(page).locator('.compmd-plain')).toHaveText('## Plan\n\nStep **one**.');
  });
});

test.describe('Mermaid diagrams in task text', () => {
  const withText = (description: string) => ({
    meta: { project: 'Diagrams' },
    tasks: [{ id: 'T-1', name: 'Diagrams', phase: 0, type: 'feature', status: 'todo', description }],
  });
  const flowchart = (label = 'Draft') =>
    `\`\`\`mermaid {alt="${label}, then review"}\nflowchart LR\n  a[${label}] --> b[Review]\n\`\`\`\n`;
  const diagramFrame = (page: Page) => page.locator('#detail-description iframe');
  const isMermaid = (url: string) => url.includes('/packs/@comp-markdown/mermaid@');

  test('a mermaid block is drawn as SVG in a sandboxed frame', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, withText(`Before.\n\n${flowchart()}\nAfter.`), { tab: 'list' });
    await openFromCard(page, 'T-1');
    await expect(diagramFrame(page)).toHaveCount(1);
    await expect(diagramFrame(page)).toHaveAttribute('sandbox', 'allow-scripts');
    const svg = page.frameLocator('#detail-description iframe').locator('svg').first();
    await expect(svg).toBeVisible({ timeout: 15_000 });
    await expect(svg).toContainText('Draft');
    await expect(page.locator('#detail-description')).toContainText('Before.');
    await expect(page.locator('#detail-description')).toContainText('After.');
  });

  test('a diagram follows the dashboard’s light and dark mode', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, withText(flowchart()), { tab: 'list' });
    await openFromCard(page, 'T-1');
    const node = page.frameLocator('#detail-description iframe').locator('svg .node rect, svg .node polygon').first();
    await expect(node).toBeVisible({ timeout: 15_000 });
    const fill = () => node.evaluate((el) => getComputedStyle(el).fill);
    const before = await fill();
    const mode = await page.evaluate(() => document.documentElement.dataset.mode);
    await page.evaluate((m) => (document.documentElement.dataset.mode = m === 'light' ? 'dark' : 'light'), mode);
    await expect.poll(fill, { timeout: 15_000 }).not.toBe(before);
  });

  test('a diagram Mermaid can’t read shows its code', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, withText('```mermaid\nflowchart LR\n  a --> \n  ((((\n```\n'), {
      tab: 'list',
    });
    await openFromCard(page, 'T-1');
    const frame = page.frameLocator('#detail-description iframe');
    await expect(frame.locator('body')).toContainText('flowchart LR', { timeout: 15_000 });
    await expect(frame.locator('svg')).toHaveCount(0);
  });

  test('a Mermaid module that isn’t the file the plugin shipped never runs: the diagram stays its code', async ({
    page,
    tasksServer,
  }) => {
    await page.route('**/packs/@comp-markdown/mermaid@*/dist/mermaid.js', async (route) => {
      const response = await route.fetch();
      const body = (await response.text()) + '\n// changed on its way';
      await route.fulfill({ response, body });
    });
    await openDashboard(page, tasksServer, withText(flowchart()), { tab: 'list' });
    await openFromCard(page, 'T-1');
    const frame = page.frameLocator('#detail-description iframe');
    await expect(frame.locator('body')).toContainText('flowchart LR', { timeout: 15_000 });
    await expect(frame.locator('svg')).toHaveCount(0);
  });

  test('Mermaid isn’t loaded for a text without a diagram', async ({ page, tasksServer }) => {
    const requested: string[] = [];
    page.on('request', (r) => requested.push(r.url()));
    await openDashboard(page, tasksServer, withText('Just text, **bold**.'), { tab: 'list' });
    await openFromCard(page, 'T-1');
    await expect(diagramFrame(page)).toHaveCount(0);
    expect(requested.filter(isMermaid)).toEqual([]);
  });

  test('markup in a diagram’s labels runs nothing: the strict frame refuses it, the dashboard never sees it', async ({
    page,
    tasksServer,
    sandboxRefusals,
  }) => {
    await openDashboard(
      page,
      tasksServer,
      withText(flowchart('<img src=x onerror="parent.ranLabel=1"><script>parent.ranLabel=2</script>')),
      { tab: 'list' },
    );
    await openFromCard(page, 'T-1');
    await expect(page.frameLocator('#detail-description iframe').locator('svg').first()).toBeVisible({
      timeout: 15_000,
    });
    expect(await page.evaluate(() => (window as unknown as { ranLabel?: number }).ranLabel)).toBeUndefined();
    await expect.poll(() => sandboxRefusals.length).toBeGreaterThan(0);
    expect(sandboxRefusals.join('\n')).toMatch(/inline event handler|img-src data: blob:/);
  });

  test('the time to draw one diagram and five (§3c: each frame parses Mermaid’s module)', async ({
    page,
    tasksServer,
  }, testInfo) => {
    test.setTimeout(120_000);
    const diagrams = (count: number) => Array.from({ length: count }, (_, i) => flowchart(`Step ${i + 1}`)).join('\n');
    const task = (id: string, count: number) => ({
      id,
      name: `${count} diagrams`,
      phase: 0,
      type: 'feature',
      status: 'todo',
      description: diagrams(count),
    });
    await openDashboard(
      page,
      tasksServer,
      { meta: { project: 'Diagrams' }, tasks: [task('T-1', 1), task('T-5', 5)] },
      { tab: 'list' },
    );
    const timings: Record<string, number> = {};
    for (const [id, count] of [
      ['T-1', 1],
      ['T-5', 5],
    ] as const) {
      const start = Date.now();
      await openFromCard(page, id);
      await expect(page.locator('#detail-panel h3')).toContainText(id);
      await expect(diagramFrame(page)).toHaveCount(count);
      for (let i = 0; i < count; i++)
        await expect(page.frameLocator('#detail-description iframe').nth(i).locator('svg').first()).toBeVisible({
          timeout: 30_000,
        });
      timings[`${count} diagram${count > 1 ? 's' : ''}`] = Date.now() - start;
      await page.keyboard.press('Escape');
      await expect(overlay(page)).toBeHidden();
    }
    await testInfo.attach('mermaid-timings', { body: JSON.stringify(timings), contentType: 'application/json' });
    console.log('Mermaid timings (ms):', JSON.stringify(timings));
  });
});

test.describe('the wireframe, card and columns packs in task text', () => {
  const text =
    'Before.\n\n' +
    '```wireframe {alt="The settings screen, with a Save button"}\nwindow "Settings":\n  button "Save" primary\n```\n\n' +
    '::: card\n### The harbor\n\nA walk along the quay.\n\n:: #footer\nRead the walk\n::: /card\n\n' +
    '::: columns\n**Ingredients**\n\n:: #end\n**Method**\n::: /columns\n\n' +
    'After.\n';
  const withText = {
    meta: { project: 'Packs' },
    tasks: [{ id: 'T-1', name: 'Packs', phase: 0, type: 'feature', status: 'todo', description: text }],
  };

  test(
    'a wireframe draws in a strict frame; a card and columns lay out in the page',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await openDashboard(page, tasksServer, withText, { tab: 'list' });
      await openFromCard(page, 'T-1');
      const described = page.locator('#detail-description');

      const frame = described.locator('iframe');
      await expect(frame).toHaveCount(1);
      await expect(frame).toHaveAttribute('sandbox', 'allow-scripts');
      const drawn = page.frameLocator('#detail-description iframe');
      await expect(drawn.locator('.wf-window')).toBeVisible({ timeout: 15_000 });
      await expect(drawn.locator('.wf-button.wf-primary')).toHaveText('Save');

      await expect(described.getByRole('heading', { name: 'The harbor' })).toBeVisible();
      await expect(described).toContainText('Read the walk');
      const ingredients = described.getByText('Ingredients', { exact: true });
      const method = described.getByText('Method', { exact: true });
      await expect(ingredients).toBeVisible();
      const [a, b] = [await ingredients.boundingBox(), await method.boundingBox()];
      expect(b!.x).toBeGreaterThan(a!.x + a!.width);
      expect(Math.abs(b!.y - a!.y)).toBeLessThan(4);

      await expect(described).toContainText('Before.');
      await expect(described).toContainText('After.');
    },
  );
});
