import type { Page } from '@playwright/test';
import { commandKey, expect, openDashboard, projectDocument, test, type TasksServer } from './helpers';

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

function added(path: string, lines: string[]) {
  const patch =
    `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -0,0 +1,${lines.length} @@\n` +
    lines.map((l) => `+${l}`).join('\n') +
    '\n';
  return { path, patch, text: lines.join('\n') + '\n' };
}

function changedParagraphs(path: string, count: number, changed: number[], word: string, worded: number[]) {
  const paragraph = (k: number) => `Paragraph ${k} of the notes${worded.includes(k) ? `, with the ${word}` : ''}.`;
  const lines = Array.from({ length: count }, (_, i) => [paragraph(i + 1), '']).flat();
  const hunk = (k: number) => {
    const at = 2 * k - 1;
    const context = (from: number, to: number) => lines.slice(from - 1, to).map((l) => ` ${l}`);
    return [
      `@@ -${at - 3},7 +${at - 3},7 @@`,
      ...context(at - 3, at - 1),
      `-Paragraph ${k} as it was.`,
      `+${lines[at - 1]}`,
      ...context(at + 1, at + 3),
    ].join('\n');
  };
  const patch = `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n${changed.map(hunk).join('\n')}\n`;
  return { path, patch, text: lines.join('\n') + '\n' };
}

const TEXT_A = ['fn main() {', '\tlet x = 1;', `let long = "${'y'.repeat(150)}";`, '}'];
const TEXT_B = ['alpha', 'beta'];
const twoFiles = () => [added('src/a.rs', TEXT_A), added('src/b.rs', TEXT_B)];

async function copied(page: Page): Promise<string> {
  await page.evaluate(() => {
    window.addEventListener(
      'copy',
      (e) => document.body.setAttribute('data-copied', e.clipboardData?.getData('text/plain') ?? ''),
      { once: true },
    );
  });
  await page.keyboard.press('ControlOrMeta+C');
  await expect(page.locator('body')).toHaveAttribute('data-copied', /./s);
  return (await page.locator('body').getAttribute('data-copied')) ?? '';
}

type ReviewedFile = {
  path: string;
  patch: string;
  text: string;
  binary?: { before: string | null; after: string | null };
};

async function openCanvas(
  page: Page,
  tasksServer: TasksServer,
  files: readonly ReviewedFile[],
  wrap = false,
  query = '',
  view: 'source' | 'rendered' = 'source',
  canvas = true,
  {
    chains = [],
    annotate = false,
    mode = 'unified',
  }: { chains?: unknown[]; annotate?: boolean; mode?: 'unified' | 'split' } = {},
) {
  await page.addInitScript(
    ([wrapped, shown, drawn, annotated, layout]) => {
      localStorage.setItem(
        'atm-review-layout',
        JSON.stringify({ canvas: drawn, mode: layout, wrap: wrapped, view: shown, annotate: annotated }),
      );
      sessionStorage.setItem('atm-review-sidebars:r2', '[]');
    },
    [wrap, view, canvas, annotate, mode] as const,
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
    chains,
    view: {
      round: 1,
      against: null,
      files: files.map((f) => ({
        path: f.path,
        old_path: f.path,
        status: 'modified',
        binary: !!f.binary,
        patch: f.patch,
        before: f.binary ? f.binary.before : 'base1',
        after: f.binary ? f.binary.after : 'head1',
        annotated_at: f.binary ? null : 'head1',
      })),
    },
    needs_you: true,
    you: 'Ana',
  });
  for (const f of files) {
    if (f.binary) continue;
    const kind = f.path.endsWith('.md') ? { kind: 'markdown' } : { kind: 'code', language: 'rust' };
    tasksServer.setRevisionDocument('head1', projectDocument(f.path, f.text, kind));
    tasksServer.setRevisionDocument('base1', projectDocument(f.path, 'line 1\nline 2\nline 3\n', { kind: 'code' }));
  }
  await openDashboard(page, tasksServer, 'standard', { tab: 'reviews' });
  await page.goto(`/projects/${tasksServer.projectId}/reviews/CR-2${query}`);
  await expect(page.locator(canvas ? '.canvas-pane canvas' : '.review-file-card').first()).toBeVisible();
}

const place = (page: Page) => page.locator('.canvas-pane').getAttribute('data-place');
const loaded = (page: Page) => expect(page.locator('.canvas-pane')).toHaveAttribute('data-pending', '0');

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

  const HEAD = 36;
  const ROW = 20;
  const rowY = (line: number) => HEAD + (line - 1) * ROW + ROW / 2;

  for (const wrap of [true, false]) {
    test(`${wrap ? 'wrapped, a long line takes as many rows as it fills' : 'unwrapped, a long line takes one row'}`, async ({
      page,
      tasksServer,
    }) => {
      await openCanvas(page, tasksServer, longReview(3, 40), wrap);
      await loaded(page);
      await expect.poll(() => place(page)).toBe('src/f000.rs#head 0');
      const box = (await page.locator('.canvas-pane').boundingBox())!;
      await page.mouse.click(box.x + 40, box.y + rowY(5));
      await expect(page.locator('.canvas-pane')).toHaveAttribute('data-picked', wrap ? 'new 4-4' : 'new 5-5');
      await page.screenshot({ path: test.info().outputPath('wrapped.png') });
    });
  }

  for (const wrap of [false, true]) {
    test(`${wrap ? 'wrapped, ' : ''}a press and a drag pick lines, and the + opens a comment on them with no line moving`, async ({
      page,
      tasksServer,
    }) => {
      await openCanvas(page, tasksServer, longReview(3, 40), wrap);
      await loaded(page);
      const pane = page.locator('.canvas-pane');
      const box = (await pane.boundingBox())!;
      await page.mouse.move(box.x + 40, box.y + rowY(1));
      await page.mouse.down();
      await page.mouse.move(box.x + 40, box.y + rowY(4), { steps: 4 });
      await page.mouse.up();
      await expect(pane).toHaveAttribute('data-picked', 'new 1-4');
      await expect.poll(() => place(page)).toBe(`src/f000.rs#n1 ${HEAD}`);
      await page.locator('.canvas-plus').click();
      await expect(page.locator('#review-threads .new-thread')).toBeVisible();
      await expect.poll(() => place(page)).toBe(`src/f000.rs#n1 ${HEAD}`);
      await page.screenshot({ path: test.info().outputPath('picked.png') });
    });
  }

  test('a second pick below and then above a scrolled one moves nothing', async ({ page, tasksServer }) => {
    await openCanvas(page, tasksServer, longReview(3, 40));
    await loaded(page);
    const pane = page.locator('.canvas-pane');
    const box = (await pane.boundingBox())!;
    await page.mouse.move(box.x + 40, box.y + rowY(1));
    await page.mouse.down();
    await page.mouse.move(box.x + 40, box.y + rowY(2));
    await page.mouse.up();
    await expect(pane).toHaveAttribute('data-picked', 'new 1-2');
    await page.mouse.wheel(0, 410);
    await expect.poll(() => place(page)).not.toBe(`src/f000.rs#n1 ${HEAD}`);
    await page.mouse.click(box.x + 40, box.y + 20);
    await expect(pane).toHaveAttribute('data-picked', 'new 1-2');
    for (const y of [box.height - 100, 60]) {
      const before = await pane.getAttribute('data-above');
      await page.mouse.click(box.x + 40, box.y + y);
      await expect(pane).toHaveAttribute('data-picked', /^new (\d+)-\1$/);
      expect(await pane.getAttribute('data-above')).toBe(before);
    }
  });

  test('a press just after a wheel, before the pane is drawn again, picks the row it was drawn on', async ({
    page,
    tasksServer,
  }) => {
    await openCanvas(page, tasksServer, longReview(3, 40));
    await loaded(page);
    const pane = page.locator('.canvas-pane');
    await expect.poll(() => place(page)).toBe('src/f000.rs#head 0');
    await page.evaluate(async (y) => {
      const el = document.querySelector<HTMLElement>('.canvas-pane')!;
      const canvas = el.querySelector('canvas')!;
      await new Promise(requestAnimationFrame);
      const top = canvas.getBoundingClientRect().top;
      el.dispatchEvent(new WheelEvent('wheel', { deltaY: 100, bubbles: true, cancelable: true }));
      const at = {
        clientX: canvas.getBoundingClientRect().left + 40,
        clientY: top + y,
        button: 0,
        pointerId: 1,
        bubbles: true,
        isPrimary: true,
      };
      canvas.dispatchEvent(new PointerEvent('pointerdown', { ...at, buttons: 1 }));
      canvas.dispatchEvent(new PointerEvent('pointerup', at));
    }, rowY(1));
    await expect(pane).toHaveAttribute('data-picked', 'new 1-1');
  });

  test('a fold above the line read opens upward, the line read staying where it is', async ({ page, tasksServer }) => {
    await openCanvas(page, tasksServer, [...changeAfterUnchanged(60), ...longReview(3, 40).slice(1)]);
    const FOLD = 24;
    await loaded(page);
    await expect.poll(() => place(page)).toBe('src/f000.rs#head 0');
    const box = (await page.locator('.canvas-pane').boundingBox())!;
    await page.mouse.click(box.x + 40, box.y + HEAD + FOLD / 2);
    await expect.poll(() => place(page)).toBe(`src/f000.rs#n61 ${HEAD + FOLD}`);
    await page.mouse.wheel(0, -ROW * 3);
    await expect.poll(() => place(page)).toBe('src/f000.rs#n55 0');
  });

  test.describe('text', () => {
    const gutter = async (page: Page) => Number(await page.locator('.canvas-pane').getAttribute('data-gutter'));

    test('dragged over two files copies their lines as the files have them, tabs kept, heads left out', async ({
      page,
      tasksServer,
    }) => {
      await openCanvas(page, tasksServer, twoFiles());
      await loaded(page);
      const box = (await page.locator('.canvas-pane').boundingBox())!;
      await page.mouse.move(box.x + (await gutter(page)) + 1, box.y + rowY(1));
      await page.mouse.down();
      const bFirst = HEAD + TEXT_A.length * ROW + 16 + HEAD + ROW / 2;
      await page.mouse.move(box.x + box.width - 30, box.y + bFirst, { steps: 5 });
      await page.mouse.up();
      expect(await copied(page)).toBe([...TEXT_A, TEXT_B[0]].join('\n'));
    });

    test('wrapped, all of it copied has no line break inside a wrapped line', async ({ page, tasksServer }) => {
      await openCanvas(page, tasksServer, twoFiles(), true);
      await loaded(page);
      const box = (await page.locator('.canvas-pane').boundingBox())!;
      await page.mouse.move(box.x + 300, box.y + HEAD / 2);
      await page.mouse.down();
      await page.mouse.move(box.x + 300, box.y + box.height + 40, { steps: 5 });
      await page.mouse.up();
      expect(await copied(page)).toBe([...TEXT_A, ...TEXT_B].join('\n'));
      await page.screenshot({ path: test.info().outputPath('selected.png') });
    });

    test('dragged past the edge over more than two screens copies the review’s text from where it began', async ({
      page,
      tasksServer,
    }) => {
      const files = longReview(3, 40);
      await openCanvas(page, tasksServer, files);
      await loaded(page);
      const box = (await page.locator('.canvas-pane').boundingBox())!;
      await page.mouse.move(box.x + (await gutter(page)) + 1, box.y + rowY(1));
      await page.mouse.down();
      await page.mouse.move(box.x + 300, box.y + box.height + 80, { steps: 4 });
      await expect
        .poll(async () => Number(await page.locator('.canvas-pane').getAttribute('data-above')))
        .toBeGreaterThan(box.height * 2);
      await page.mouse.move(box.x + 300, box.y + box.height / 2, { steps: 2 });
      await page.mouse.up();
      const text = await copied(page);
      const review = files.map((f) => f.text.replace(/\n$/, '')).join('\n');
      expect(text.split('\n').length).toBeGreaterThan(Math.ceil((box.height * 2) / ROW));
      expect(review.startsWith(text)).toBe(true);
    });

    test('Escape clears it, and there is nothing to copy', async ({ page, tasksServer }) => {
      await openCanvas(page, tasksServer, twoFiles());
      await loaded(page);
      const box = (await page.locator('.canvas-pane').boundingBox())!;
      await page.mouse.move(box.x + (await gutter(page)) + 1, box.y + rowY(1));
      await page.mouse.down();
      await page.mouse.move(box.x + box.width - 30, box.y + rowY(1), { steps: 3 });
      await page.mouse.up();
      expect(await copied(page)).toBe(TEXT_A[0]);
      await page.keyboard.press('Escape');
      await page.evaluate(() => document.body.removeAttribute('data-copied'));
      await page.evaluate(() => {
        window.addEventListener('copy', (e) => document.body.setAttribute('data-copied', String(e.defaultPrevented)), {
          once: true,
        });
      });
      await page.keyboard.press('ControlOrMeta+C');
      await expect(page.locator('body')).toHaveAttribute('data-copied', 'false');
    });
  });

  test.describe('find', () => {
    const findFor = async (page: Page, query: string) => {
      await page.keyboard.press(`${await commandKey(page)}+f`);
      await page.locator('#find-input').fill(query);
    };

    test('counts every match in every file’s lines, case ignored', async ({ page, tasksServer }) => {
      const files = longReview(3, 40);
      const every = files
        .flatMap((f) => f.text.split('\n'))
        .reduce((n, line) => n + line.toLowerCase().split('value_1').length - 1, 0);
      await openCanvas(page, tasksServer, files);
      await loaded(page);
      await findFor(page, 'VALUE_1');
      await expect(page.locator('#find-count')).toHaveText(`1 of ${every}`);
    });

    test('counts folded lines, and stepping to one opens its fold and shows its line', async ({
      page,
      tasksServer,
    }) => {
      await openCanvas(page, tasksServer, [...changeAfterUnchanged(60), ...longReview(3, 40).slice(1)]);
      await loaded(page);
      await findFor(page, 'line 7');
      await expect(page.locator('#find-count')).toHaveText('1 of 1');
      await expect.poll(() => place(page)).toMatch(/^src\/f000\.rs#n7 /);
    });

    test('counts a file not come yet from its patch, and stepping to it shows its line once it comes', async ({
      page,
      tasksServer,
    }) => {
      await page.route(/f002\.rs/, async (route) => {
        await new Promise((done) => setTimeout(done, 1500));
        await route.continue();
      });
      await openCanvas(page, tasksServer, longReview(3, 40));
      await loaded(page);
      await findFor(page, 'value_33 ');
      await expect(page.locator('#find-count')).toHaveText('1 of 3');
      await page.locator('#find-input').press('Enter');
      await page.locator('#find-input').press('Enter');
      await expect(page.locator('#find-count')).toHaveText('3 of 3');
      await expect.poll(() => place(page), { timeout: 10_000 }).toMatch(/^src\/f002\.rs#n37 /);
    });
  });

  test.describe('accessibility', () => {
    const foldThenFiles = () => [...changeAfterUnchanged(60), ...longReview(3, 40).slice(1)];
    const line = (page: Page, id: string) => page.locator(`.canvas-lines [data-line="${id}"]`);

    test('a screen reader is given each line shown, its number and whether it was added or removed', async ({
      page,
      tasksServer,
    }) => {
      await openCanvas(page, tasksServer, foldThenFiles());
      await loaded(page);
      const lines = page.getByRole('listbox', { name: 'Lines shown' });
      for (const name of [
        'src/f000.rs',
        '60 lines unchanged, folded',
        'line 61: line 61',
        'line 62 removed: old 62',
        'line 62 added: line 62',
      ])
        await expect(lines.getByRole('option', { name, exact: true })).toBeAttached();
      await page.locator('.canvas-pane').focus();
      await page.keyboard.press('End');
      await expect(
        lines.getByRole('option', { name: 'line 43 added: let value_39 = "xxxxxxxxxxxxxxxxxxxxxxxx";' }),
      ).toBeAttached();
      await expect(lines.getByRole('option', { name: 'src/f000.rs', exact: true })).not.toBeAttached();
    });

    test('a line cursor opens a fold, picks lines, copies them, goes to the end and back, and Escape lets go', async ({
      page,
      tasksServer,
    }) => {
      await openCanvas(page, tasksServer, foldThenFiles());
      await loaded(page);
      const pane = page.locator('.canvas-pane');
      await pane.focus();
      await page.keyboard.press('Tab');
      await expect(line(page, 'src/f000.rs#head')).toBeFocused();
      await page.keyboard.press('ArrowDown');
      await expect(line(page, 'src/f000.rs#fold1')).toBeFocused();
      await page.keyboard.press('Enter');
      await expect(line(page, 'src/f000.rs#n1')).toBeFocused();
      await page.keyboard.press(' ');
      await expect(pane).toHaveAttribute('data-picked', 'new 1-1');
      await page.keyboard.press('Shift+ArrowDown');
      await page.keyboard.press('Shift+ArrowDown');
      await expect(pane).toHaveAttribute('data-picked', 'new 1-3');
      await expect(line(page, 'src/f000.rs#n3')).toHaveAttribute('aria-selected', 'true');
      expect(await copied(page)).toBe('line 1\nline 2\nline 3');
      await page.keyboard.press('End');
      await expect.poll(() => place(page)).toMatch(/^src\/f002\.rs#/);
      await expect(line(page, 'src/f002.rs#n43')).toBeFocused();
      await page.keyboard.press('Home');
      await expect.poll(() => place(page)).toBe('src/f000.rs#head 0');
      await page.keyboard.press('Escape');
      await expect(pane).not.toHaveAttribute('data-picked');
      await page.keyboard.press('Escape');
      await expect(pane).toBeFocused();
    });

    test('Enter on a line opens a comment on it, and the keys move the pane to keep the cursor in sight', async ({
      page,
      tasksServer,
    }) => {
      await openCanvas(page, tasksServer, longReview(3, 40));
      await loaded(page);
      const pane = page.locator('.canvas-pane');
      await pane.focus();
      await page.keyboard.press('Tab');
      const height = (await pane.boundingBox())!.height;
      const bottom = HEAD + 40 * ROW;
      expect(height).toBeLessThan(bottom);
      for (let i = 0; i < 40; i++) await page.keyboard.press('ArrowDown');
      await expect(line(page, 'src/f000.rs#n40')).toBeFocused();
      await expect
        .poll(async () => Math.abs(bottom - Number(await pane.getAttribute('data-above')) - height))
        .toBeLessThanOrEqual(1);
      await page.screenshot({ path: test.info().outputPath('cursor.png') });
      await page.keyboard.press('Enter');
      await expect(page.locator('#review-threads .new-thread')).toBeVisible();
    });
  });

  test.describe('threads', () => {
    const thread = (id: string, path: string, lines: [number, number]) => ({
      id,
      anchor: { round: 1, path, side: 'new', lines, quote: null },
      comments: [
        { id: `c-${id}`, author: 'Ana', at: '2026-11-17T10:00:00Z', body: 'Why?', resolved: false, replies: [] },
      ],
      placed: lines,
      drifted: null,
      in_view: true,
    });
    const pixelAt = (page: Page, x: number, y: number) =>
      page.evaluate(
        ([px, py]) => {
          const canvas = document.querySelector<HTMLCanvasElement>('.canvas-pane canvas')!;
          const ratio = canvas.width / canvas.getBoundingClientRect().width;
          return [
            ...canvas
              .getContext('2d')!
              .getImageData(px * ratio, py * ratio, 1, 1)
              .data.slice(0, 3),
          ];
        },
        [x, y] as const,
      );
    const EMPTY_X = 600;

    test('a thread’s mark sits at its first line, its lines are tinted, pointing at it marks them, a click shows it', async ({
      page,
      tasksServer,
    }) => {
      await openCanvas(page, tasksServer, longReview(3, 40), false, '', 'source', true, {
        chains: [thread('t1', 'src/f000.rs', [5, 7])],
      });
      await loaded(page);
      const pane = page.locator('.canvas-pane');
      const box = (await pane.boundingBox())!;
      const mark = pane.locator('.canvas-thread-marks .thread-mark[data-chain="t1"]');
      await expect(mark).toBeVisible();
      const at = (await mark.boundingBox())!;
      expect(Math.abs(at.y + at.height / 2 - (box.y + rowY(5)))).toBeLessThan(3);
      const [onThread, off] = [await pixelAt(page, EMPTY_X, rowY(6)), await pixelAt(page, EMPTY_X, rowY(8))];
      expect(onThread).not.toEqual(off);
      await mark.hover();
      await expect.poll(() => pixelAt(page, EMPTY_X, rowY(6))).not.toEqual(onThread);
      expect(await pixelAt(page, EMPTY_X, rowY(8))).toEqual(off);
      await page.screenshot({ path: test.info().outputPath('thread.png') });
      await mark.click();
      await expect(page.locator('#review-threads .chain[data-chain="t1"]')).toBeVisible();
    });

    test('a thread in a fold opens it, the line read staying where it is', async ({ page, tasksServer }) => {
      await openCanvas(page, tasksServer, changeAfterUnchanged(60), false, '', 'source', true, {
        chains: [thread('t2', 'src/f000.rs', [20, 20])],
      });
      await loaded(page);
      await expect.poll(() => place(page)).toBe('src/f000.rs#head 0');
      await expect(page.locator('.canvas-lines [data-line="src/f000.rs#fold1"]')).not.toBeAttached();
      const pane = page.locator('.canvas-pane');
      const mark = pane.locator('.thread-mark[data-chain="t2"]');
      await expect(mark).toBeVisible();
      const box = (await pane.boundingBox())!;
      const at = (await mark.boundingBox())!;
      expect(Math.abs(at.y + at.height / 2 - (box.y + rowY(20)))).toBeLessThan(3);
    });

    test('with Annotations on, a line pointed at shows what is behind it beside its number', async ({
      page,
      tasksServer,
    }) => {
      tasksServer.setLineAnnotations('src/f000.rs', 'head1', 5, {
        lines: [{ line: 5, owner: { Task: 'T-001' }, history: [], reviews: [], chains: [] }],
        tasks: [{ key: 'T-001', name: 'Set up the project' }],
        reviews: [],
        comments: [],
      });
      await openCanvas(page, tasksServer, longReview(3, 40), false, '', 'source', true, { annotate: true });
      await loaded(page);
      const pane = page.locator('.canvas-pane');
      const box = (await pane.boundingBox())!;
      await page.mouse.move(box.x + EMPTY_X, box.y + rowY(5));
      const task = pane.locator('.line-marks').getByRole('button', { name: 'Open T-001' });
      await expect(task).toBeVisible();
      expect(tasksServer.annotationRequests).toContain('src/f000.rs@head1:5');
      const at = (await task.boundingBox())!;
      const gutter = Number(await pane.getAttribute('data-gutter'));
      expect(at.x + at.width).toBeLessThanOrEqual(box.x + gutter);
      expect(Math.abs(at.y + at.height / 2 - (box.y + rowY(5)))).toBeLessThan(3);
      await page.mouse.move(box.x + EMPTY_X, box.y + rowY(12));
      await expect(task).not.toBeAttached();
    });
  });

  test.describe('split', () => {
    const FOLD = 24;
    const changedY = HEAD + FOLD + ROW + ROW / 2;
    const geometry = async (page: Page) => {
      const pane = page.locator('.canvas-pane');
      const box = (await pane.boundingBox())!;
      const gutter = Number(await pane.getAttribute('data-gutter'));
      return { pane, box, half: Math.round((box.width - 18) / 2), sideGutter: Math.round(gutter / 2) + 4 };
    };
    const pixel = (page: Page, x: number, y: number) =>
      page.evaluate(
        ([px, py]) => {
          const canvas = document.querySelector<HTMLCanvasElement>('.canvas-pane canvas')!;
          const ratio = canvas.width / canvas.getBoundingClientRect().width;
          return [
            ...canvas
              .getContext('2d')!
              .getImageData(px * ratio, py * ratio, 1, 1)
              .data.slice(0, 3),
          ];
        },
        [x, y] as const,
      );

    test('shows each line’s old and new sides beside each other, the removed at the left, the added at the right', async ({
      page,
      tasksServer,
    }) => {
      const files = [...changeAfterUnchanged(60), ...longReview(3, 40).slice(1)];
      await openCanvas(page, tasksServer, files, false, '', 'source', true, { mode: 'split' });
      await loaded(page);
      const lines = page.getByRole('listbox', { name: 'Lines shown' });
      for (const name of [
        'line 61 before: line 61',
        'line 61: line 61',
        'line 62 removed: old 62',
        'line 62 added: line 62',
      ])
        await expect(lines.getByRole('option', { name, exact: true })).toBeAttached();
      const { box, half } = await geometry(page);
      const [left, right] = [await pixel(page, half - 20, changedY), await pixel(page, box.width - 40, changedY)];
      expect(left[0]).toBeGreaterThan(left[1]);
      expect(right[1]).toBeGreaterThan(right[0]);
      await page.screenshot({ path: test.info().outputPath('split.png') });
      await page.mouse.click(box.x + 20, box.y + HEAD + FOLD / 2);
      await expect.poll(() => place(page)).toBe(`src/f000.rs#n61 ${HEAD + FOLD}`);
      await page.mouse.wheel(0, -ROW * 3);
      await expect(lines.getByRole('option', { name: 'line 59 before: line 59', exact: true })).toBeAttached();
    });

    test('a press in a column’s numbers picks that side’s lines, a drag stays on its side, and the + opens a comment on them', async ({
      page,
      tasksServer,
    }) => {
      await openCanvas(page, tasksServer, changeAfterUnchanged(60), false, '', 'source', true, { mode: 'split' });
      await loaded(page);
      const { pane, box, half } = await geometry(page);
      await page.mouse.move(box.x + 20, box.y + changedY - ROW);
      await page.mouse.down();
      await page.mouse.move(box.x + 20, box.y + changedY + ROW, { steps: 3 });
      await page.mouse.up();
      await expect(pane).toHaveAttribute('data-picked', 'old 61-63');
      await page.mouse.click(box.x + half + 20, box.y + changedY);
      await expect(pane).toHaveAttribute('data-picked', 'new 62-62');
      await page.locator('.canvas-plus').click();
      await expect(page.locator('#review-threads .new-thread')).toBeVisible();
    });

    test('text dragged in a column copies only that side’s lines', async ({ page, tasksServer }) => {
      await openCanvas(page, tasksServer, changeAfterUnchanged(60), false, '', 'source', true, { mode: 'split' });
      await loaded(page);
      const { box, half, sideGutter } = await geometry(page);
      for (const [x0, x1, want] of [
        [sideGutter + 1, half - 10, 'line 61\nold 62\nline 63'],
        [half + sideGutter + 1, box.width - 30, 'line 61\nline 62\nline 63'],
      ] as const) {
        await page.mouse.move(box.x + x0, box.y + changedY - ROW);
        await page.mouse.down();
        await page.mouse.move(box.x + x1, box.y + changedY + ROW, { steps: 3 });
        await page.mouse.up();
        expect(await copied(page)).toBe(want);
      }
    });

    test('wrapped, a long line takes as many rows as it fills in its half', async ({ page, tasksServer }) => {
      await openCanvas(page, tasksServer, longReview(1, 10), true, '', 'source', true, { mode: 'split' });
      await loaded(page);
      const { pane, box, half } = await geometry(page);
      await page.mouse.click(box.x + half + 20, box.y + rowY(6));
      await expect(pane).toHaveAttribute('data-picked', 'new 4-4');
    });
  });

  test.describe('zoom, the keys between places, images', () => {
    test('zoomed in, the code is drawn larger, the line read staying where it was', async ({ page, tasksServer }) => {
      await openCanvas(page, tasksServer, longReview(3, 40));
      await loaded(page);
      const pane = page.locator('.canvas-pane');
      const box = (await pane.boundingBox())!;
      const gutter = Number(await pane.getAttribute('data-gutter'));
      await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      await page.mouse.wheel(0, 410);
      await expect.poll(() => place(page)).not.toBe('src/f000.rs#head 0');
      const before = await place(page);
      await page.locator('#review-zoom-in').click();
      const zoom = parseInt((await page.locator('#review-zoom-level').textContent()) ?? '100', 10);
      expect(zoom).toBeGreaterThan(100);
      await expect.poll(async () => Number(await pane.getAttribute('data-gutter'))).toBeGreaterThan(gutter);
      const [id, top] = (before ?? '').split(' ');
      const [idNow, topNow] = ((await place(page)) ?? '').split(' ');
      expect(idNow).toBe(id);
      const grown = Math.round((ROW * zoom) / 100) - ROW;
      expect(Number(topNow)).toBe(Number(top) < 0 ? Number(top) - grown : Number(top));
      await pane.focus();
      await page.keyboard.press('Home');
      await expect.poll(() => place(page)).toBe('src/f000.rs#head 0');
      const row = Math.round((ROW * zoom) / 100);
      await page.mouse.click(box.x + 20, box.y + HEAD + 4 * row + row / 2);
      await expect(pane).toHaveAttribute('data-picked', 'new 5-5');
    });

    test('the next and previous change and comment land on each in turn, in files not come yet too', async ({
      page,
      tasksServer,
    }) => {
      const thread = {
        id: 't3',
        anchor: { round: 1, path: 'src/f002.rs', side: 'new', lines: [10, 12], quote: null },
        comments: [
          { id: 'c-t3', author: 'Ana', at: '2026-11-17T10:00:00Z', body: 'Why?', resolved: false, replies: [] },
        ],
        placed: [10, 12],
        drifted: null,
        in_view: true,
      };
      const files = [...changeAfterUnchanged(60), ...longReview(3, 40).slice(1)];
      await openCanvas(page, tasksServer, files, false, '', 'source', true, { chains: [thread] });
      const pane = page.locator('.canvas-pane');
      await expect(pane).toHaveAttribute('data-place', /^src\/f000\.rs#head 0$/);
      const current = () => pane.getAttribute('data-current');
      await page.locator('#review-next-change').click();
      await expect.poll(current).toBe('src/f000.rs#o62-');
      await page.locator('#review-next-change').click();
      await expect.poll(current).toBe('src/f001.rs#n4');
      await expect.poll(() => place(page)).toMatch(/^src\/f001\.rs#/);
      await page.locator('#review-prev-change').click();
      await expect.poll(current).toBe('src/f000.rs#o62-');
      await page.locator('#review-next-comment').click();
      await expect.poll(current).toBe('src/f002.rs#n10');
      await expect(page.locator('#review-threads .chain[data-chain="t3"]')).toBeVisible();
      await page.locator('#review-prev-change').click();
      await expect.poll(current).toBe('src/f002.rs#n4');
    });

    test('an image file shows its pictures before and after, another binary file is listed, and nothing moves', async ({
      page,
      tasksServer,
    }) => {
      const png = Buffer.from(
        'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=',
        'base64',
      );
      tasksServer.setImage('docs/shot.png', 'image/png', png, 'base1');
      tasksServer.setImage('docs/shot.png', 'image/png', png, 'head1');
      const binary = (path: string) => ({ path, patch: '', text: '', binary: { before: 'base1', after: 'head1' } });
      await openCanvas(page, tasksServer, [binary('docs/shot.png'), binary('bin/tool.wasm'), ...longReview(1, 40)]);
      await loaded(page);
      const pane = page.locator('.canvas-pane');
      const sides = pane.locator('.canvas-block[data-block="docs/shot.png#binary"] .review-image');
      await expect(sides.locator('figcaption')).toHaveText(['Before', 'After']);
      await expect
        .poll(() => sides.locator('img').evaluateAll((imgs) => imgs.map((i) => (i as HTMLImageElement).naturalWidth)))
        .toEqual([1, 1]);
      await expect(
        page.getByRole('option', { name: 'bin/tool.wasm: a binary file, not shown', exact: true }),
      ).toBeAttached();
      expect(await place(page)).toBe('bin/tool.wasm#head 0');
      const block = (await pane.locator('.canvas-block[data-block="docs/shot.png#binary"]').boundingBox())!;
      const box = (await pane.boundingBox())!;
      await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      await page.mouse.wheel(0, Math.round(block.y + block.height - box.y) + 1);
      await expect.poll(() => place(page)).toMatch(/^docs\/shot\.png#gap -?[01]$/);
      await page.screenshot({ path: test.info().outputPath('images.png') });
    });
  });

  test.describe('highlighting', () => {
    const rgb = (css: string) => (css.match(/\d+/g) ?? []).slice(0, 3).map(Number);

    test('draws a keyword in today’s color for it, the plain text in its own', async ({ page, tasksServer }) => {
      const files = longReview(3, 40);
      await openCanvas(page, tasksServer, files, false, '', 'source', false);
      const keyword = page.locator('.review-file-card').first().locator('code span', { hasText: /^let$/ }).first();
      await expect(keyword).toBeVisible();
      const today = rgb(await keyword.evaluate((el) => getComputedStyle(el).color));
      const plain = rgb(
        await page
          .locator('.canvas-pane, body')
          .first()
          .evaluate(() => {
            const probe = document.createElement('span');
            probe.style.color = 'var(--text)';
            document.body.append(probe);
            const color = getComputedStyle(probe).color;
            probe.remove();
            return color;
          }),
      );
      const far = (a: number[], b: number[]) => Math.max(...a.map((v, i) => Math.abs(v - b[i])));
      expect(far(today, plain)).toBeGreaterThan(40);

      await openCanvas(page, tasksServer, files);
      await loaded(page);
      await expect(page.locator('.canvas-pane')).toHaveAttribute('data-colored', /^[1-9]/);
      await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
      const gutter = Number(await page.locator('.canvas-pane').getAttribute('data-gutter'));
      const nearest = await page.evaluate(
        ([x, y, want]) => {
          const canvas = document.querySelector<HTMLCanvasElement>('.canvas-pane canvas')!;
          const ratio = canvas.width / canvas.getBoundingClientRect().width;
          const ctx = canvas.getContext('2d')!;
          const data = ctx.getImageData(x * ratio, (y - 8) * ratio, 20 * ratio, 16 * ratio).data;
          let best = Infinity;
          for (let i = 0; i < data.length; i += 4) {
            const d = Math.max(...[0, 1, 2].map((k) => Math.abs(data[i + k] - want[k])));
            best = Math.min(best, d);
          }
          return best;
        },
        [gutter, rowY(4), today] as const,
      );
      await page.screenshot({ path: test.info().outputPath('colored.png') });
      expect(nearest).toBeLessThan(30);
      await page.locator('.canvas-pane').focus();
      await page.keyboard.press('End');
      await expect(page.locator('.canvas-pane')).toHaveAttribute('data-colored', /^([2-9]|\d\d)/);
    });
  });

  test.describe('rendered', () => {
    const TALL =
      '<svg xmlns="http://www.w3.org/2000/svg" width="400" height="600"><rect width="400" height="600" fill="#888"/></svg>';
    const paragraphs = (from: number, to: number) =>
      Array.from({ length: to - from + 1 }, (_, i) => [
        `Paragraph ${from + i} of the guide, long enough to read.`,
        '',
      ]).flat();
    const picture = ['![a tall picture](tall.svg)', ''];
    const guide = (where: 'above' | 'below' = 'above') =>
      added('docs/guide.md', [
        '# Guide',
        '',
        ...(where === 'above'
          ? [...picture, ...paragraphs(1, 40)]
          : [...paragraphs(1, 12), ...picture, ...paragraphs(13, 40)]),
      ]);

    const lineAt = (page: Page, line: string) =>
      page
        .locator(`.canvas-document .diff-new .doc-gutter [data-line="${line}"]`)
        .evaluate((el) => Math.round(el.getBoundingClientRect().top));

    for (const where of ['above', 'below'] as const)
      test(`the document is today’s page, whole, and a picture finishing ${where} the line read moves it not`, async ({
        page,
        tasksServer,
      }) => {
        tasksServer.setImage('docs/tall.svg', 'image/svg+xml', Buffer.from(TALL), 'head1');
        let asked = 0;
        await page.route(/tall\.svg/, async (route) => {
          asked += 1;
          await new Promise((done) => setTimeout(done, 1500));
          await route.fallback();
        });
        await openCanvas(page, tasksServer, [guide(where)], false, '', 'rendered');
        await loaded(page);
        const shown = page.locator('.canvas-document');
        await expect(shown).toHaveCount(1);
        await expect(shown.locator('.doc-page')).toHaveCount(1);
        await expect(shown.locator('.diff-new .doc-gutter [data-line="45"]')).toHaveCount(1);
        const pane = page.locator('.canvas-pane');
        const box = (await pane.boundingBox())!;
        await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
        const unscrolled = await shown.evaluate((el) => Math.round(el.getBoundingClientRect().top));
        await page.mouse.wheel(0, 300);
        await expect
          .poll(() => shown.evaluate((el) => Math.round(el.getBoundingClientRect().top)))
          .toBe(unscrolled - 300);
        const read = await page.evaluate(
          ([top, bottom, above]) => {
            const picture = document.querySelector('.canvas-document img')!.getBoundingClientRect();
            const lines = [...document.querySelectorAll('.canvas-document .diff-new .doc-gutter [data-line]')];
            const line = lines.find((el) => {
              const at = el.getBoundingClientRect().top;
              return above
                ? at > Math.max(top + 60, picture.bottom) && at < bottom - 60
                : at > top + 60 && at < Math.min(bottom - 60, picture.top - 20);
            });
            const at = line?.getBoundingClientRect();
            const text = at
              ? [...document.querySelectorAll('.canvas-document .diff-new .doc-part p')].find((p) => {
                  const box = p.getBoundingClientRect();
                  return box.bottom > at.top && box.top < at.bottom;
                })
              : null;
            return line && text ? { line: line.getAttribute('data-line')!, text: text.textContent! } : null;
          },
          [box.y, box.y + box.height, where === 'above'] as const,
        );
        expect(read).not.toBeNull();
        const paragraph = shown.locator('.diff-new .doc-part p', { hasText: read!.text });
        const textAt = () => paragraph.evaluate((el) => Math.round(el.getBoundingClientRect().top));
        const [before, textBefore] = [await lineAt(page, read!.line), await textAt()];
        expect(
          await shown.locator('img').evaluate((img: HTMLImageElement) => img.complete && img.naturalHeight > 0),
          'the picture still coming',
        ).toBe(false);
        expect(asked).toBeGreaterThan(0);
        await expect
          .poll(() => shown.locator('img').evaluate((img: HTMLImageElement) => img.complete && img.naturalHeight > 0))
          .toBe(true);
        await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
        await expect.poll(textAt, 'the paragraph read').toBe(textBefore);
        await expect.poll(() => lineAt(page, read!.line), 'its number beside it').toBe(before);
        await page.screenshot({ path: test.info().outputPath('rendered.png') });
      });

    test('the wheel over a frame in a document, a chart or a player, scrolls the pane as it does elsewhere', async ({
      page,
      tasksServer,
    }) => {
      const notes = added(
        'docs/notes.md',
        Array.from({ length: 80 }, (_, i) => [`Paragraph ${i + 1} of the notes.`, '']).flat(),
      );
      await openCanvas(page, tasksServer, [notes], false, '', 'rendered');
      await loaded(page);
      await expect(page.locator('.canvas-document .doc-part p').first()).toBeVisible();
      await page.evaluate(() => {
        const frame = document.createElement('iframe');
        frame.className = 'test-frame';
        frame.srcdoc = '<p style="margin:0">A chart</p>';
        frame.style.cssText = 'display:block;width:400px;height:200px;border:0';
        document.querySelector('.canvas-document .doc-part')!.prepend(frame);
      });
      const frame = page.locator('.canvas-document iframe.test-frame');
      await expect(frame).toBeVisible();
      const pane = page.locator('.canvas-pane');
      const above = async () => Number(await pane.getAttribute('data-above'));
      const before = await above();
      const box = (await frame.boundingBox())!;
      await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      await page.mouse.wheel(0, 100);
      await expect.poll(above).toBeGreaterThanOrEqual(before + 90);
      await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
      expect(await above(), 'scrolled once, not twice').toBeLessThanOrEqual(before + 130);
    });

    test('the next and previous change go to each change in a changed document, each brought into sight', async ({
      page,
      tasksServer,
    }) => {
      const notes = changedParagraphs('docs/notes.md', 120, [20, 60, 100], 'needle', []);
      await openCanvas(page, tasksServer, [notes], false, '', 'rendered');
      await loaded(page);
      await expect(page.locator('.canvas-document .doc-fold').first()).toBeVisible();
      const pane = page.locator('.canvas-pane');
      const paragraphSeen = (k: number) =>
        page
          .locator('.canvas-document .diff-new .doc-part p', { hasText: `Paragraph ${k} of the notes.` })
          .evaluate((el) => {
            const box = el.getBoundingClientRect();
            const shown = document.querySelector('.canvas-pane canvas')!.getBoundingClientRect();
            return box.top >= shown.top && box.bottom <= shown.bottom;
          });
      for (const [k, line] of [
        [20, 39],
        [60, 119],
        [100, 199],
      ]) {
        await page.locator('#review-next-change').click();
        await expect(pane).toHaveAttribute('data-current-line', String(line));
        await expect.poll(() => paragraphSeen(k)).toBe(true);
      }
      await page.locator('#review-prev-change').click();
      await expect(pane).toHaveAttribute('data-current-line', '119');
      await expect.poll(() => paragraphSeen(60)).toBe(true);
    });

    test.describe('find', () => {
      const doc = (path: string, extra: string[] = []) =>
        added(path, [
          '# Notes',
          '',
          'Some **bold** word, [a link](https://hidden.example) here.',
          '',
          ...Array.from({ length: 20 }, (_, i) => [`Paragraph ${i + 1} of the notes.`, '']).flat(),
          ...extra,
        ]);
      const findFor = async (page: Page, query: string) => {
        await page.keyboard.press(`${await commandKey(page)}+f`);
        await page.locator('#find-input').fill(query);
      };
      const marked = (page: Page) =>
        page.evaluate(() => {
          const current = CSS.highlights.get('atm-find-current');
          const others = CSS.highlights.get('atm-find');
          const range = current ? ([...current][0] as Range) : null;
          const pane = document.querySelector('.canvas-pane canvas')!.getBoundingClientRect();
          const box = range?.getBoundingClientRect();
          return {
            current: range?.toString() ?? null,
            others: others?.size ?? 0,
            inSight: !!box && box.top >= pane.top && box.bottom <= pane.bottom,
          };
        });

      test('counts the words a reader sees, not the Markdown, and marks them in the blocks', async ({
        page,
        tasksServer,
      }) => {
        await openCanvas(page, tasksServer, [doc('docs/a.md'), doc('docs/b.md')], false, '', 'rendered');
        await loaded(page);
        await expect(page.locator('.canvas-block').first()).toBeVisible();
        await findFor(page, 'bold word');
        await expect(page.locator('#find-count')).toHaveText('1 of 2');
        await expect.poll(async () => (await marked(page)).current).toBe('bold word');
        await findFor(page, 'paragraph');
        await expect(page.locator('#find-count')).toHaveText('1 of 40');
        await expect.poll(async () => (await marked(page)).others).toBeGreaterThan(0);
        await findFor(page, 'hidden');
        await expect(page.locator('#find-count')).toHaveText('No matches');
        await page.locator('#find-input').press('Escape');
        await expect.poll(async () => (await marked(page)).current).toBeNull();
      });

      test('in a changed document, only what the folds leave shown is counted, each step marking one', async ({
        page,
        tasksServer,
      }) => {
        const notes = changedParagraphs('docs/notes.md', 120, [20, 60, 100], 'needle', [10, 20, 60, 90, 110]);
        await openCanvas(page, tasksServer, [notes], false, '', 'rendered');
        await loaded(page);
        await expect(page.locator('.canvas-document .doc-fold').first()).toBeVisible();
        await findFor(page, 'needle');
        await expect(page.locator('#find-count')).toHaveText('1 of 2');
        await expect.poll(async () => (await marked(page)).current).toBe('needle');
        await page.locator('#find-input').press('Enter');
        await expect(page.locator('#find-count')).toHaveText('2 of 2');
        await expect.poll(() => marked(page)).toEqual({ current: 'needle', others: 1, inSight: true });
        await page.locator('.canvas-document .doc-fold').first().click();
        await expect(page.locator('#find-count')).toHaveText(/of 3$/);
      });

      test('a match far down a long list is brought into sight and marked', async ({ page, tasksServer }) => {
        const list = Array.from({ length: 150 }, (_, i) => `- item ${i + 1}${i === 139 ? ' with the needle' : ''}`);
        await openCanvas(page, tasksServer, [doc('docs/a.md', list)], false, '', 'rendered');
        await loaded(page);
        await expect(page.locator('.canvas-block').first()).toBeVisible();
        await findFor(page, 'needle');
        await expect(page.locator('#find-count')).toHaveText('1 of 1');
        await expect.poll(() => marked(page)).toEqual({ current: 'needle', others: 0, inSight: true });
      });

      test('a document not come yet is counted from its patch, and the step to it lands on its block once it comes', async ({
        page,
        tasksServer,
      }) => {
        await page.route(/b\.md/, async (route) => {
          await new Promise((done) => setTimeout(done, 1500));
          await route.fallback();
        });
        await openCanvas(page, tasksServer, [doc('docs/a.md'), doc('docs/b.md')], false, '', 'rendered');
        await expect(page.locator('.canvas-block').first()).toBeVisible();
        await findFor(page, 'paragraph 17 of');
        await expect(page.locator('#find-count')).toHaveText('1 of 2');
        await page.locator('#find-input').press('Enter');
        await expect(page.locator('#find-count')).toHaveText('2 of 2');
        await expect.poll(() => place(page), { timeout: 10_000 }).toMatch(/^docs\/b\.md#b/);
        await expect.poll(() => marked(page)).toEqual({ current: 'Paragraph 17 of', others: 0, inSight: true });
      });

      test('a switch between Source and Rendered with the find bar open finds again in what is shown', async ({
        page,
        tasksServer,
      }) => {
        await openCanvas(page, tasksServer, [doc('docs/a.md'), doc('docs/b.md')], false, '', 'rendered');
        await loaded(page);
        await findFor(page, 'bold word');
        await expect(page.locator('#find-count')).toHaveText('1 of 2');
        await page.getByRole('button', { name: 'Source', exact: true }).click();
        await expect(page.locator('#find-count')).toHaveText('No matches');
        await findFor(page, '**bold** word');
        await expect(page.locator('#find-count')).toHaveText('1 of 2');
        await page.getByRole('button', { name: 'Rendered', exact: true }).click();
        await expect(page.locator('#find-count')).toHaveText('No matches');
      });
    });
  });

  test('opened at a file’s address shows that file at the top', async ({ page, tasksServer }) => {
    await openCanvas(page, tasksServer, longReview(30, 40), false, '?file=src/f020.rs');
    await expect.poll(() => place(page)).toBe('src/f020.rs#head 0');
  });

  test('a jump to a file puts its head at the top, and the files coming above it move it not', async ({
    page,
    tasksServer,
  }) => {
    await openCanvas(page, tasksServer, longReview(30, 40));
    await page.locator('.review-files li', { hasText: 'f020.rs' }).click();
    await expect.poll(() => place(page)).toBe('src/f020.rs#head 0');
    await loaded(page);
    expect(tasksServer.documentRequests.filter((r) => /f019\.rs@head1/.test(r)).length).toBeGreaterThan(0);
    await expect.poll(() => place(page)).toBe('src/f020.rs#head 0');
    await page.locator('.review-files li', { hasText: 'f005.rs' }).click();
    await expect.poll(() => place(page)).toBe('src/f005.rs#head 0');
  });

  test('a scroll in the frame after the first file picked in the tree stays once the address follows', async ({
    page,
    tasksServer,
  }) => {
    await openCanvas(page, tasksServer, longReview(20, 120));
    await loaded(page);
    await page.evaluate(() => {
      const row = [...document.querySelectorAll<HTMLElement>('.review-files li')].find((li) =>
        li.textContent?.includes('f010.rs'),
      )!;
      (row.querySelector<HTMLElement>('button, a') ?? row).click();
      const pane = document.querySelector<HTMLElement>('.canvas-pane')!;
      requestAnimationFrame(() => {
        for (let i = 0; i < 5; i++)
          pane.dispatchEvent(new WheelEvent('wheel', { deltaY: 200, bubbles: true, cancelable: true }));
      });
    });
    await expect(page).toHaveURL(/file=[^&]*f010/);
    await page.waitForTimeout(500);
    expect(await place(page)).toMatch(/^src\/f010\.rs#n\d+/);
  });

  test('a long review scrolled to the end and back by the wheel never steps back, and by the keys lands at each end', async ({
    page,
    tasksServer,
  }) => {
    await openCanvas(page, tasksServer, longReview(94, 40));
    await loaded(page);
    const run = (dy: number) =>
      page.evaluate(async (by) => {
        const pane = document.querySelector<HTMLElement>('.canvas-pane')!;
        const order = (place: string) => {
          const [, file, line] = /f(\d+)\.rs#(?:n|o)?(\d+|head|gap|pending|fold\d+)/.exec(place) ?? [];
          const at = line === 'head' ? -1 : line === 'gap' ? 1e6 : Number.parseInt(line) || 0;
          return Number(file) * 1e7 + at;
        };
        const frames: number[] = [];
        const places: number[] = [];
        let last = performance.now();
        for (let i = 0; i < 200; i++) {
          pane.dispatchEvent(new WheelEvent('wheel', { deltaY: by, bubbles: true, cancelable: true }));
          await new Promise(requestAnimationFrame);
          const now = performance.now();
          frames.push(now - last);
          last = now;
          places.push(order(pane.dataset.place ?? ''));
        }
        const back = places.findIndex((p, i) => i > 0 && (by > 0 ? p < places[i - 1] : p > places[i - 1]));
        frames.sort((a, b) => a - b);
        return {
          back,
          place: pane.dataset.place,
          median: frames[frames.length >> 1],
          worst: frames.at(-1)!,
        };
      }, dy);
    const down = await run(1000);
    expect(down.back).toBe(-1);
    expect(down.place).toMatch(/^src\/f093\.rs#/);
    const up = await run(-1000);
    expect(up.back).toBe(-1);
    expect(up.place).toBe('src/f000.rs#head 0');
    const frames = `down median ${down.median.toFixed(1)} ms, worst ${down.worst.toFixed(1)} ms; up median ${up.median.toFixed(1)} ms, worst ${up.worst.toFixed(1)} ms`;
    test.info().annotations.push({ type: 'frames', description: frames });
    console.log(`frames (${test.info().project.name}): ${frames}`);
    const pane = page.locator('.canvas-pane');
    await pane.focus();
    await page.keyboard.press('End');
    await expect.poll(() => place(page)).toMatch(/^src\/f093\.rs#/);
    await page.keyboard.press('Home');
    await expect.poll(() => place(page)).toBe('src/f000.rs#head 0');
  });

  test('a drag past the bottom edge scrolls and picks on to its file’s last line', async ({ page, tasksServer }) => {
    await openCanvas(page, tasksServer, longReview(3, 40));
    await loaded(page);
    const pane = page.locator('.canvas-pane');
    const box = (await pane.boundingBox())!;
    await page.mouse.move(box.x + 40, box.y + rowY(1));
    await page.mouse.down();
    await page.mouse.move(box.x + 40, box.y + box.height + 60, { steps: 4 });
    await expect(pane).toHaveAttribute('data-picked', 'new 1-43');
    await page.mouse.up();
    await expect.poll(() => place(page)).not.toBe(`src/f000.rs#n1 ${HEAD}`);
  });

  test.describe('by touch', () => {
    test.use({ hasTouch: true });
    test.skip(
      ({ browserName }) => browserName !== 'chromium',
      'real touches come through Chromium’s DevTools protocol',
    );

    async function touches(page: Page, points: { x: number; y: number }[]) {
      const cdp = await page.context().newCDPSession(page);
      const [first, ...rest] = points;
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [first] });
      for (const p of rest) {
        await page.waitForTimeout(16);
        await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [p] });
      }
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    }

    const above = async (page: Page) => Number(await page.locator('.canvas-pane').getAttribute('data-above'));

    test('a flick scrolls on after the finger lifts, slowing to a stop', async ({ page, tasksServer }) => {
      await openCanvas(page, tasksServer, longReview(30, 40));
      const box = (await page.locator('.canvas-pane').boundingBox())!;
      const x = box.x + 300;
      const from = box.y + box.height - 100;
      await touches(
        page,
        Array.from({ length: 7 }, (_, i) => ({ x, y: from - i * 50 })),
      );
      const lifted = await above(page);
      let last = -1;
      await expect
        .poll(async () => {
          const now = await above(page);
          const still = now === last;
          last = now;
          return still;
        })
        .toBe(true);
      expect(last).toBeGreaterThan(lifted + 100);
      expect(await page.locator('.canvas-pane').getAttribute('data-picked')).toBeNull();
    });

    test('a tap picks the row under it', async ({ page, tasksServer }) => {
      await openCanvas(page, tasksServer, longReview(3, 40));
      const box = (await page.locator('.canvas-pane').boundingBox())!;
      await touches(page, [{ x: box.x + 300, y: box.y + rowY(2) }]);
      await expect(page.locator('.canvas-pane')).toHaveAttribute('data-picked', 'new 2-2');
    });

    test('in Split, a tap in the new column picks the new side', async ({ page, tasksServer }) => {
      await openCanvas(page, tasksServer, changeAfterUnchanged(60), false, '', 'source', true, { mode: 'split' });
      await loaded(page);
      const box = (await page.locator('.canvas-pane').boundingBox())!;
      await page.mouse.click(box.x + 40, box.y + HEAD + 24 + ROW + ROW / 2);
      await expect(page.locator('.canvas-pane')).toHaveAttribute('data-picked', 'old 62-62');
      await touches(page, [{ x: box.x + box.width - 100, y: box.y + HEAD + 24 + ROW + ROW / 2 }]);
      await expect(page.locator('.canvas-pane')).toHaveAttribute('data-picked', 'new 62-62');
    });
  });

  test('the Layout menu turns the canvas on and off, the file read staying in sight', async ({ page, tasksServer }) => {
    await openCanvas(page, tasksServer, longReview(5, 40), false, '?file=src/f003.rs', 'source', false);
    const toggle = async () => {
      await page.locator('#review-layout').click();
      await page.locator('#review-canvas').click();
      await page.keyboard.press('Escape');
    };
    await toggle();
    await expect(page.locator('.canvas-pane canvas')).toBeVisible();
    await expect.poll(() => place(page)).toMatch(/^src\/f003\.rs#/);
    await toggle();
    await expect(page.locator('.review-file-card').first()).toBeVisible();
    await expect(page.locator('.canvas-pane')).toHaveCount(0);
  });

  test.describe('round 6', () => {
    const LONG = (n: number) => `let far_${n} = "${'z'.repeat(360)}END${n}";`;
    const scrollX = async (page: Page) =>
      Number(((await page.locator('.canvas-pane').getAttribute('data-scroll-x')) ?? '0').split(' ')[0]);
    const pixels = (page: Page, x: number, y: number, w: number, h: number) =>
      page.evaluate(
        ([px, py, pw, ph]) => {
          const canvas = document.querySelector<HTMLCanvasElement>('.canvas-pane canvas')!;
          const ratio = canvas.width / canvas.getBoundingClientRect().width;
          const data = canvas.getContext('2d')!.getImageData(px * ratio, py * ratio, pw * ratio, ph * ratio).data;
          let sum = 0;
          for (let i = 0; i < data.length; i += 4) sum += data[i] * 3 + data[i + 1] * 5 + data[i + 2] * 7;
          return sum;
        },
        [x, y, w, h] as const,
      );

    test('unwrapped, a long line scrolls sideways by the wheel and the keys, the numbers staying', async ({
      page,
      tasksServer,
    }) => {
      await openCanvas(page, tasksServer, [
        added(
          'src/long.rs',
          Array.from({ length: 60 }, (_, i) => LONG(i)),
        ),
      ]);
      await loaded(page);
      const pane = page.locator('.canvas-pane');
      const box = (await pane.boundingBox())!;
      const gutter = Number(await pane.getAttribute('data-gutter'));
      const [numbers, text] = [
        await pixels(page, 0, HEAD, gutter - 4, 200),
        await pixels(page, gutter + 200, HEAD, 300, 200),
      ];
      await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      await page.mouse.wheel(1500, 0);
      await expect.poll(() => scrollX(page)).toBeGreaterThan(0);
      await expect.poll(() => pixels(page, gutter + 200, HEAD, 300, 200)).not.toBe(text);
      expect(await pixels(page, 0, HEAD, gutter - 4, 200)).toBe(numbers);
      await pane.focus();
      const before = await scrollX(page);
      await page.keyboard.press('ArrowLeft');
      await expect.poll(() => scrollX(page)).toBeLessThan(before);
      await page.screenshot({ path: test.info().outputPath('sideways.png') });
      const still = await scrollX(page);
      const above = await pane.getAttribute('data-above');
      await page.mouse.wheel(12, 200);
      await expect(pane).not.toHaveAttribute('data-above', above ?? '');
      expect(await scrollX(page)).toBe(still);
    });

    test('text dragged past the right edge scrolls sideways and copies to the line’s end', async ({
      page,
      tasksServer,
    }) => {
      await openCanvas(page, tasksServer, [
        added(
          'src/long.rs',
          Array.from({ length: 30 }, (_, i) => LONG(i)),
        ),
      ]);
      await loaded(page);
      const pane = page.locator('.canvas-pane');
      const box = (await pane.boundingBox())!;
      const gutter = Number(await pane.getAttribute('data-gutter'));
      await page.mouse.move(box.x + gutter + 1, box.y + rowY(1));
      await page.mouse.down();
      await page.mouse.move(box.x + box.width + 60, box.y + rowY(1), { steps: 3 });
      await expect.poll(() => scrollX(page)).toBeGreaterThan(0);
      await expect
        .poll(async () => (await pane.getAttribute('data-scroll-x'))?.split(' ').reduce((a, b) => String(+a - +b)))
        .toBe('0');
      await page.mouse.up();
      expect(await copied(page)).toBe(LONG(0));
    });

    test('a match far to the right is brought into sight, in Split too', async ({ page, tasksServer }) => {
      for (const mode of ['unified', 'split'] as const) {
        await openCanvas(
          page,
          tasksServer,
          [
            added(
              'src/long.rs',
              Array.from({ length: 30 }, (_, i) => LONG(i)),
            ),
          ],
          false,
          '',
          'source',
          true,
          { mode },
        );
        await loaded(page);
        await page.locator('.canvas-pane').focus();
        await page.keyboard.press(`${await commandKey(page)}+f`);
        await page.locator('#find-input').fill('END7');
        await expect.poll(() => scrollX(page)).toBeGreaterThan(0);
      }
    });

    test('a change of theme draws the pane again, with the new theme’s colors, nothing scrolled', async ({
      page,
      tasksServer,
    }) => {
      await openCanvas(page, tasksServer, longReview(3, 40));
      await loaded(page);
      const pane = page.locator('.canvas-pane');
      await expect(pane).toHaveAttribute('data-colored', /^[1-9]/);
      const box = (await pane.boundingBox())!;
      const background = () => pixels(page, box.width - 40, box.height - 30, 10, 10);
      const dark = await background();
      await page.evaluate(() => {
        const root = document.documentElement;
        root.dataset.mode = root.dataset.mode === 'light' ? 'dark' : 'light';
      });
      await expect.poll(background).not.toBe(dark);
      await expect(pane).toHaveAttribute('data-colored', /^[1-9]/);
    });

    test('a word is picked by a double click, a line by a triple click, everything by Ctrl+A', async ({
      page,
      tasksServer,
    }) => {
      await openCanvas(page, tasksServer, twoFiles());
      await loaded(page);
      const pane = page.locator('.canvas-pane');
      const box = (await pane.boundingBox())!;
      const gutter = Number(await pane.getAttribute('data-gutter'));
      const char = (gutter - 16) / 12;
      const at = { x: box.x + gutter + char * 5.5, y: box.y + rowY(2) };
      await page.mouse.dblclick(at.x, at.y);
      expect(await copied(page)).toBe('let');
      await page.mouse.click(at.x, at.y, { clickCount: 3 });
      expect(await copied(page)).toBe(TEXT_A[1]);
      await pane.focus();
      await page.keyboard.press('ControlOrMeta+A');
      expect(await copied(page)).toBe([...TEXT_A, ...TEXT_B].join('\n'));
    });

    test(
      'a review of 300 files asks only for the files near what is shown',
      { tag: '@timed' },
      async ({ page, tasksServer }) => {
        await openCanvas(page, tasksServer, longReview(300, 20));
        await loaded(page);
        await page.waitForTimeout(300);
        expect(tasksServer.documentRequests.filter((r) => r.endsWith('@head1')).length).toBeLessThan(20);
      },
    );

    test(
      'a new file of 6,000 lines is colored without stopping the page',
      { tag: '@timed' },
      async ({ page, tasksServer }) => {
        const lines = Array.from({ length: 6000 }, (_, i) => `let value_${i} = "${'x'.repeat(24)}"; // ${i}`);
        await openCanvas(page, tasksServer, [added('src/big.rs', lines)]);
        await loaded(page);
        const worst = await page.evaluate(async () => {
          let [last, worst] = [performance.now(), 0];
          const until = last + 3000;
          while (performance.now() < until) {
            await new Promise(requestAnimationFrame);
            const now = performance.now();
            worst = Math.max(worst, now - last);
            last = now;
          }
          return worst;
        });
        console.log(`6,000 lines, worst gap (${test.info().project.name}): ${worst.toFixed(0)} ms`);
        await expect(page.locator('.canvas-pane')).toHaveAttribute('data-colored', /^[1-9]/);
        expect(worst).toBeLessThan(500);
      },
    );
  });
});
