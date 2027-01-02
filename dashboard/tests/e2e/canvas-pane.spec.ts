import type { Page } from '@playwright/test';
import { expect, openDashboard, projectDocument, test, type TasksServer } from './helpers';

const RECENTLY = new Date(Date.now() - 60 * 60_000).toISOString();

const header = {
  id: 'r2',
  reference: 'CR-2',
  number: 2,
  title: 'Review 2',
  status: 'waiting',
  tasks: ['T-001'],
  author: 'claude:a',
  reviewers: [],
  created: RECENTLY,
  updated: RECENTLY,
};

function longReview(count: number, added: number) {
  return Array.from({ length: count }, (_, i) => {
    const path = `src/f${String(i).padStart(3, '0')}.rs`;
    const body = Array.from({ length: added }, (_, n) => `let value_${n} = "${'x'.repeat(n % 5 === 0 ? 160 : 24)}";`);
    const patch =
      `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1,3 +1,${added + 3} @@\n line 1\n line 2\n line 3\n` +
      body.map((l) => `+${l}`).join('\n') +
      '\n';
    return { path, patch, text: ['line 1', 'line 2', 'line 3', ...body].join('\n') + '\n' };
  });
}

function changeAfterUnchanged(unchanged: number) {
  const path = 'src/f000.rs';
  const lines = Array.from({ length: unchanged + 6 }, (_, i) => `line ${i + 1}`);
  const at = unchanged + 1;
  const patch =
    `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -${at},3 +${at},3 @@\n` +
    ` line ${at}\n-old ${at + 1}\n+line ${at + 1}\n line ${at + 2}\n`;
  return [{ path, patch, text: lines.join('\n') + '\n' }];
}

async function openCanvas(page: Page, tasksServer: TasksServer, files: ReturnType<typeof longReview>, wrap = false) {
  await page.addInitScript(
    ([wrapped]) => {
      localStorage.setItem('atm-review-layout', JSON.stringify({ canvas: true, mode: 'unified', wrap: wrapped }));
      sessionStorage.setItem('atm-review-sidebars:r2', '[]');
    },
    [wrap],
  );
  tasksServer.setReviews({
    reviews: [{ review: header, branch: 'dev/1', chains: 0, open: 0, needs_you: true }],
    you: 'Ana',
  });
  tasksServer.setReview('CR-2', {
    review: header,
    summary: 'Many files.',
    branch: 'dev/1',
    rounds: [{ number: 1, kind: { kind: 'range', base: 'base1', head: 'head1' }, files: [], by: 'claude:a', at: '' }],
    chains: [],
    view: {
      round: 1,
      against: null,
      files: files.map((f) => ({
        path: f.path,
        old_path: f.path,
        status: 'modified',
        binary: false,
        patch: f.patch,
        before: 'base1',
        after: 'head1',
      })),
    },
    needs_you: true,
    you: 'Ana',
  });
  for (const f of files) {
    tasksServer.setRevisionDocument('head1', projectDocument(f.path, f.text, { kind: 'code', language: 'rust' }));
    tasksServer.setRevisionDocument('base1', projectDocument(f.path, 'line 1\nline 2\nline 3\n', { kind: 'code' }));
  }
  await openDashboard(page, tasksServer, 'standard', { tab: 'reviews' });
  await page.goto(`/projects/${tasksServer.projectId}/reviews/CR-2`);
  await expect(page.locator('.canvas-pane canvas')).toBeVisible();
}

const place = (page: Page) => page.locator('.canvas-pane').getAttribute('data-place');

test.describe('the canvas pane (ATM-1492)', { tag: '@webkit' }, () => {
  test('opens at the first file, scrolls with the wheel and the keys, and stops at the start and the end', async ({
    page,
    tasksServer,
  }) => {
    await openCanvas(page, tasksServer, longReview(30, 40));
    await expect.poll(() => place(page)).toBe('src/f000.rs#head 0');
    const pane = page.locator('.canvas-pane');
    const box = (await pane.boundingBox())!;
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.wheel(0, 1000);
    await expect.poll(() => place(page)).not.toBe('src/f000.rs#head 0');
    await page.screenshot({ path: test.info().outputPath('scrolled.png') });
    await pane.focus();
    await page.keyboard.press('End');
    await expect.poll(() => place(page)).toMatch(/^src\/f029\.rs#/);
    await page.keyboard.press('Home');
    await expect.poll(() => place(page)).toBe('src/f000.rs#head 0');
  });

  test('wrapped, a long line takes as many rows as it fills', async ({ page, tasksServer }) => {
    await openCanvas(page, tasksServer, longReview(3, 40), true);
    await expect.poll(() => place(page)).toBe('src/f000.rs#head 0');
    await page.screenshot({ path: test.info().outputPath('wrapped.png') });
  });

  const HEAD = 36;
  const ROW = 20;
  const rowY = (line: number) => HEAD + (line - 1) * ROW + ROW / 2;

  for (const wrap of [false, true]) {
    test(`${wrap ? 'wrapped, ' : ''}a press and a drag pick lines, and the + opens a comment on them with no line moving`, async ({
      page,
      tasksServer,
    }) => {
      await openCanvas(page, tasksServer, longReview(3, 40), wrap);
      const pane = page.locator('.canvas-pane');
      const box = (await pane.boundingBox())!;
      await page.mouse.move(box.x + 200, box.y + rowY(1));
      await page.mouse.down();
      await page.mouse.move(box.x + 200, box.y + rowY(4), { steps: 4 });
      await page.mouse.up();
      await expect(pane).toHaveAttribute('data-picked', 'new 1-4');
      await expect.poll(() => place(page)).toBe(`src/f000.rs#n1 ${HEAD}`);
      await page.locator('.canvas-plus').click();
      await expect(page.locator('#review-threads .new-thread')).toBeVisible();
      await expect.poll(() => place(page)).toBe(`src/f000.rs#n1 ${HEAD}`);
      await page.screenshot({ path: test.info().outputPath('picked.png') });
    });
  }

  test('a fold above the line read opens upward, the line read staying where it is', async ({ page, tasksServer }) => {
    await openCanvas(page, tasksServer, [...changeAfterUnchanged(60), ...longReview(3, 40).slice(1)]);
    const FOLD = 24;
    await expect.poll(() => place(page)).toBe('src/f000.rs#head 0');
    const box = (await page.locator('.canvas-pane').boundingBox())!;
    await page.mouse.click(box.x + 200, box.y + HEAD + FOLD / 2);
    await expect.poll(() => place(page)).toBe(`src/f000.rs#n61 ${HEAD + FOLD}`);
    await page.mouse.wheel(0, -ROW * 3);
    await expect.poll(() => place(page)).toBe('src/f000.rs#n55 0');
  });

  test('a jump to a file puts its head at the top, and the files coming above it move it not', async ({
    page,
    tasksServer,
  }) => {
    await openCanvas(page, tasksServer, longReview(30, 40));
    await page.locator('.review-files li', { hasText: 'f020.rs' }).click();
    await expect.poll(() => place(page)).toBe('src/f020.rs#head 0');
    await expect
      .poll(() => tasksServer.documentRequests.filter((r) => r.endsWith('@head1')).length)
      .toBeGreaterThanOrEqual(30);
    await expect.poll(() => place(page)).toBe('src/f020.rs#head 0');
    await page.locator('.review-files li', { hasText: 'f005.rs' }).click();
    await expect.poll(() => place(page)).toBe('src/f005.rs#head 0');
  });

  test('a drag past the bottom edge scrolls and picks on to its file’s last line', async ({ page, tasksServer }) => {
    await openCanvas(page, tasksServer, longReview(3, 40));
    const pane = page.locator('.canvas-pane');
    const box = (await pane.boundingBox())!;
    await page.mouse.move(box.x + 200, box.y + rowY(1));
    await page.mouse.down();
    await page.mouse.move(box.x + 200, box.y + box.height + 60, { steps: 4 });
    await expect(pane).toHaveAttribute('data-picked', 'new 1-43');
    await page.mouse.up();
    await expect.poll(() => place(page)).not.toBe(`src/f000.rs#n1 ${HEAD}`);
  });
});
