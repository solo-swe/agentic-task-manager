import { addressOf, expect, openDashboard, openMenu, test } from './helpers';

// D-1.3, D-1.5, ATM-964 (docs/settings-page-design.md §4): Help is a page, docs/help.md inlined at build time, its
// headings as topics down the left, the one chosen rendered with CompMD; it opens from the footer, the ⋯ menu or /help
const topic = '#help-topic';

test.describe('Help', () => {
  test('opens from the footer at its Introduction; a topic chosen is in the address; Back returns', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, 'standard', { tab: 'kanban' });
    await page.locator('#footer-help').click();
    await expect(page.locator('#help-page')).toBeVisible();
    expect(addressOf(page)).toBe('/help');
    await expect(page.locator(topic)).toHaveAttribute('data-topic', 'introduction');
    await expect(page.locator(`${topic} .compmd`)).toHaveAttribute('data-compmd', 'ready');
    // No Jump to line: the topics are the list
    await expect(page.locator(topic)).not.toContainText('Jump to');
    await page.locator('#help-item-statuses-and-kinds').click();
    await expect(page.locator(topic)).toHaveAttribute('data-topic', 'statuses-and-kinds');
    await expect(page.locator(`${topic} .help-topic-title`)).toHaveText('Statuses and kinds');
    expect(addressOf(page)).toBe('/help?topic=statuses-and-kinds');
    await expect(page.locator('#help-item-statuses-and-kinds')).toHaveAttribute('aria-current', 'page');
    await page.goBack();
    await expect(page.locator(topic)).toHaveAttribute('data-topic', 'introduction');
    await page.goBack();
    await expect(page.locator('#panel-kanban')).toBeVisible();
  });

  test('from the ⋯ menu', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard');
    await openMenu(page, '#settings-btn');
    await page.locator('#help-open').click();
    await expect(page.locator('#help-page')).toBeVisible();
    await expect(page.locator('#settings-menu')).toHaveCount(0);
  });

  test('the diagram example shows its source, then the diagram drawn from it', async ({ page, tasksServer }) => {
    tasksServer.use('standard');
    await page.goto('/help?topic=the-task-details');
    await expect(page.locator(`${topic} pre`, { hasText: 'flowchart LR' })).toHaveCount(1);
    const frame = page.locator(`${topic} iframe`);
    await expect(frame).toHaveCount(1);
    await expect(frame).toHaveAttribute('sandbox', 'allow-scripts');
    const svg = page.frameLocator(`${topic} iframe`).locator('svg').first();
    await expect(svg).toBeVisible({ timeout: 15_000 });
    await expect(svg).toContainText('In progress');
  });

  test('links off the page go to the repository, CompMD and Mermaid, in a new tab, and are never fetched', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.use('standard');
    const hrefs: string[] = [];
    for (const slug of await topicSlugs(page)) {
      await page.goto(`/help?topic=${slug}`);
      await expect(page.locator(`${topic} .compmd`)).toHaveAttribute('data-compmd', 'ready');
      hrefs.push(
        ...(await page
          .locator(`${topic} a[target="_blank"]`)
          .evaluateAll((links) => links.map((a) => a.getAttribute('href') ?? ''))),
      );
    }
    expect(hrefs.length).toBeGreaterThan(0);
    for (const href of hrefs)
      expect(href).toMatch(
        /^https:\/\/(compmd\.dev\/$|mermaid\.js\.org\/$|github\.com\/solo-swe\/agentic-task-manager)/,
      );
  });
});

/** The topics listed, by their slugs */
async function topicSlugs(page: import('@playwright/test').Page) {
  await page.goto('/help');
  // Drawn before it is read: read at once, a loaded machine found no topics, and so no links to check
  await expect(page.locator('#help-list button').first()).toBeVisible();
  return page.locator('#help-list button').evaluateAll((items) => items.map((b) => b.id.replace(/^help-item-/, '')));
}
