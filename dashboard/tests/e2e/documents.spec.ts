import { createHash } from 'node:crypto';
import { gzipSync } from 'node:zlib';
import type { Page } from '@playwright/test';
import {
  expect,
  openDashboard,
  openMenu,
  openSettingsSection,
  leaveSettings,
  projectDocument,
  test,
  type TasksServer,
  follow,
  addressOf,
} from './helpers';

// The document viewer (T-393, docs/compmd-viewer-design.md §2, §6): a window over the details panel that shows a
// file of the project through the documents route, rendered by CompMD. Opened here by its address (?doc=), as a
// link to it does; T-395 adds the links in task text.
const PROJECT = {
  meta: { project: 'Docs', repository: 'https://github.com/o/r' },
  tasks: [
    { id: 'T-1', name: 'Write the design', phase: 0, type: 'docs', status: 'todo', description: 'See the design.' },
  ],
};
const DESIGN = '# The design\n\nIt has **two** parts.\n\n## Routes\n\nOne route.\n';

const viewer = (page: Page) => page.locator('#doc-viewer');

async function openWithDocument(page: Page, tasksServer: TasksServer, query = 'doc=docs/design.md') {
  tasksServer.setDocument(projectDocument('docs/design.md', DESIGN));
  await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
  await follow(page, `${addressOf(page)}?${query}`);
  await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
}

/** `choose` done in Settings ▸ Documents (ATM-964), then Back to the document, open again as it was */
async function chooseDocuments(page: Page, choose: (page: Page) => Promise<unknown>) {
  await openSettingsSection(page, 'documents');
  await choose(page);
  await leaveSettings(page);
  await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
}

async function box(page: Page) {
  return (await viewer(page).boundingBox())!;
}

test.describe('the document viewer', () => {
  test('opens a file from the URL: its title, its path, the document as CompMD renders it', async ({
    page,
    tasksServer,
  }) => {
    await openWithDocument(page, tasksServer);
    await expect(viewer(page)).toHaveAttribute('role', 'dialog');
    await expect(page.locator('#doc-title')).toHaveText('The design');
    await expect(page.locator('#doc-path')).toHaveText('docs/design.md');
    await expect(viewer(page).locator('.compmd-page h2')).toHaveText('Routes');
    await expect(viewer(page).locator('.compmd-page strong')).toHaveText('two');
    expect(tasksServer.documentRequests).toEqual(['docs/design.md']);
  });

  test('Reload keeps it open; Back from a linked document closes it, leaving the rest of the URL', async ({
    page,
    tasksServer,
  }) => {
    await openWithDocument(page, tasksServer);
    await page.reload();
    await expect(page.locator('#doc-title')).toHaveText('The design');
    await page.locator('#doc-back').click();
    await expect(viewer(page)).toHaveCount(0);
    expect(addressOf(page)).toMatch(/^\/projects\/fixture\/list(\?sprint=[^&]+)?$/);
  });

  test("the browser's Back goes to the document before", async ({ page, tasksServer }) => {
    tasksServer.setDocument(projectDocument('docs/other.md', '# Other\n'));
    await openWithDocument(page, tasksServer);
    await follow(page, '/projects/fixture/list?doc=docs/other.md');
    await expect(page.locator('#doc-title')).toHaveText('Other');
    await page.goBack();
    await expect(page.locator('#doc-title')).toHaveText('The design');
  });

  test('Escape closes the viewer, not the task under it', async ({ page, tasksServer }) => {
    tasksServer.setDocument(projectDocument('docs/design.md', DESIGN));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await page.locator('.task-card[data-id="T-1"] .task-name').click();
    await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
    await follow(page, `${addressOf(page)}&doc=docs/design.md`);
    await expect(page.locator('#doc-title')).toHaveText('The design');
    await page.keyboard.press('Escape');
    await expect(viewer(page)).toHaveCount(0);
    await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
    // × closes it too, the task staying open
    await follow(page, `${addressOf(page)}&doc=docs/design.md`);
    await expect(page.locator('#doc-title')).toHaveText('The design');
    await page.locator('#doc-close').click();
    await expect(viewer(page)).toHaveCount(0);
    expect(new URL(page.url()).search).not.toContain('doc=');
    await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
    await page.keyboard.press('Escape');
    await expect(page.locator('#detail-overlay')).not.toHaveClass(/open/);
  });

  test('moves by its title bar and resizes from its corner, inside the window; kept after a reload', async ({
    page,
    tasksServer,
  }) => {
    await openWithDocument(page, tasksServer);
    const before = await box(page);
    // By the bar's title: its middle may be one of its buttons (the zoom's, ATM-864), which don't drag
    const title = page.locator('.doc-titlebar .doc-heading');
    const t = (await title.boundingBox())!;
    await page.mouse.move(t.x + t.width / 2, t.y + t.height / 2);
    await page.mouse.down();
    await page.mouse.move(t.x + t.width / 2 - 120, t.y + t.height / 2 + 40, { steps: 4 });
    await page.mouse.up();
    const moved = await box(page);
    expect(Math.round(moved.x)).toBe(Math.round(before.x - 120));
    expect(Math.round(moved.y)).toBe(Math.round(before.y + 40));
    expect([Math.round(moved.width), Math.round(moved.height)]).toEqual([
      Math.round(before.width),
      Math.round(before.height),
    ]);

    // The grip: bigger and smaller, never below the minimum size
    const g = (await page.locator('#doc-grip').boundingBox())!;
    await page.mouse.move(g.x + 8, g.y + 8);
    await page.mouse.down();
    await page.mouse.move(g.x + 8 - 2000, g.y + 8 - 2000, { steps: 4 });
    await page.mouse.up();
    const small = await box(page);
    expect([Math.round(small.width), Math.round(small.height)]).toEqual([360, 240]);

    // Dragged far off, it stays inside the window
    const t2 = (await title.boundingBox())!;
    await page.mouse.move(t2.x + 60, t2.y + 10);
    await page.mouse.down();
    await page.mouse.move(t2.x + 60 + 3000, t2.y + 10 + 3000, { steps: 4 });
    await page.mouse.up();
    const viewport = page.viewportSize()!;
    const edge = await box(page);
    expect(Math.round(edge.x + edge.width)).toBeLessThanOrEqual(viewport.width);
    expect(Math.round(edge.y + edge.height)).toBeLessThanOrEqual(viewport.height);

    await page.reload();
    await expect(page.locator('#doc-title')).toHaveText('The design');
    const kept = await box(page);
    expect([Math.round(kept.x), Math.round(kept.width)]).toEqual([Math.round(edge.x), Math.round(edge.width)]);
  });

  test('the keyboard moves it (arrows on the title bar) and resizes it (Shift, or arrows on the grip)', async ({
    page,
    tasksServer,
  }) => {
    await openWithDocument(page, tasksServer);
    const before = await box(page);
    await page.locator('.doc-titlebar').focus();
    await page.keyboard.press('ArrowLeft');
    await page.keyboard.press('ArrowLeft');
    expect(Math.round((await box(page)).x)).toBe(Math.round(before.x - 32));
    await page.keyboard.press('Shift+ArrowUp');
    expect(Math.round((await box(page)).height)).toBe(Math.round(before.height - 16));
    await page.locator('#doc-grip').focus();
    await page.keyboard.press('ArrowRight');
    expect(Math.round((await box(page)).width)).toBe(Math.round(before.width + 16));
  });

  test('a narrow window: the viewer fills it, without moving or resizing', async ({ page, tasksServer }) => {
    await page.setViewportSize({ width: 600, height: 700 });
    await openWithDocument(page, tasksServer);
    await expect(viewer(page)).toHaveClass(/narrow/);
    await expect(page.locator('#doc-grip')).toHaveCount(0);
    const b = await box(page);
    expect([Math.round(b.x), Math.round(b.y), Math.round(b.width), Math.round(b.height)]).toEqual([0, 0, 600, 700]);
  });

  // ATM-983 (ATM-IN-42): a Markdown document is a page of paper, as in a word processor: a narrower window never
  // squishes it or breaks its lines elsewhere; the desk scrolls it sideways instead
  test(
    'a Markdown page is a sheet of paper: at any window width the same width and line breaks; narrower, the desk scrolls sideways',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      tasksServer.setDocument(
        projectDocument('docs/long.md', `# A long line\n\n${'A word or two more. '.repeat(40)}\n`),
      );
      await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
      await follow(page, `${addressOf(page)}?doc=docs/long.md`);
      const sheet = viewer(page).locator('.doc-page');
      const body = viewer(page).locator('#doc-body');
      /** The page's width, its paragraph's lines (each line's first word's place in the text) and the desk's scroll */
      const measure = async () => {
        await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
        return sheet.evaluate((el) => {
          const p = el.querySelector('.compmd-page p')!;
          const range = document.createRange();
          range.selectNodeContents(p);
          const lines = new Set([...range.getClientRects()].map((r) => Math.round(r.top))).size;
          const desk = el.closest('#doc-body')!;
          return {
            width: Math.round(el.getBoundingClientRect().width),
            lines,
            height: Math.round(p.getBoundingClientRect().height),
            sideways: desk.scrollWidth > desk.clientWidth + 1,
          };
        });
      };
      await page.setViewportSize({ width: 1600, height: 900 });
      const wide = await measure();
      expect(wide.width).toBe(980);
      expect(wide.lines).toBeGreaterThan(2);
      for (const width of [1100, 800, 600, 400]) {
        await page.setViewportSize({ width, height: 900 });
        // The viewer laid out for the new width first: in WebKit it can still show the last width's for a moment, and
        // the sheet, as wide at every width, can't tell (scrolled then, the desk scrolled short of the page's edge)
        await expect
          .poll(() => viewer(page).evaluate((el) => Math.round(el.getBoundingClientRect().right)))
          .toBeLessThanOrEqual(width);
        await expect.poll(async () => (await measure()).width).toBe(wide.width);
        const at = await measure();
        expect(at.lines, `${width} px`).toBe(wide.lines);
        expect(at.height, `${width} px`).toBe(wide.height);
        expect(at.sideways, `${width} px`).toBe(true);
      }
      // Scrolled sideways, the page's right edge comes into view
      await body.evaluate((el) => (el.scrollLeft = el.scrollWidth));
      const edge = (await sheet.boundingBox())!;
      expect(edge.x + edge.width).toBeLessThanOrEqual(400);
    },
  );

  // ATM-909: the print styles show the document alone, in light mode, as wide as the paper and at its own size; the
  // dialog itself is the browser's (stubbed here: what the page was when it opened is recorded)
  test(
    'Print / Save as PDF: the document alone, light, unzoomed; after printing the page is as it was',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await openWithDocument(page, tasksServer);
      await page.evaluate(() => {
        document.documentElement.dataset.mode = 'dark';
        window.print = () => {
          (window as unknown as { printedAs: unknown }).printedAs = {
            mode: document.documentElement.dataset.mode,
            marked: !!document.querySelector('#doc-viewer[data-print-root]'),
          };
        };
      });
      await page.locator('#doc-zoom-in').click();
      await page.getByRole('button', { name: 'Print / Save as PDF' }).click();
      await expect
        .poll(() => page.evaluate(() => (window as unknown as { printedAs: unknown }).printedAs))
        .toEqual({ mode: 'light', marked: true });

      await page.emulateMedia({ media: 'print' });
      // The document's text, nothing of the shell, the task list or the viewer's toolbar
      await expect(viewer(page).locator('.compmd-page h2')).toBeVisible();
      for (const hidden of ['header.topbar', '#graph-section', '#doc-titlebar, .doc-titlebar', '#doc-grip'])
        await expect(page.locator(hidden).first(), hidden).toBeHidden();
      const shown = await page.evaluate(() => {
        const viewer = document.querySelector<HTMLElement>('#doc-viewer')!;
        const paper = viewer.querySelector<HTMLElement>('.doc-zoom-paper')!;
        return {
          position: getComputedStyle(viewer).position,
          overflow: getComputedStyle(viewer.querySelector('.doc-body')!).overflowY,
          transform: getComputedStyle(paper).transform,
          // Its height its own: not the window's
          tall:
            viewer.getBoundingClientRect().height >= viewer.querySelector('.doc-page')!.getBoundingClientRect().height,
        };
      });
      expect(shown).toEqual({ position: 'static', overflow: 'visible', transform: 'none', tall: true });

      // Printed: the page as it was
      await page.evaluate(() => window.dispatchEvent(new Event('afterprint')));
      await expect(viewer(page)).not.toHaveAttribute('data-print-root');
      expect(await page.evaluate(() => document.documentElement.dataset.mode)).toBe('dark');
      await expect(page.locator('header.topbar')).toBeVisible();
    },
  );

  test('Copy path copies the path, with the lines from the link', async ({ page, tasksServer, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await openWithDocument(page, tasksServer, 'doc=docs/design.md:L3-L5');
    await expect(page.locator('#doc-path')).toHaveText('docs/design.md · lines 3–5');
    await page.locator('#doc-copy').click();
    await expect(page.locator('#doc-copy')).toHaveText('Copied');
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('docs/design.md#L3-L5');
  });

  test('Open on GitHub: the file at the commit, in a new tab; only for a file git tracks', async ({
    page,
    tasksServer,
  }) => {
    await openWithDocument(page, tasksServer, 'doc=docs/design.md:L3');
    const link = page.locator('#doc-repo');
    await expect(link).toHaveText('Open on GitHub');
    await expect(link).toHaveAttribute(
      'href',
      `https://github.com/o/r/blob/${'c0ffee'.padEnd(40, '0')}/docs/design.md#L3`,
    );
    await expect(link).toHaveAttribute('target', '_blank');
    await expect(link).toHaveAttribute('rel', 'noopener noreferrer');

    tasksServer.setDocument(projectDocument('docs/draft.md', '# Draft\n', { tracked: false }));
    await follow(page, '/projects/fixture/list?doc=docs/draft.md');
    await expect(page.locator('#doc-title')).toHaveText('Draft');
    await expect(page.locator('#doc-repo')).toHaveCount(0);
  });

  test('its title is the first heading as CompMD draws it: an expression in it evaluated (ATM-1017)', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setDocument(
      projectDocument('docs/titled.md', '---\ntitle: From the frontmatter\n---\n\n# {{md.doc.title}}\n\nText.\n'),
    );
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/titled.md');
    await expect(viewer(page).locator('.compmd-page h1')).toHaveText('From the frontmatter');
    await expect(page.locator('#doc-title')).toHaveText('From the frontmatter');
  });

  test('says when a file is not in the project, or not shown', async ({ page, tasksServer }) => {
    tasksServer.refuseDocument('.env', 403, ".env: environment files aren't shown");
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/gone.md');
    await expect(page.locator('#doc-fallback')).toHaveAttribute('data-error', 'missing');
    await expect(page.locator('#doc-fallback')).toContainText('Not in the project');
    await expect(page.locator('#doc-title')).toHaveText('gone.md');
    await follow(page, '/projects/fixture/list?doc=.env');
    await expect(page.locator('#doc-fallback')).toHaveAttribute('data-error', 'refused');
    await expect(page.locator('#doc-fallback')).toContainText("Can't be shown here");
    await expect(page.locator('#doc-fallback')).toContainText('environment files');
  });

  test('a link that would leave the project opens nothing', async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=../secrets.md');
    await expect(viewer(page)).toHaveCount(0);
    expect(tasksServer.documentRequests).toEqual([]);
  });

  test('kept current as the dashboard reloads: unchanged is a 304, a change shows', async ({ page, tasksServer }) => {
    tasksServer.setDocument(projectDocument('docs/design.md', DESIGN));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/design.md');
    await expect(page.locator('#doc-title')).toHaveText('The design');
    await expect.poll(() => tasksServer.waitsForChanges).toBeGreaterThan(0);
    // atm tells of a change: the dashboard reads again, the document with it
    tasksServer.changed();
    await expect.poll(() => tasksServer.documentsNotModified).toBe(1);
    tasksServer.setDocument(projectDocument('docs/design.md', '# The new design\n'));
    await expect.poll(() => tasksServer.waitsForChanges).toBeGreaterThan(1);
    tasksServer.changed();
    await expect(page.locator('#doc-title')).toHaveText('The new design');
  });

  test('a page on a desk; scrolled, the title bar compacts, as the dialogs’ do, and comes back at the top', async ({
    page,
    tasksServer,
  }) => {
    const long = '# A long design\n\n' + Array.from({ length: 60 }, (_, i) => `Paragraph ${i + 1}.`).join('\n\n');
    tasksServer.setDocument(projectDocument('docs/long.md', long));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/long.md');
    await expect(viewer(page).locator('.doc-page .compmd')).toHaveAttribute('data-compmd', 'ready');
    // The page stands apart from the desk under it
    const colors = await viewer(page).evaluate((el) => ({
      desk: getComputedStyle(el.querySelector('.doc-body')!).backgroundColor,
      page: getComputedStyle(el.querySelector('.doc-page')!).backgroundColor,
      border: getComputedStyle(el.querySelector('.doc-page')!).borderTopStyle,
    }));
    expect(colors.page).not.toBe(colors.desk);
    expect(colors.border).toBe('solid');

    const titleSize = () => page.locator('#doc-title').evaluate((h) => parseFloat(getComputedStyle(h).fontSize));
    expect(await titleSize()).toBe(15);
    await expect(page.locator('#doc-path')).toBeVisible();
    await page.locator('#doc-body').evaluate((el) => el.scrollTo({ top: 400 }));
    await expect(viewer(page)).toHaveClass(/scrolled/);
    await expect.poll(titleSize).toBe(13); // after its transition
    await expect.poll(() => page.locator('#doc-path').evaluate((el) => getComputedStyle(el).opacity)).toBe('0');
    await page.locator('#doc-body').evaluate((el) => el.scrollTo({ top: 0 }));
    await expect(viewer(page)).not.toHaveClass(/scrolled/);
    await expect.poll(titleSize).toBe(15);
  });

  test('the Hand-drawn theme writes the document on a ruled notebook page', async ({ page, tasksServer }) => {
    // The theme's own page, chosen (GitHub is the default since ATM-706)
    await page.addInitScript(() =>
      localStorage.setItem(
        'atm-dashboard',
        JSON.stringify({ theme: 'hand-drawn', mode: 'light', docStyle: 'auto', autoRefresh: false }),
      ),
    );
    await openWithDocument(page, tasksServer);
    const page_ = viewer(page).locator('.doc-page');
    expect(await page_.evaluate((el) => getComputedStyle(el).backgroundImage)).toContain('repeating-linear-gradient');
    expect(await page_.locator('.compmd').evaluate((el) => getComputedStyle(el).lineHeight)).toBe('26px');
  });

  test('a document style from Settings gives the page its own type and column, over the theme’s page (T-404)', async ({
    page,
    tasksServer,
  }) => {
    await page.addInitScript(() => {
      if (!sessionStorage.getItem('seeded')) {
        sessionStorage.setItem('seeded', '1');
        localStorage.setItem('atm-dashboard', JSON.stringify({ theme: 'hand-drawn', autoRefresh: false }));
      }
    });
    await openWithDocument(page, tasksServer);
    const page_ = viewer(page).locator('.doc-page');
    const style = (prop: 'fontFamily' | 'fontSize' | 'maxWidth' | 'backgroundImage', sel = '.compmd') =>
      (sel ? page_.locator(sel) : page_).evaluate((el, p) => getComputedStyle(el)[p], prop);
    // A reader who never chose one gets GitHub (ATM-706)
    await expect(viewer(page)).toHaveAttribute('data-doc-style', 'github');
    await openSettingsSection(page, 'documents');
    await expect(page.locator('#doc-style-select')).toHaveValue('github');
    await expect(page.locator('#doc-style-select option')).toHaveText([
      'GitHub',
      'Docs',
      'Magazine',
      'Theme (the theme’s page)',
    ]);
    await leaveSettings(page);
    // Every style's page is GitHub's width, its type its own: each chosen in Settings ▸ Documents, then Back to the
    // document, open as it was (ATM-964)
    for (const [id, font, size, width] of [
      ['docs', 'Charter', '18px', '980px'],
      ['magazine', 'Bodoni', '17px', '980px'],
      ['github', 'Segoe UI', '16px', '980px'],
    ]) {
      await chooseDocuments(page, (p) => p.locator('#doc-style-select').selectOption(id));
      await expect(viewer(page)).toHaveAttribute('data-doc-style', id);
      expect(await style('fontSize')).toBe(size);
      expect(await style('maxWidth', '')).toBe(width);
      // The theme's notebook page gives way to the style's own
      expect(await style('backgroundImage', '')).toBe('none');
      const heading = await page_.locator('h1').evaluate((el) => getComputedStyle(el).fontFamily);
      expect(id === 'magazine' ? heading : await style('fontFamily')).toContain(font);
    }
    await chooseDocuments(page, (p) => p.locator('#doc-style-select').selectOption('magazine'));
    await page.reload();
    await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
    await expect(viewer(page)).toHaveAttribute('data-doc-style', 'magazine');
    await chooseDocuments(page, (p) => p.locator('#doc-style-select').selectOption('auto'));
    await expect(viewer(page)).not.toHaveAttribute('data-doc-style');
    expect(await style('backgroundImage', '')).toContain('repeating-linear-gradient');
  });

  // ATM-691 (Hakan): a text size in Settings, Tiny to Huge, scaling the document's text in every style; kept
  test('a text size from Settings scales the document’s text, in the theme’s page and a style’s; its numbers beside it', async ({
    page,
    tasksServer,
  }) => {
    await openWithDocument(page, tasksServer);
    const page_ = viewer(page).locator('.doc-page');
    const size = () => page_.locator('.compmd').evaluate((el) => parseFloat(getComputedStyle(el).fontSize));
    const medium = await size();
    // A slider over the sizes, Tiny to Huge (ATM-964: Settings ▸ Documents), Medium by default
    const slider = (p: Page) => p.locator('#doc-size-slider');
    await openSettingsSection(page, 'documents');
    await expect(slider(page)).toHaveValue('2');
    await expect(slider(page)).toHaveAttribute('aria-valuetext', 'Medium');
    await expect(page.locator('#doc-size-stops option').first()).toHaveAttribute('label', 'Tiny');
    await expect(page.locator('#doc-size-stops option').last()).toHaveAttribute('label', 'Huge');
    await leaveSettings(page);
    // The theme's page: its own size, scaled
    await chooseDocuments(page, (p) => slider(p).fill('4'));
    await expect.poll(size).toBeCloseTo(medium * 1.3, 1);
    await chooseDocuments(page, (p) => slider(p).fill('0'));
    await expect.poll(size).toBeCloseTo(medium * 0.8, 1);
    // A style's page: the style's size, scaled; the heading with it
    await chooseDocuments(page, async (p) => {
      await p.locator('#doc-style-select').selectOption('github');
      await slider(p).fill('3');
    });
    await expect.poll(size).toBeCloseTo(16 * 1.15, 1);
    const heading = page_.locator('.compmd-page h1');
    expect(await heading.evaluate((el) => parseFloat(getComputedStyle(el).fontSize))).toBeCloseTo(16 * 1.15 * 2, 1);
    // Each line's number still beside its text, at the new size: the last paragraph's, below everything that grew
    await expect
      .poll(async () => {
        const number = await page_.locator('.doc-gutter-lines div:not(.blank)').last().boundingBox();
        const text = await page_.locator('.compmd-page p', { hasText: 'One route.' }).boundingBox();
        return number && text ? Math.abs(number.y + number.height / 2 - (text.y + text.height / 2)) : 99;
      })
      .toBeLessThan(4);
    // Kept for the next page
    await page.reload();
    await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
    await expect(page.locator('html')).toHaveAttribute('data-doc-size', 'large');
  });
});

// T-394: a code or text file's line numbers, #L links, images, refreshing in place, links to the dashboard
// ATM-794 (IN-12): ⌘F (Ctrl+F) finds in the document: the matches marked, next and previous, the count; Escape closes
// the bar first, then the viewer. In WebKit too, the app's engine on macOS, whose webview has no find of its own
test.describe('the document viewer: find', { tag: '@webkit' }, () => {
  const marks = (page: Page) =>
    page.evaluate(() => [CSS.highlights.get('atm-find')?.size ?? 0, CSS.highlights.get('atm-find-current')?.size ?? 0]);

  test('⌘F opens the bar; the matches counted and marked; Enter, ⇧Enter and the arrows go round; Escape closes it, then the viewer', async ({
    page,
    tasksServer,
  }) => {
    await openWithDocument(page, tasksServer);
    await page.keyboard.press('ControlOrMeta+f');
    const input = page.locator('#find-input');
    await expect(input).toBeFocused();
    await input.fill('ROUTE');
    const count = page.locator('#find-count');
    await expect(count).toHaveText('1 of 2');
    expect(await marks(page)).toEqual([1, 1]);
    await input.press('Enter');
    await expect(count).toHaveText('2 of 2');
    await input.press('Enter');
    await expect(count).toHaveText('1 of 2');
    await input.press('Shift+Enter');
    await expect(count).toHaveText('2 of 2');
    await page.locator('#find-next').click();
    await expect(count).toHaveText('1 of 2');
    await input.fill('nowhere');
    await expect(count).toHaveText('No matches');
    expect(await marks(page)).toEqual([0, 0]);
    await expect(page.locator('#find-next')).toBeDisabled();
    // Escape: the bar, then the viewer
    await input.fill('two');
    await expect(count).toHaveText('1 of 1');
    await page.keyboard.press('Escape');
    await expect(page.locator('#find-bar')).toHaveCount(0);
    expect(await marks(page)).toEqual([0, 0]);
    await expect(viewer(page)).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(viewer(page)).toHaveCount(0);
  });

  test('a match far down is scrolled into view', async ({ page, tasksServer }) => {
    const long = Array.from({ length: 80 }, (_, i) => `Paragraph ${i + 1}.`).join('\n\n') + '\n\nThe needle is here.\n';
    tasksServer.setDocument(projectDocument('docs/long.md', long));
    await openWithDocument(page, tasksServer, 'doc=docs/long.md');
    const body = page.locator('#doc-body');
    expect(await body.evaluate((el) => el.scrollTop)).toBe(0);
    await page.keyboard.press('ControlOrMeta+f');
    await page.locator('#find-input').fill('needle');
    await expect(page.locator('#find-count')).toHaveText('1 of 1');
    await expect.poll(() => body.evaluate((el) => el.scrollTop)).toBeGreaterThan(200);
    // The bar stays at the body's top as it scrolls
    const [bar, top] = [await page.locator('#find-bar').boundingBox(), await body.boundingBox()];
    expect(bar!.y).toBeLessThan(top!.y + 40);
  });
});

test.describe('the document viewer: lines, images, refreshing', () => {
  const CODE = Array.from({ length: 120 }, (_, i) => `const line${i + 1} = ${i + 1};`).join('\n') + '\n';
  const codeDoc = (text = CODE) =>
    projectDocument('src/app.ts', text, {
      kind: 'code',
      language: 'ts',
      document: '```ts\n' + text + '```\n',
      line_offset: 1,
      lines: text.split('\n').length - 1,
    });

  test('a code file: a number per line in a gutter as tall as the code, each beside its line', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setDocument(codeDoc());
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=src/app.ts');
    const gutter = page.locator('#doc-gutter');
    await expect(gutter.locator('div')).toHaveCount(120);
    const sizes = await page.locator('#doc-viewer').evaluate((el) => {
      const g = el.querySelector('#doc-gutter')!.getBoundingClientRect();
      const code = el.querySelector('.compmd-page pre code')!.getBoundingClientRect();
      return { gutterTop: g.top, gutterHeight: g.height, codeTop: code.top, codeHeight: code.height };
    });
    expect(Math.abs(sizes.gutterTop - sizes.codeTop)).toBeLessThan(2);
    expect(Math.abs(sizes.gutterHeight - sizes.codeHeight)).toBeLessThan(2);
  });

  test('code is highlighted by CompMD (Shiki), colored tokens, the gutter still beside its lines', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setDocument(codeDoc());
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=src/app.ts');
    const code = page.locator('#doc-viewer .compmd-page pre code');
    // The keyword `const` is a token of its own, colored unlike the plain text around it
    const keyword = code.locator('span', { hasText: /^const$/ }).first();
    await expect(keyword).toBeVisible();
    const [keywordColor, codeColor] = await Promise.all([
      keyword.evaluate((el) => getComputedStyle(el).color),
      code.evaluate((el) => getComputedStyle(el).color),
    ]);
    expect(keywordColor).not.toBe(codeColor);
    // Its colors follow the dashboard's mode (its color-scheme), not only the OS's
    await openMenu(page, '#settings-btn');
    await page.locator('.mode-btn[data-mode="light"]').click();
    await expect.poll(() => keyword.evaluate((el) => getComputedStyle(el).color)).not.toBe(keywordColor);
    await expect(page.locator('#doc-gutter div')).toHaveCount(120);
    const tops = await page.locator('#doc-viewer').evaluate((el) => {
      const g = el.querySelector('#doc-gutter')!.getBoundingClientRect();
      const c = el.querySelector('.compmd-page pre code')!.getBoundingClientRect();
      return [g.height, c.height];
    });
    expect(Math.abs(tops[0] - tops[1])).toBeLessThan(2);
  });

  test('#L40 opens at line 40, marked; a range marks its lines', async ({ page, tasksServer }) => {
    tasksServer.setDocument(codeDoc());
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=src/app.ts:L40-L42');
    const mark = page.locator('#doc-line-mark');
    await expect(mark).toBeInViewport();
    await expect.poll(() => page.locator('#doc-body').evaluate((el) => el.scrollTop)).toBeGreaterThan(200);
    await expect(page.locator('#doc-gutter .marked')).toHaveText(['40', '41', '42']);
    // The mark covers lines 40 to 42 of the code
    const covered = await page.locator('#doc-viewer').evaluate((el) => {
      const m = el.querySelector('#doc-line-mark')!.getBoundingClientRect();
      const rows = [...el.querySelectorAll('#doc-gutter div')].map((d) => d.getBoundingClientRect());
      return { top: m.top - rows[39].top, bottom: m.bottom - rows[41].bottom };
    });
    expect(Math.abs(covered.top)).toBeLessThan(2);
    expect(Math.abs(covered.bottom)).toBeLessThan(2);
  });

  // T-406: a Markdown document's lines, every one, placed by CompMD (origins, the view's lines(), CompMD 0.5.0). The
  // paragraph's lines are long enough that each starts on a visual line of its own
  const LONG = 'word '.repeat(30).trim();
  const MARKDOWN =
    `---\ntitle: Spec\n---\n# The spec\n\n${LONG} first.\n${LONG} second.\n\n- one\n- two\n\n\`\`\`ts\nconst a = 1;\n\`\`\`\n\n` +
    Array.from({ length: 40 }, (_, i) => `Paragraph ${i + 16}.`).join('\n\n') +
    '\n\n## The end\n\nThe last words.\n';
  const MARKDOWN_LINES = MARKDOWN.split('\n').length - 1;
  /** The gutter's row for a line, and the text box CompMD drew it in, both in the viewport */
  const rowOf = (page: Page, line: number) => page.locator(`#doc-gutter div[data-line="${line}"]`);

  test('a Markdown document: its lines numbered in order, each beside its text, blank lines in the gaps; none over another', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setDocument(projectDocument('docs/spec.md', MARKDOWN));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/spec.md');
    const numbers = page.locator('#doc-gutter div');
    await expect(rowOf(page, MARKDOWN_LINES)).toHaveCount(1);
    // In order from 1 to the last; a number that would sit on another isn't drawn (Hakan, CR-228: the frontmatter's
    // lines, which draw nothing, were drawn on top of each other), so each has its line's room
    const shown = (await numbers.allTextContents()).map((t) => Number(t.trim()));
    expect(shown[0]).toBe(1);
    expect(shown).toEqual([...shown].sort((a, b) => a - b));
    expect(shown.length).toBeGreaterThan(MARKDOWN_LINES * 0.8);
    const middles = await numbers.evaluateAll((rows) =>
      rows.map((r) => r.getBoundingClientRect().top + r.getBoundingClientRect().height / 2),
    );
    for (let i = 1; i < middles.length; i++) expect(middles[i] - middles[i - 1]).toBeGreaterThanOrEqual(17);
    await expect(rowOf(page, 5)).toHaveClass(/blank/);
    await expect(rowOf(page, 4)).not.toHaveClass(/blank/);
    const place = await page.locator('#doc-viewer').evaluate((el) => {
      const mid = (r: DOMRect) => r.top + r.height / 2;
      const row = (n: number) => el.querySelector(`#doc-gutter div[data-line="${n}"]`)!.getBoundingClientRect();
      // The heading's text, not its box: a style's heading has padding and a rule under it (GitHub's, ATM-706)
      const heading = document.createRange();
      heading.selectNodeContents(el.querySelector('.compmd-page h1')!);
      const h1 = heading.getClientRects()[0];
      // The paragraph's two source lines: the text node's text before and after its soft break
      const text = el.querySelector('.compmd-page > p')!.firstChild as Text;
      const range = (from: number, to: number) => {
        const r = document.createRange();
        r.setStart(text, from);
        r.setEnd(text, to);
        return r.getClientRects()[0];
      };
      const brk = text.data.indexOf('\n');
      const ul = el.querySelector('.compmd-page > ul')!.getBoundingClientRect();
      return {
        title: mid(row(4)) - mid(h1),
        first: mid(row(6)) - mid(range(0, 4)),
        second: mid(row(7)) - mid(range(brk + 1, brk + 5)),
        rows: [row(5), row(8)].map((r) => [r.top, r.bottom]),
        h1Middle: mid(h1),
        paragraphTop: range(0, 4).top,
        ulTop: ul.top,
        nine: row(9).top,
      };
    });
    // Each drawn line's number on its text, the paragraph's second line on its own words
    for (const offset of [place.title, place.first, place.second]) expect(Math.abs(offset)).toBeLessThan(3);
    // A blank line's number between the blocks around it: below the heading's text (its line box), above the paragraph
    expect(place.rows[0][0]).toBeGreaterThan(place.h1Middle);
    expect(place.rows[0][1]).toBeLessThanOrEqual(place.paragraphTop + 1);
    // Line 8's gap ends where the list's first line, 9, starts: its text, inside the list's box
    expect(place.rows[1][1]).toBeLessThanOrEqual(place.nine + 0.5);
    expect(place.nine).toBeGreaterThanOrEqual(place.ulTop - 0.5);
  });

  test('#L in a Markdown document: marks exactly those lines, in the gutter and on their text; scrolls to them', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setDocument(projectDocument('docs/spec.md', MARKDOWN));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    // Line 7 is the paragraph's second line only
    await follow(page, '/projects/fixture/list?doc=docs/spec.md:L7');
    await expect(page.locator('#doc-gutter .marked')).toHaveText(['7']);
    const covered = await page.locator('#doc-viewer').evaluate((el) => {
      const marks = [...el.querySelectorAll('.doc-text-mark')].map((m) => m.getBoundingClientRect());
      const text = el.querySelector('.compmd-page > p')!.firstChild as Text;
      const brk = text.data.indexOf('\n');
      const r = document.createRange();
      r.setStart(text, brk + 1);
      r.setEnd(text, brk + 5);
      const second = r.getClientRects()[0];
      r.setStart(text, 0);
      r.setEnd(text, 4);
      const first = r.getClientRects()[0];
      return { top: marks[0].top - second.top, firstTop: first.top, marksTop: Math.min(...marks.map((m) => m.top)) };
    });
    expect(Math.abs(covered.top)).toBeLessThan(3);
    // Not the paragraph's first line
    expect(covered.marksTop).toBeGreaterThan(covered.firstTop + 5);
    // A range: its lines marked, the blank one between too
    await follow(page, '/projects/fixture/list?doc=docs/spec.md:L7-L9');
    await expect(page.locator('#doc-gutter .marked')).toHaveText(['7', '8', '9']);
    // A line far down (the last of the 40 paragraphs, every other line from 16): the viewer scrolls to it
    await follow(page, '/projects/fixture/list?doc=docs/spec.md:L94');
    await expect(page.locator('#doc-gutter .marked')).toHaveText(['94']);
    await expect(page.locator('#doc-line-mark')).toBeInViewport();
    await expect.poll(() => page.locator('#doc-body').evaluate((el) => el.scrollTop)).toBeGreaterThan(300);
  });

  test('a changed file re-renders where the reader is, not at the top', async ({ page, tasksServer }) => {
    tasksServer.setDocument(codeDoc());
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=src/app.ts');
    await expect(page.locator('#doc-gutter div')).toHaveCount(120);
    await page.locator('#doc-body').evaluate((el) => el.scrollTo({ top: 600 }));
    const before = await page.locator('#doc-body').evaluate((el) => el.scrollTop);
    tasksServer.setDocument(codeDoc(CODE.replace('const line50 = 50;', 'const line50 = 5000;')));
    await expect.poll(() => tasksServer.waitsForChanges).toBeGreaterThan(0);
    tasksServer.changed();
    await expect(page.locator('#doc-viewer .compmd-page code')).toContainText('5000');
    expect(await page.locator('#doc-body').evaluate((el) => el.scrollTop)).toBe(before);
  });

  const PNG = Buffer.from(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=',
    'base64',
  );
  /** Another origin's image (another port: the e2e guard refuses hosts other than localhost), as a site serves it */
  const REMOTE = 'http://localhost:9/badge.png';

  test('a relative image loads from this server’s files route', async ({ page, tasksServer }) => {
    tasksServer.setImage('docs/img/flow.png', 'image/png', PNG);
    tasksServer.setDocument(projectDocument('docs/design.md', '# Design\n\n![the flow](img/flow.png)\n'));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/design.md');
    const img = viewer(page).locator('.compmd-page img');
    await expect(img).toHaveAttribute('src', /api\/v1\/projects\/[^/]+\/files\?path=docs%2Fimg%2Fflow\.png$/);
    await expect.poll(() => img.evaluate((el) => (el as HTMLImageElement).naturalWidth)).toBe(1);
    expect(tasksServer.fileRequests).toEqual(['docs/img/flow.png']);
  });

  // ATM-898: the view resolves every relative image from the document's folder, not only Markdown's own
  test('a relative image by reference and in raw HTML loads too; one leaving the project loads nothing', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setImage('docs/img/flow.png', 'image/png', PNG);
    tasksServer.setImage('logo.png', 'image/png', PNG);
    tasksServer.setDocument(
      projectDocument(
        'docs/design.md',
        '# Design\n\n![by reference][flow]\n\n<img src="../logo.png" alt="raw">\n\n![outside](../../x.png)\n\n' +
          '[flow]: img/flow.png\n',
      ),
    );
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/design.md');
    const img = (alt: string) => viewer(page).locator(`.compmd-page img[alt="${alt}"]`);
    for (const alt of ['by reference', 'raw'])
      await expect.poll(() => img(alt).evaluate((el) => (el as HTMLImageElement).naturalWidth)).toBe(1);
    expect(tasksServer.fileRequests.sort()).toEqual(['docs/img/flow.png', 'logo.png']);
    // Outside the project: nothing asked for, its alt text in its place
    await expect(viewer(page).locator('.compmd-page')).toContainText('outside');
    await expect(img('outside')).toHaveCount(0);
  });

  // ATM-898: task text's relative images too, resolved from the project's root as its links are
  test('a relative image in a task’s description loads from the project’s root', async ({ page, tasksServer }) => {
    tasksServer.setImage('docs/img/flow.png', 'image/png', PNG);
    const project = {
      ...PROJECT,
      tasks: [{ ...PROJECT.tasks[0], description: 'The flow:\n\n![the flow](docs/img/flow.png)\n' }],
    };
    await openDashboard(page, tasksServer, project, { tab: 'list' });
    await page.locator('.task-card[data-id="T-1"] .task-name').click();
    const img = page.locator('#detail-overlay .compmd-page img[alt="the flow"]');
    await expect.poll(() => img.evaluate((el) => (el as HTMLImageElement).naturalWidth)).toBe(1);
    expect(tasksServer.fileRequests).toEqual(['docs/img/flow.png']);
  });

  // ATM-898: the app has no server: the page reads the image through the app's commands, and CompMD shows it from a blob
  test('in the app, a relative image loads through the app’s commands', async ({ page, tasksServer }) => {
    await tasksServer.asApp();
    tasksServer.setImage('docs/img/flow.png', 'image/png', PNG);
    tasksServer.setDocument(projectDocument('docs/design.md', '# Design\n\n![the flow](img/flow.png)\n'));
    tasksServer.use(PROJECT);
    await page.goto('/projects/fixture/documents/docs/design.md');
    const img = page.locator('#doc-page .compmd-page img[alt="the flow"]');
    await expect.poll(() => img.evaluate((el) => (el as HTMLImageElement).naturalWidth)).toBe(1);
    await expect(img).toHaveAttribute('src', /^blob:/);
    expect(tasksServer.fileRequests).toEqual(['docs/img/flow.png']);
    expect(tasksServer.httpRequests.filter((p) => p.includes('/files'))).toEqual([]);
  });

  // ATM-1062 (was ATM-896's question): every origin is allowed, so CompMD's image gate asks the reader nothing
  test('an image from elsewhere shows at once, nothing asked', async ({ page, tasksServer }) => {
    await page.route(REMOTE, (route) => route.fulfill({ contentType: 'image/png', body: PNG }));
    tasksServer.setDocument(projectDocument('docs/design.md', `# Design\n\n![a badge](${REMOTE})\n`));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/design.md');
    const img = viewer(page).locator('.compmd-page img');
    await expect(img).toHaveAttribute('src', REMOTE);
    await expect.poll(() => img.evaluate((el) => (el as HTMLImageElement).naturalWidth)).toBe(1);
    await expect(page.getByRole('dialog').filter({ hasText: 'show images from' })).toHaveCount(0);
  });

  test('a link to the dashboard itself opens here, not in a new tab', async ({ page, tasksServer }) => {
    tasksServer.setDocument(projectDocument('docs/design.md', DESIGN));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    const here = page.url().split('#')[0];
    tasksServer.setDocument(
      projectDocument('docs/index.md', `# Index\n\n[the design](${here}#view=list&doc=docs/design.md)\n`),
    );
    await follow(page, '/projects/fixture/list?doc=docs/index.md');
    const link = viewer(page).locator('.compmd-page a');
    await expect(link).toHaveText('the design');
    await expect(link).not.toHaveAttribute('target', '_blank');
    await link.click();
    await expect(page.locator('#doc-title')).toHaveText('The design');
    expect(page.context().pages()).toHaveLength(1);
    await page.goBack();
    await expect(page.locator('#doc-title')).toHaveText('Index');
  });
});

// T-395: the references that open the viewer (docs/compmd-viewer-design.md V1a–V1c)
test.describe('the document viewer: links that open it', () => {
  const withDescription = (description: string, files: string[] = []) => ({
    meta: { project: 'Docs' },
    tasks: [{ id: 'T-1', name: 'Write the design', phase: 0, type: 'docs', status: 'todo', description, files }],
  });

  async function openTask(page: Page, tasksServer: TasksServer, data: ReturnType<typeof withDescription>) {
    await openDashboard(page, tasksServer, data, { tab: 'list' });
    await page.locator('.task-card[data-id="T-1"] .task-name').click();
    await expect(page.locator('#detail-description .compmd')).toHaveAttribute('data-compmd', 'ready');
  }

  test('a relative link in task text opens the file, at its heading or lines; Back returns to the task', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setDocument(projectDocument('docs/design.md', DESIGN));
    await openTask(page, tasksServer, withDescription('See [the routes](docs/design.md#routes).'));
    const link = page.locator('#detail-description a', { hasText: 'the routes' });
    await expect(link).not.toHaveAttribute('target', '_blank');
    await link.click();
    await expect(page.locator('#doc-title')).toHaveText('The design');
    await expect(viewer(page).locator('.compmd-page h2', { hasText: 'Routes' })).toBeInViewport();
    expect(new URL(page.url()).search).toContain('doc=docs/design.md%23routes');
    await page.locator('#doc-back').click();
    await expect(viewer(page)).toHaveCount(0);
    await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
  });

  test('a link inside a document is resolved from its folder', async ({ page, tasksServer }) => {
    tasksServer.setDocument(projectDocument('docs/a/index.md', '# Index\n\nSee [the model](../model.md).\n'));
    tasksServer.setDocument(projectDocument('docs/model.md', '# The model\n'));
    await openTask(page, tasksServer, withDescription('Start at [the index](docs/a/index.md).'));
    await page.locator('#detail-description a', { hasText: 'the index' }).click();
    await expect(page.locator('#doc-title')).toHaveText('Index');
    await viewer(page).locator('.compmd-page a', { hasText: 'the model' }).click();
    await expect(page.locator('#doc-title')).toHaveText('The model');
    expect(tasksServer.documentRequests).toEqual(['docs/a/index.md', 'docs/model.md']);
    // Back goes to the document before; × closes them both
    await page.locator('#doc-back').click();
    await expect(page.locator('#doc-title')).toHaveText('Index');
  });

  test('every entry of the Files list opens the viewer; a folder stays text', async ({ page, tasksServer }) => {
    tasksServer.setDocument(projectDocument('src/app.ts', 'x\n', { kind: 'code', language: 'ts' }));
    await openTask(page, tasksServer, withDescription('Plain.', ['src/app.ts', 'plugin/assets/']));
    const files = page.locator('.detail-files');
    await expect(files.locator('.file-link')).toHaveText(['src/app.ts']);
    await expect(files).toContainText('plugin/assets/');
    await files.locator('.file-link').click();
    await expect(page.locator('#doc-title')).toHaveText('app.ts');
  });

  test('a link out of the project opens no document; one to another site opens in a new tab', async ({
    page,
    tasksServer,
  }) => {
    await openTask(
      page,
      tasksServer,
      withDescription('[secrets](../../etc/passwd) and [the site](https://example.com).'),
    );
    const description = page.locator('#detail-description');
    // Both are CompMD's links (ATM-896); neither is a document of the project's
    await expect(description.locator('a[href="https://example.com"]')).toHaveAttribute('target', '_blank');
    await expect(description.locator('a[href^="#doc="]')).toHaveCount(0);
    await expect(page.locator('#doc-viewer')).toHaveCount(0);
    expect(tasksServer.documentRequests).toEqual([]);
  });

  // T-391: a reference by its text (https://web.dev/articles/text-fragments)
  const SPEC =
    '# Requirements\n\n| ID | Rule |\n|---|---|\n| SR-2.1 | Sprint states |\n| SR-2.2 | Due dates |\n\n' +
    Array.from({ length: 40 }, (_, i) => `Filler paragraph ${i + 1}.`).join('\n\n') +
    '\n\n## Later\n\nThe last rule is here.\n';
  const highlighted = (page: Page) =>
    page.evaluate(() => {
      const h = (CSS as unknown as { highlights: Map<string, Iterable<Range>> }).highlights.get('atm-doc-fragment');
      return h ? [...h].map((r) => r.toString()) : [];
    });

  test('a text-fragment link opens the document at the text, marked; a click clears the mark', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setDocument(projectDocument('docs/spec.md', SPEC));
    await openTask(page, tasksServer, withDescription('Per [the last rule](docs/spec.md#:~:text=last%20rule).'));
    await page.locator('#detail-description a', { hasText: 'the last rule' }).click();
    await expect(page.locator('#doc-title')).toHaveText('Requirements');
    await expect.poll(() => highlighted(page)).toEqual(['last rule']);
    await expect(viewer(page).locator('.compmd-page p', { hasText: 'The last rule is here.' })).toBeInViewport();
    await page.locator('#doc-body').click({ position: { x: 5, y: 5 } });
    await expect.poll(() => highlighted(page)).toEqual([]);
  });

  test('a requirement written as a link opens its definition; a bare ID stays text', async ({ page, tasksServer }) => {
    tasksServer.setDocument(projectDocument('docs/spec.md', SPEC));
    const data = withDescription('Plain.');
    Object.assign(data.tasks[0], { requirements: ['[SR-2.2](docs/spec.md#:~:text=SR%2D2.2)', 'SR-9'] });
    await openTask(page, tasksServer, data);
    // The card shows the link's text; the details panel the link, one entry a line (T-403)
    await expect(page.locator('.task-card[data-id="T-1"] .req-badge')).toHaveText(['SR-2.2', 'SR-9']);
    const entries = page.locator('#detail-panel .detail-ref');
    await expect(entries).toHaveText(['SR-2.2', 'SR-9'], { useInnerText: true });
    await expect(entries.nth(1).locator('a')).toHaveCount(0);
    const [first, second] = [await entries.nth(0).boundingBox(), await entries.nth(1).boundingBox()];
    expect(second!.y).toBeGreaterThanOrEqual(first!.y + first!.height);
    await entries.nth(0).locator('a').click();
    await expect(page.locator('#doc-title')).toHaveText('Requirements');
    await expect.poll(() => highlighted(page)).toEqual(['SR-2.2']);
  });

  test('text the document doesn’t have: it opens at the top, saying so', async ({ page, tasksServer }) => {
    tasksServer.setDocument(projectDocument('docs/spec.md', SPEC));
    await openTask(page, tasksServer, withDescription('[gone](docs/spec.md#:~:text=no%20such%20rule)'));
    await page.locator('#detail-description a', { hasText: 'gone' }).click();
    await expect(page.locator('#doc-fragment-missing')).toContainText("isn't in this document");
    expect(await page.locator('#doc-body').evaluate((el) => el.scrollTop)).toBe(0);
  });
});

// T-402: the contents, out of the way until wanted
test.describe('the document viewer: contents', () => {
  const LONG =
    '# Guide\n\n' +
    ['Setup', 'Usage', 'Reference']
      .map(
        (s) =>
          `## ${s}\n\n` +
          Array.from({ length: 12 }, (_, i) => `${s} paragraph ${i + 1}.`).join('\n\n') +
          `\n\n### ${s} details\n\nMore.\n`,
      )
      .join('\n');

  async function open(page: Page, tasksServer: TasksServer, text = LONG) {
    tasksServer.setDocument(projectDocument('docs/guide.md', text));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/guide.md');
    await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
  }

  /** How far the contents box is from the document's body's top left corner, the viewer's below its title bar */
  const fromCorner = (page: Page) =>
    page.locator('#doc-viewer').evaluate((el) => {
      const box = el.querySelector('.doc-toc-box')!.getBoundingClientRect();
      const body = el.querySelector('.doc-body')!.getBoundingClientRect();
      return { left: Math.round(box.left - body.left), top: Math.round(box.top - body.top) };
    });

  // ATM-729 (Hakan): the box sat in an 820 px column, inside a style's wider page and over its text
  // In WebKit too (the app's engine): sticky boxes are laid out by the engine's own rules
  test(
    'the contents sit in the viewer’s corner in every document style, as the document scrolls',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await open(page, tasksServer);
      for (const id of ['github', 'docs', 'magazine', 'auto']) {
        await chooseDocuments(page, (p) => p.locator('#doc-style-select').selectOption(id));
        expect(await fromCorner(page), id).toEqual({ left: 6, top: 6 });
        // Left of where the text starts, never over it
        const text = await viewer(page).locator('.compmd-page').first().boundingBox();
        const box = await page.locator('.doc-toc-box').boundingBox();
        expect(box!.x + box!.width, id).toBeLessThanOrEqual(text!.x);
      }
      await viewer(page)
        .locator('.doc-body')
        .evaluate((el) => (el.scrollTop = el.scrollHeight / 2));
      expect(await fromCorner(page)).toEqual({ left: 6, top: 6 });
      // Open, it grows from the corner. The pointer moved there as a person's: the page is wider than the viewer
      // (ATM-983), and Playwright's hover() first scrolls the desk a little sideways, the box with it
      const button = (await page.locator('#doc-toc-button').boundingBox())!;
      await page.mouse.move(button.x + button.width / 2, button.y + button.height / 2);
      await expect(page.locator('.doc-toc-list')).toBeVisible();
      expect(await fromCorner(page)).toEqual({ left: 6, top: 6 });
    },
  );

  test('a faint button; hovering it shows the headings by level; a pick scrolls there and hides the list', async ({
    page,
    tasksServer,
  }) => {
    await open(page, tasksServer);
    const button = page.locator('#doc-toc-button');
    await expect(button).toBeVisible();
    await expect(page.locator('.doc-toc-list')).toBeHidden();
    // In the viewer's top left corner (ATM-729)
    expect(await fromCorner(page)).toEqual({ left: 6, top: 6 });
    await button.hover();
    const entries = page.locator('.doc-toc-list button');
    await expect(entries).toHaveText([
      'Guide',
      'Setup',
      'Setup details',
      'Usage',
      'Usage details',
      'Reference',
      'Reference details',
    ]);
    await expect(entries.nth(2)).toHaveClass(/doc-toc-level-3/);
    await entries.filter({ hasText: /^Reference$/ }).click();
    await expect(page.locator('.doc-toc-list')).toBeHidden();
    await expect(viewer(page).locator('.compmd-page h2', { hasText: 'Reference' })).toBeInViewport();
    // The button stays in view as the document scrolls
    await expect(button).toBeInViewport();
  });

  test('many headings: each entry keeps its height, readable, and the list scrolls to the rest', async ({
    page,
    tasksServer,
  }) => {
    const MANY = Array.from({ length: 60 }, (_, i) => `## Section ${i + 1}\n\nText ${i + 1}.\n`).join('\n');
    await open(page, tasksServer, MANY);
    await page.locator('#doc-toc-button').hover();
    const entries = page.locator('.doc-toc-list button');
    await expect(entries).toHaveCount(60);
    const sizes = await page.locator('.doc-toc-list').evaluate((list) => ({
      heights: [...list.querySelectorAll('button')].map((b) => b.getBoundingClientRect().height),
      scrolls: list.scrollHeight > list.clientHeight,
    }));
    for (const h of sizes.heights) expect(h).toBeGreaterThanOrEqual(20);
    expect(sizes.scrolls).toBe(true);
    await entries.last().scrollIntoViewIfNeeded();
    await expect(entries.last()).toBeInViewport();
  });

  test('the section being read is marked; the keyboard opens and walks the list; Escape closes it first', async ({
    page,
    tasksServer,
  }) => {
    await open(page, tasksServer);
    await viewer(page)
      .locator('.compmd-page h2', { hasText: 'Usage' })
      .evaluate((h) => h.scrollIntoView({ block: 'start' }));
    await page.locator('#doc-toc-button').focus();
    await expect(page.locator('.doc-toc-list .current')).toHaveText('Usage');
    await page.keyboard.press('ArrowDown');
    await expect(page.locator('.doc-toc-list button').first()).toBeFocused();
    await page.keyboard.press('ArrowUp');
    await expect(page.locator('.doc-toc-list button').last()).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(page.locator('.doc-toc-list')).toBeHidden();
    await expect(viewer(page)).toHaveCount(1); // the viewer stays: Escape closed the list
  });

  test('the button grows into the list: moving from it to an entry never leaves it, so it stays open', async ({
    page,
    tasksServer,
  }) => {
    await open(page, tasksServer);
    const b = (await page.locator('#doc-toc-button').boundingBox())!;
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
    await expect(page.locator('#doc-toc')).toHaveClass(/open/);
    const last = page.locator('.doc-toc-list button').last();
    await expect(last).toBeVisible();
    const target = (await last.boundingBox())!;
    // A slow move, in many steps, straight from the button to the last entry
    await page.mouse.move(target.x + 20, target.y + target.height / 2, { steps: 25 });
    await expect(page.locator('#doc-toc')).toHaveClass(/open/);
    await page.mouse.down();
    await page.mouse.up();
    await expect(viewer(page).locator('.compmd-page h3', { hasText: 'Reference details' })).toBeInViewport();
  });

  test('no contents for a document with one heading, or for code', async ({ page, tasksServer }) => {
    await open(page, tasksServer, '# Only one\n\nText.\n');
    await expect(page.locator('#doc-toc-button')).toHaveCount(0);
  });
});

// ATM-896: CompMD's basics, which every document has without importing them, drawn by the sandbox's own code in the
// page (trusted), not in a frame
test.describe('the document viewer: CompMD’s basics', () => {
  const TABS =
    '# Install\n\n::: tabs\n::: tab {label=macOS}\nWith Homebrew.\n::: /tab\n' +
    '::: tab {label=Linux}\nFrom the archive.\n::: /tab\n::: /tabs\n';

  test('tabs render without an import: a tab per label, each showing its own content', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setDocument(projectDocument('docs/install.md', TABS));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/install.md');
    await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
    const page_ = viewer(page).locator('.compmd-page');
    await expect(page_.getByRole('tab', { name: 'macOS' })).toBeVisible();
    await expect(page_.getByText('With Homebrew.')).toBeVisible();
    await expect(page_.getByText('From the archive.')).toBeHidden();
    await page_.getByRole('tab', { name: 'Linux' }).click();
    await expect(page_.getByText('From the archive.')).toBeVisible();
    await expect(page_.getByText('With Homebrew.')).toBeHidden();
    await expect(page_.getByRole('note')).toHaveCount(0);
  });
});

// ATM-1070: the files a document's frontmatter names (its data, the documents it imports) are read through the
// documents route, as the viewer reads the document, and given to CompMD
test.describe('the document viewer: a document’s data files', () => {
  const REPORT =
    '---\nmd:\n  data:\n    - from: ./sales.csv\n      as: sales\n    - from: ../../outside.csv\n      as: out\n---\n' +
    '# Sales\n\n::: each {in=(md.data.sales) as=row}\n- {{row.month}}: {{row.amount}}\n::: /each\n';
  const SALES = 'month,amount\nJan,12\nFeb,15\n';

  test('a CSV it names renders its rows; one leaving the project is never asked for', async ({ page, tasksServer }) => {
    tasksServer.setDocument(projectDocument('docs/report.md', REPORT));
    tasksServer.setDocument(
      projectDocument('docs/sales.csv', SALES, { kind: 'text', document: '```\n' + SALES + '```\n' }),
    );
    const asked: string[] = [];
    page.on('request', (r) => {
      const path = new URL(r.url()).searchParams.get('path');
      if (r.url().includes('/documents?') && path) asked.push(path);
    });
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/report.md');
    await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
    const page_ = viewer(page).locator('.compmd-page');
    await expect(page_.getByText('Jan: 12')).toBeVisible();
    await expect(page_.getByText('Feb: 15')).toBeVisible();
    expect(asked).toContain('docs/sales.csv');
    expect(asked.some((p) => p.includes('outside'))).toBe(false);
  });
});

// ATM-897: a pack a document imports that atm doesn't bundle comes from the registry, through atm's proxy under the
// bundle (`compmd/registry/`), which this test plays (atm-api's own tests cover the proxy itself)
test.describe('the document viewer: packs from the registry', () => {
  /** `files` as npm publishes a pack: a tar of them under `package/`, gzipped */
  function tarball(files: Record<string, string>): Buffer {
    const blocks: Buffer[] = [];
    for (const [path, text] of Object.entries(files)) {
      const content = Buffer.from(text);
      const header = Buffer.alloc(512);
      header.write(`package/${path}`, 0);
      header.write('0000644\0', 100);
      header.write('0000000\0', 108);
      header.write('0000000\0', 116);
      header.write(content.length.toString(8).padStart(11, '0') + '\0', 124);
      header.write('00000000000\0', 136);
      header.write('        ', 148);
      header.write('0', 156);
      header.write('ustar\0' + '00', 257);
      const sum = header.reduce((total, byte) => total + byte, 0);
      header.write(sum.toString(8).padStart(6, '0') + '\0 ', 148);
      blocks.push(header, content, Buffer.alloc((512 - (content.length % 512)) % 512));
    }
    blocks.push(Buffer.alloc(1024));
    return gzipSync(Buffer.concat(blocks));
  }

  const NOTE = {
    'package.json': JSON.stringify({ name: '@e2e/note', version: '1.0.0', compmd: { document: './index.comp.md' } }),
    'index.comp.md':
      '---\nmd:\n  export:\n    pack: "@e2e/note"\n    version: "1.0.0"\n    names: [note]\n---\n\n' +
      '```compmd component=note\ndoc: A note.\nslots:\n  default:\n    doc: What the note says.\n---\n' +
      '**Note from the registry**\n\n{{md.slot}}\n```\n',
  };
  const DOC =
    '---\nmd:\n  import:\n    - from: "@e2e/note@1"\n      names: [note]\n---\n# Quay\n\n::: note\nThe boats come in at dusk.\n::: /note\n';

  /** atm's proxy, played: the pack's metadata with its tarball on the proxy, and the tarball; `asked` records it */
  async function proxy(page: Page, answer: 'pack' | 'none' | 'down', asked: string[]) {
    const tgz = tarball(NOTE);
    const integrity = `sha512-${createHash('sha512').update(tgz).digest('base64')}`;
    await page.route(/\/compmd\/registry\//, (route) => {
      const url = route.request().url();
      asked.push(url.slice(url.indexOf('/compmd/registry/') + '/compmd/registry/'.length));
      if (answer === 'down') return route.fulfill({ status: 502, body: 'Bad gateway' });
      if (answer === 'none') return route.fulfill({ status: 404, body: 'Not found' });
      if (url.includes('/-/tarball/')) return route.fulfill({ contentType: 'application/octet-stream', body: tgz });
      const base = url.slice(0, url.indexOf('/compmd/registry/') + '/compmd/registry/'.length);
      return route.fulfill({
        contentType: 'application/vnd.npm.install-v1+json',
        body: JSON.stringify({
          name: '@e2e/note',
          'dist-tags': { latest: '1.0.0' },
          versions: {
            '1.0.0': {
              name: '@e2e/note',
              version: '1.0.0',
              dist: { tarball: `${base}-/tarball/@e2e/note/1.0.0`, integrity, unpackedSize: 400 },
            },
          },
        }),
      });
    });
  }

  async function open(page: Page, tasksServer: TasksServer) {
    tasksServer.setDocument(projectDocument('docs/quay.md', DOC));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/quay.md');
    await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
  }

  test('a pack atm doesn’t bundle renders, fetched through atm’s proxy', async ({ page, tasksServer }) => {
    const asked: string[] = [];
    await proxy(page, 'pack', asked);
    await open(page, tasksServer);
    const shown = viewer(page).locator('.compmd-page');
    await expect(shown.locator('strong', { hasText: 'Note from the registry' })).toBeVisible();
    await expect(shown).toContainText('The boats come in at dusk.');
    await expect(shown).not.toContainText('{{');
    expect(asked.some((path) => path.includes('-/tarball/@e2e/note/1.0.0'))).toBe(true);
  });

  for (const [answer, why] of [
    ['none', 'the registry hasn’t it'],
    ['down', 'the registry can’t be reached'],
  ] as const) {
    test(`when ${why}, its uses show their fallback text`, async ({ page, tasksServer }) => {
      await proxy(page, answer, []);
      await open(page, tasksServer);
      await expect(viewer(page).locator('.compmd-page')).toContainText('The boats come in at dusk.');
      await expect(viewer(page).locator('.compmd-page')).not.toContainText('Note from the registry');
    });
  }
});

// ATM-618: a table's columns as wide as their words, never squeezed to a letter a line while another takes the space
test.describe('the document viewer: tables', () => {
  const SENTENCE =
    'A long sentence that goes on and on about what the row means, so that its column wants most of the width there is.';
  const TABLE =
    '# Words\n\n| ID | Word | Meaning |\n|---|---|---|\n' +
    ['Supercalifragilistic', 'Antidisestablishment', 'Pneumonoultramicroscopicsilicovolcanoconiosis']
      .map((word, i) => `| ${i + 1} | ${word} | ${SENTENCE} |`)
      .join('\n') +
    '\n';

  /** Per column, how many lines each of its cells' text takes */
  const linesPerColumn = (page: Page) =>
    viewer(page)
      .locator('.compmd-page table')
      .evaluate((table) =>
        [0, 1, 2].map((col) =>
          [...table.querySelectorAll('tbody tr')].map((row) => {
            const cell = row.children[col];
            const range = document.createRange();
            range.selectNodeContents(cell);
            const tops = new Set([...range.getClientRects()].map((r) => Math.round(r.top)));
            return tops.size;
          }),
        ),
      );

  test('each word stays whole on one line; the long column wraps at its words', async ({ page, tasksServer }) => {
    tasksServer.setDocument(projectDocument('docs/words.md', TABLE));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/words.md');
    await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
    const [ids, words, meanings] = await linesPerColumn(page);
    expect(ids).toEqual([1, 1, 1]);
    expect(words).toEqual([1, 1, 1]);
    // The sentence takes the rest, wrapped
    expect(Math.min(...meanings)).toBeGreaterThan(1);
  });

  // ATM-983: the page keeps its paper's width in a narrow window, so the desk scrolls sideways, not the table
  test('a viewer narrower than the page: the desk scrolls sideways, the table and its words whole', async ({
    page,
    tasksServer,
  }) => {
    await page.setViewportSize({ width: 360, height: 700 });
    tasksServer.setDocument(projectDocument('docs/words.md', TABLE));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/words.md');
    await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
    const [, words] = await linesPerColumn(page);
    expect(words).toEqual([1, 1, 1]);
    const desk = viewer(page).locator('#doc-body');
    expect(await desk.evaluate((d) => d.scrollWidth > d.clientWidth)).toBe(true);
    // The viewer itself is no wider than the window
    expect((await viewer(page).boundingBox())!.width).toBeLessThanOrEqual(360);
  });
});

// ATM-806 (docs/tab-focused-layout-design.md §5.3): a document's own page, /projects/<id>/documents/<path>, the
// viewer's parts at the page's width
test.describe('a document’s page', () => {
  const docPage = (page: Page) => page.locator('#doc-page');
  const CODE = Array.from({ length: 120 }, (_, i) => `const line${i + 1} = ${i + 1};`).join('\n') + '\n';

  test('opens at its address: the document as the viewer shows it, in the page, with nothing to move or close', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setDocument(projectDocument('docs/design.md', DESIGN));
    tasksServer.use(PROJECT);
    await page.goto('/projects/fixture/documents/docs/design.md');
    await expect(docPage(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
    await expect(docPage(page)).toHaveAttribute('role', 'region');
    await expect(docPage(page).locator('#doc-title')).toHaveText('The design');
    await expect(docPage(page).locator('#doc-path')).toHaveText('docs/design.md');
    await expect(docPage(page).locator('.compmd-page h2')).toHaveText('Routes');
    // A page, not a window: no Back, ×, grip or floating viewer
    await expect(docPage(page).locator('#doc-back, #doc-close, #doc-grip')).toHaveCount(0);
    await expect(viewer(page)).toHaveCount(0);
    expect((await docPage(page).boundingBox())!.width).toBeGreaterThan(800);
    // Escape leaves it where it is
    await page.keyboard.press('Escape');
    await expect(docPage(page)).toBeVisible();
  });

  test('the viewer links to it; Back returns to where it was opened from', async ({ page, tasksServer }) => {
    await openWithDocument(page, tasksServer);
    const link = viewer(page).locator('#doc-open-page');
    await expect(link).toHaveAttribute('href', '/projects/fixture/documents/docs/design.md');
    await link.click();
    await expect(docPage(page).locator('#doc-title')).toHaveText('The design');
    await expect(viewer(page)).toHaveCount(0);
    expect(addressOf(page)).toBe('/projects/fixture/documents/docs/design.md');
    await page.goBack();
    await expect(docPage(page)).toHaveCount(0);
    await expect(viewer(page).locator('#doc-title')).toHaveText('The design');
  });

  test('a link to lines opens the page at them, marked', async ({ page, tasksServer }) => {
    tasksServer.setDocument(
      projectDocument('src/app.ts', CODE, {
        kind: 'code',
        language: 'ts',
        document: '```ts\n' + CODE + '```\n',
        line_offset: 1,
        lines: 120,
      }),
    );
    tasksServer.use(PROJECT);
    await page.goto('/projects/fixture/documents/src/app.ts:L40-L42');
    await expect(docPage(page).locator('#doc-path')).toHaveText('src/app.ts · lines 40–42');
    await expect(docPage(page).locator('#doc-gutter .marked')).toHaveText(['40', '41', '42']);
    await expect(docPage(page).locator('#doc-line-mark')).toBeInViewport();
  });

  // Hakan, CR-228: tab-focused, a gray desk showed around the page, the line numbers inside it
  test('tab-focused: the document is the tab’s content, edge to edge under the title bar, on no desk', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.setDocument(projectDocument('docs/design.md', DESIGN));
    tasksServer.use(PROJECT);
    await page.goto('/projects/fixture/documents/docs/design.md');
    await expect(docPage(page).locator('.doc-body')).toBeVisible();
    const look = await page.evaluate(() => {
      const viewer = document.querySelector<HTMLElement>('#doc-page')!;
      const box = viewer.getBoundingClientRect();
      const bar = document.querySelector('#app-titlebar')!.getBoundingClientRect();
      const main = document.querySelector('#app-main')!.getBoundingClientRect();
      const page = getComputedStyle(viewer).getPropertyValue('--doc-page').trim();
      const probe = document.createElement('span');
      probe.style.color = page;
      document.body.append(probe);
      const pageColor = getComputedStyle(probe).color;
      probe.remove();
      return {
        top: Math.round(box.top - bar.bottom),
        left: Math.round(box.left - main.left),
        right: Math.round(main.right - box.right),
        border: getComputedStyle(viewer).borderTopWidth,
        desk: getComputedStyle(viewer.querySelector('.doc-body')!).backgroundColor,
        pageColor,
      };
    });
    expect(look.top).toBe(0);
    // Out of the window's side padding, to the content area's edges (the padding is the main area's own)
    expect(look.left).toBeLessThanOrEqual(-20);
    expect(look.right).toBeLessThanOrEqual(-20);
    expect(look.border).toBe('0px');
    expect(look.desk).toBe(look.pageColor);
  });
});

// ATM-864 (IN-21): zoom in and out on the document, 50% to 200%, by the title bar's buttons or ⌘+ / ⌘− / ⌘0; the
// text scales and reflows, the chrome keeps its size, each line's number stays beside its text; kept per viewer. In
// WebKit too, the app's engine on macOS, as CSS zoom and the line measurements could differ there
test.describe('the document viewer: zoom', { tag: '@webkit' }, () => {
  const LONG = 'word '.repeat(60).trim();
  const TEXT = `# The design\n\n${LONG}\n\n## Routes\n\nOne route.\n`;
  const CODE = Array.from({ length: 60 }, (_, i) => `const line${i + 1} = ${i + 1};`).join('\n') + '\n';
  const level = (page: Page) => page.locator('#doc-zoom-level');
  /** How tall the paragraph's text is drawn, and the title's own size */
  const sizes = (page: Page) =>
    page.locator('.doc-viewer').evaluate((el) => ({
      paragraph: el.querySelector('.compmd-page p')!.getBoundingClientRect().height,
      width: el.querySelector('.compmd-page p')!.getBoundingClientRect().width,
      title: parseFloat(getComputedStyle(el.querySelector('#doc-title')!).fontSize),
    }));
  /** How far the last line's number is from its text, in pixels */
  const offBy = (page: Page) =>
    page.locator('.doc-viewer').evaluate((el) => {
      const rows = el.querySelectorAll('.doc-gutter-lines div:not(.blank)');
      const number = rows[rows.length - 1]?.getBoundingClientRect();
      const text = [...el.querySelectorAll('.compmd-page p')].pop()?.getBoundingClientRect();
      return number && text ? Math.abs(number.top + number.height / 2 - (text.top + text.height / 2)) : 99;
    });

  test('the buttons and keys zoom the page as a whole, its lines as at 100%; the chrome keeps its size; kept', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setDocument(projectDocument('docs/design.md', TEXT));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/design.md');
    await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
    await expect(level(page)).toHaveText('100%');
    const before = await sizes(page);
    await page.locator('#doc-zoom-in').click();
    await page.locator('#doc-zoom-in').click();
    await page.locator('#doc-zoom-in').click();
    await expect(level(page)).toHaveText('150%');
    // The paragraph half as large again both ways: the same lines, drawn larger (no reflow, as a print layout
    // zooms); the title as it was
    await expect.poll(async () => (await sizes(page)).width / before.width).toBeCloseTo(1.5, 1);
    const after = await sizes(page);
    expect(after.paragraph / before.paragraph).toBeCloseTo(1.5, 1);
    expect(after.title).toBe(before.title);
    // The margin's numbers drawn with the page, beside their text
    await expect.poll(() => offBy(page)).toBeLessThan(6);
    // Wider than the viewer: it scrolls sideways
    expect(await page.locator('#doc-body').evaluate((el) => el.scrollWidth > el.clientWidth + 10)).toBe(true);
    // The keys, with the focus in the document
    await page.locator('#doc-body').click();
    await page.keyboard.press('ControlOrMeta+Minus');
    await expect(level(page)).toHaveText('125%');
    await page.keyboard.press('ControlOrMeta+0');
    await expect(level(page)).toHaveText('100%');
    await page.keyboard.press('ControlOrMeta+Equal');
    await expect(level(page)).toHaveText('110%');
    // Kept for the next time the viewer opens
    await page.reload();
    await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
    await expect(level(page)).toHaveText('110%');
    // The level resets on a click
    await level(page).click();
    await expect(level(page)).toHaveText('100%');
  });

  test('smaller, every line’s number still beside its text; a code file’s gutter beside its lines', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setDocument(projectDocument('docs/design.md', TEXT));
    await openDashboard(page, tasksServer, PROJECT, { tab: 'list' });
    await follow(page, '/projects/fixture/list?doc=docs/design.md');
    await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
    for (let i = 0; i < 4; i++) await page.locator('#doc-zoom-out').click();
    await expect(level(page)).toHaveText('67%');
    await expect.poll(() => offBy(page)).toBeLessThan(4);
    await page.locator('#doc-zoom-out').click();
    await expect(level(page)).toHaveText('50%');
    await expect(page.locator('#doc-zoom-out')).toBeDisabled();
    // A code file at 175%: the gutter as tall as the code, each number beside its line
    tasksServer.setDocument(
      projectDocument('src/app.ts', CODE, {
        kind: 'code',
        language: 'ts',
        document: '```ts\n' + CODE + '```\n',
        line_offset: 1,
        lines: 60,
      }),
    );
    await follow(page, '/projects/fixture/list?doc=src/app.ts');
    await expect(page.locator('#doc-gutter div')).toHaveCount(60);
    await page.locator('#doc-zoom-level').click();
    for (let i = 0; i < 4; i++) await page.locator('#doc-zoom-in').click();
    await expect(level(page)).toHaveText('175%');
    await expect
      .poll(() =>
        viewer(page).evaluate((el) => {
          const g = el.querySelector('#doc-gutter')!.getBoundingClientRect();
          const code = el.querySelector('.compmd-page pre code')!.getBoundingClientRect();
          return Math.max(Math.abs(g.top - code.top), Math.abs(g.height - code.height));
        }),
      )
      .toBeLessThan(3);
  });

  test('a document’s page zooms on its own, its level kept apart from the window’s', async ({ page, tasksServer }) => {
    tasksServer.setDocument(projectDocument('docs/design.md', TEXT));
    tasksServer.use(PROJECT);
    await page.goto('/projects/fixture/documents/docs/design.md');
    const docPage = page.locator('#doc-page');
    await expect(docPage.locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
    await expect(level(page)).toHaveText('100%');
    await page.keyboard.press('ControlOrMeta+Equal');
    await page.keyboard.press('ControlOrMeta+Equal');
    await expect(level(page)).toHaveText('125%');
    await expect.poll(() => offBy(page)).toBeLessThan(4);
    await page.reload();
    await expect(docPage.locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
    await expect(level(page)).toHaveText('125%');
    // The window keeps its own
    await follow(page, '/projects/fixture/list?doc=docs/design.md');
    await expect(viewer(page).locator('.compmd')).toHaveAttribute('data-compmd', 'ready');
    await expect(viewer(page).locator('#doc-zoom-level')).toHaveText('100%');
  });

  /** The page's drawn box, and the viewer's room for it (the body inside its padding) */
  const boxes = (page: Page) =>
    page.locator('#doc-body').evaluate((body) => {
      const style = getComputedStyle(body);
      const paper = body.querySelector('.doc-page')!.getBoundingClientRect();
      return {
        page: { width: paper.width, height: paper.height },
        room: {
          width: body.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight),
          height: body.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom),
        },
      };
    });

  test('Fit width fills the viewer’s width, Fit page shows the whole page; a level lets go of them', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setDocument(projectDocument('docs/design.md', TEXT));
    tasksServer.use(PROJECT);
    await page.setViewportSize({ width: 1900, height: 900 });
    await page.goto('/projects/fixture/documents/docs/design.md');
    await expect(page.locator('#doc-page .compmd')).toHaveAttribute('data-compmd', 'ready');
    // At 100% the paper keeps its own width, narrower than the viewer
    const start = await boxes(page);
    expect(start.page.width).toBeLessThan(start.room.width - 40);
    await page.locator('#doc-zoom-fit-width').click();
    await expect(page.locator('#doc-zoom-fit-width')).toHaveAttribute('aria-pressed', 'true');
    await expect.poll(async () => (await boxes(page)).page.width).toBeGreaterThan(start.room.width - 12);
    const fitted = await boxes(page);
    expect(fitted.page.width).toBeLessThanOrEqual(fitted.room.width + 1);
    expect(parseInt((await level(page).textContent()) ?? '0', 10)).toBeGreaterThan(100);
    // The whole page: no taller and no wider than the viewer
    await page.locator('#doc-zoom-fit-page').click();
    await expect(page.locator('#doc-zoom-fit-width')).toHaveAttribute('aria-pressed', 'false');
    await expect
      .poll(async () => {
        const b = await boxes(page);
        return b.page.height <= b.room.height + 1 && b.page.width <= b.room.width + 1;
      })
      .toBe(true);
    // Kept after a reload, and followed as the window changes size
    await page.reload();
    await expect(page.locator('#doc-page .compmd')).toHaveAttribute('data-compmd', 'ready');
    await expect(page.locator('#doc-zoom-fit-page')).toHaveAttribute('aria-pressed', 'true');
    await page.locator('#doc-zoom-fit-width').click();
    await page.setViewportSize({ width: 1500, height: 900 });
    await expect
      .poll(async () => {
        const b = await boxes(page);
        return Math.abs(b.page.width - b.room.width) < 12;
      })
      .toBe(true);
    // ⌘0: back to 100%, no fit
    await page.locator('#doc-body').click({ position: { x: 5, y: 5 } });
    await page.keyboard.press('ControlOrMeta+0');
    await expect(level(page)).toHaveText('100%');
    await expect(page.locator('#doc-zoom-fit-width')).toHaveAttribute('aria-pressed', 'false');
  });

  test('a page larger than the viewer pans by a drag on the desk around it', async ({ page, tasksServer }) => {
    tasksServer.setDocument(projectDocument('docs/design.md', TEXT));
    tasksServer.use(PROJECT);
    await page.goto('/projects/fixture/documents/docs/design.md');
    await expect(page.locator('#doc-page .compmd')).toHaveAttribute('data-compmd', 'ready');
    for (let i = 0; i < 5; i++) await page.locator('#doc-zoom-in').click();
    await expect(level(page)).toHaveText('200%');
    const body = page.locator('#doc-body');
    await expect.poll(() => body.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeGreaterThan(150);
    const at = (await body.boundingBox())!;
    // The desk: the body's own padding above the page
    await page.mouse.move(at.x + at.width / 2, at.y + 6);
    await page.mouse.down();
    await page.mouse.move(at.x + at.width / 2 - 120, at.y + 6, { steps: 4 });
    await page.mouse.up();
    await expect.poll(() => body.evaluate((el) => el.scrollLeft)).toBeGreaterThan(100);
  });
});
