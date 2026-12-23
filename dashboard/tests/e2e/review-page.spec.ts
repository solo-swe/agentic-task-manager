import type { Page } from '@playwright/test';
import { expect, test } from './helpers';
import { ReviewFake, UPDATES } from './review-fake';

// The review page tested where it breaks (ATM-1114, docs/code-reviews-analysis.md §3.11): the page alone, on a fake of
// the review routes (`review-fake.ts`), each update arriving at the moment the test chooses. A case the page doesn't
// pass yet is written as it should be, marked `test.fail` with the task that fixes it, never skipped.

const diffOf = (page: Page, path: string) => page.locator(`.diff-view[data-path="${path}"]`);
const box = (page: Page) => page.locator('.diff-composer textarea');

/** The review open on src/app.rs, a comment half typed on line 40, its caret three letters from the end */
async function typing(page: Page, fake: ReviewFake) {
  await fake.open('?file=src/app.rs');
  const view = diffOf(page, 'src/app.rs');
  await view.locator('.diff-new').getByRole('button', { name: 'Line 40', exact: true }).first().click();
  await box(page).fill('Half a thought');
  for (let i = 0; i < 3; i += 1) await box(page).press('ArrowLeft');
}

const caret = (page: Page) =>
  box(page).evaluate((el: HTMLTextAreaElement) => [el.selectionStart, el.selectionEnd, document.activeElement === el]);

test.describe('the review page while updates arrive (§3.3)', () => {
  for (const update of UPDATES)
    test(`a comment being typed keeps its text, caret and lines: ${update.name}`, async ({ page, tasksServer }) => {
      const fake = new ReviewFake(page, tasksServer);
      await typing(page, fake);
      update.make(fake);
      await fake.deliver();
      await fake.deliver();
      await expect(box(page)).toHaveValue('Half a thought');
      await expect(page.locator('.diff-composer-where')).toHaveText(/Line 40/);
      const at = 'Half a thought'.length - 3;
      expect(await caret(page)).toEqual([at, at, true]);
      // Typing goes on where it was
      await page.keyboard.type('XY');
      await expect(box(page)).toHaveValue('Half a thouXYght');
    });

  // ATM-980: the updates held behind the icon (ATM-1140) shown while the comment is open: the page made again under
  // it, the box stays on its lines with its text; the caret comes back with a press in the box
  for (const update of UPDATES)
    test(`a comment being typed stays when the updates are shown: ${update.name}`, async ({ page, tasksServer }) => {
      const fake = new ReviewFake(page, tasksServer);
      await typing(page, fake);
      update.make(fake);
      await fake.deliver();
      const icon = page.locator('#review-updates');
      // Pressed once the poll's answer has drawn it: a look without waiting could come before, and miss it
      if (update.held) await icon.press('Enter');
      await expect(icon).toHaveCount(0);
      await expect(box(page)).toHaveValue('Half a thought');
      await expect(page.locator('.diff-composer-where')).toHaveText(/Line 40/);
      await box(page).focus();
      await page.keyboard.press('End');
      await page.keyboard.type('!');
      await expect(box(page)).toHaveValue('Half a thought!');
    });
});

/** Where the reader is: the window's scroll, line 60's place on screen, the file in the address, the open threads */
async function place(page: Page) {
  const line = diffOf(page, 'src/app.rs').locator('.diff-new').getByRole('button', { name: 'Line 60', exact: true });
  const box = await line.first().boundingBox();
  return {
    line: Math.round(box?.y ?? -1),
    file: new URL(page.url()).searchParams.get('file'),
    threads: await page.locator('[data-chain]').count(),
  };
}

test.describe('nothing moves while updates arrive (§3.10)', () => {
  for (const update of UPDATES)
    test(`the scroll, the open file and the threads stay: ${update.name}`, async ({ page, tasksServer }) => {
      const fake = new ReviewFake(page, tasksServer);
      await fake.open('?file=src/app.rs');
      const line = diffOf(page, 'src/app.rs')
        .locator('.diff-new')
        .getByRole('button', { name: 'Line 60', exact: true });
      await line.first().scrollIntoViewIfNeeded();
      await fake.deliver();
      const before = await place(page);
      update.make(fake);
      await fake.deliver();
      await fake.deliver();
      const after = await place(page);
      expect(Math.abs(after.line - before.line), 'line 60 stays under the reader’s eyes').toBeLessThan(2);
      expect(after.file).toBe(before.file);
      // Others' updates are held behind the toast (§3.10): no thread comes or goes until Show
      expect(after.threads).toBe(before.threads);
    });
});

/** The toast §3.10 holds others' updates behind */
const toast = (page: Page) => page.getByRole('status').filter({ hasText: 'Click to show them' });

test.describe('the toast (§3.10)', () => {
  test('counts what came, one toast for all of it', async ({ page, tasksServer }) => {
    const fake = new ReviewFake(page, tasksServer);
    await fake.open('?file=src/app.rs');
    // The page's first read in, before anything changes
    await expect(diffOf(page, 'src/app.rs')).toBeVisible();
    fake.reply('t1', 'c21', 'Because it sums.').reply('t1', 'c22', 'And starts empty.');
    fake.comment('c23', 'src/app.rs', 100, 'And here?').newRound();
    await fake.deliver();
    await expect(toast(page)).toHaveCount(1);
    await expect(toast(page)).toContainText('2 new replies');
    await expect(toast(page)).toContainText('1 comment');
    await expect(toast(page)).toContainText('round 3');
  });

  test('a press on the toast applies them, the reader’s line kept', async ({ page, tasksServer }) => {
    const fake = new ReviewFake(page, tasksServer);
    await fake.open('?file=src/app.rs');
    const line = diffOf(page, 'src/app.rs').locator('.diff-new').getByRole('button', { name: 'Line 60', exact: true });
    await line.first().scrollIntoViewIfNeeded();
    fake.comment('c23', 'src/app.rs', 100, 'And here?');
    await fake.deliver();
    await expect(toast(page)).toBeVisible();
    const before = (await line.first().boundingBox())!.y;
    await toast(page).getByRole('button').click();
    await expect(page.locator('.thread-mark[data-chain="t-c23"]')).toBeAttached();
    expect(Math.abs((await line.first().boundingBox())!.y - before)).toBeLessThan(2);
    await expect(toast(page)).toHaveCount(0);
  });

  // CR-494 c3, c7: the toast goes by itself after five seconds; the icon beside the poke keeps the updates, counted, until
  // it or the toast is pressed
  test('the toast goes after five seconds; the icon beside the poke keeps them until shown', async ({
    page,
    tasksServer,
  }) => {
    const fake = new ReviewFake(page, tasksServer);
    await fake.open('?file=src/app.rs');
    await expect(diffOf(page, 'src/app.rs')).toBeVisible();
    fake.reply('t1', 'c21', 'Because it sums.');
    await fake.deliver();
    await expect(toast(page)).toBeVisible();
    const icon = page.locator('.review-title-row #review-updates');
    await expect(icon).toHaveText('1');
    await page.clock.runFor(5_500);
    await expect(toast(page)).toHaveCount(0);
    await expect(icon).toHaveText('1');
    // More comes: the toast again, counting both; the icon shows them
    fake.reply('t1', 'c22', 'And starts empty.');
    await fake.deliver();
    await expect(toast(page)).toContainText('2 new replies');
    await icon.click();
    await expect(toast(page)).toHaveCount(0);
    await expect(icon).toHaveCount(0);
    await expect(page.locator('#review-threads [data-comment="c22"]')).toBeAttached();
  });
});

// ATM-982: a reply, a resolve or an edit is shown from atm's answer, which carries the chain it changed: the review isn't
// read again (its round's diff is what made each action wait). The fake's routes don't change, so a read would take
// the reply away again
// ATM-1157: a review no one listens to says so beside its decisions, which stay
test.describe('no one listening (ATM-1157)', () => {
  test('the review page says no one is listening, and Approve stays', async ({ page, tasksServer }) => {
    const fake = new ReviewFake(page, tasksServer);
    fake.data.listener = { kind: 'away', actor: 'claude:a' };
    await fake.open();
    const notice = page.locator('#review-listening');
    await expect(notice).toHaveText('No one is listening');
    await expect(notice).toHaveAttribute('title', /atm review adopt CR-/);
    await expect(page.locator('#review-turn')).toBeVisible();
  });
});

test.describe('a change shown from atm’s answer (ATM-982)', () => {
  test('a reply shows at once in its chain, the header and what the reader may do follow, nothing read again', async ({
    page,
    tasksServer,
  }) => {
    const fake = new ReviewFake(page, tasksServer);
    await fake.open('?file=src/app.rs');
    const t1 = fake.data.chains[0];
    const reply = { id: 'c30', author: fake.data.you, at: t1.comments[0].at, body: 'Applied at once.' };
    tasksServer.answerReviewChanges(201, {
      review: fake.reference,
      comment: 'c30',
      reply_to: 'c1',
      change: {
        review: fake.data.review,
        chain: {
          id: t1.id,
          anchor: t1.anchor,
          comments: [{ ...t1.comments[0], replies: [{ ...reply, resolved: null, replies: [], editable: true }] }],
        },
        needs_you: false,
        can: fake.data.can,
      },
    });
    const reads = () => tasksServer.reviewRequests.filter((r) => r.startsWith(fake.reference)).length;
    // In the threads (ATM-1137)
    const chain = page.locator('#review-threads [data-chain="t1"]');
    await chain.getByRole('button', { name: 'Reply' }).click();
    const before = reads();
    expect(before, 'the page was read once').toBeGreaterThan(0);
    await chain.locator('.chain-reply textarea').fill('Applied at once.');
    await chain.locator('.chain-reply').getByRole('button', { name: 'Reply' }).click();
    await expect(chain).toContainText('Applied at once.');
    await expect(page.locator('.review-header .review-needs')).toHaveCount(0);
    expect(reads(), 'the review isn’t read again').toBe(before);
  });
});

// ATM-982: each action, from its key to its result painted, within the interaction budget (performance.spec.ts's:
// 200 ms, twice that on CI). atm's answer is the fake's, at once: this is the page's own work, which waited on a whole
// read of the review before
const BUDGET_MS = 200 * (process.env.CI ? 2 : 1);

/** ⌘Enter (Ctrl) in the box `box`, then until `done` holds and two frames are painted: the ms it took */
function sendTimed(page: Page, box: string, done: string) {
  return page.evaluate(
    async ([box, done]) => {
      const check = new Function(`return (${done})`) as () => boolean;
      const frame = () => new Promise((r) => requestAnimationFrame(r));
      const start = performance.now();
      document
        .querySelector(box)!
        .dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true, bubbles: true }));
      while (!check()) await frame();
      await frame();
      await frame();
      return performance.now() - start;
    },
    [box, done],
  );
}

test.describe('each action within the interaction budget (ATM-982)', { tag: '@timed' }, () => {
  /** atm's answer to the next write: the chain `chain` made or changed, the header and permissions as they are */
  function answering(fake: ReviewFake, comment: string, chain: ReviewFake['data']['chains'][number]) {
    // The chain as atm sends it: its comments, without its place in a view
    const sent = { id: chain.id, anchor: chain.anchor, comments: chain.comments };
    fake.server.answerReviewChanges(201, {
      review: fake.reference,
      comment,
      change: { review: fake.data.review, chain: sent, needs_you: false, can: fake.data.can },
    });
  }

  test('a comment, sent with ⌘Enter, is in its line’s place', async ({ page, tasksServer }) => {
    const fake = new ReviewFake(page, tasksServer);
    await fake.open('?file=src/app.rs', { realClock: true });
    await diffOf(page, 'src/app.rs')
      .locator('.diff-new')
      .getByRole('button', { name: 'Line 40', exact: true })
      .first()
      .click();
    await box(page).fill('Half a thought');
    const t1 = fake.data.chains[0];
    answering(fake, 'c30', {
      ...t1,
      id: 't30',
      anchor: { ...t1.anchor, path: 'src/app.rs', lines: [40, 40], round: fake.data.view.round },
      comments: [{ ...t1.comments[0], id: 'c30', body: 'Half a thought', resolved: false, replies: [] }],
    });
    const ms = await sendTimed(page, '.diff-composer textarea', `document.querySelector('[data-chain="t30"]')`);
    expect(ms).toBeLessThan(BUDGET_MS);
  });

  test('a reply, sent with ⌘Enter, is under its comment', async ({ page, tasksServer }) => {
    const fake = new ReviewFake(page, tasksServer);
    await fake.open('?file=src/app.rs', { realClock: true });
    const t1 = fake.data.chains[0];
    const reply = { ...t1.comments[0], id: 'c31', body: 'Timed reply.', resolved: null, replies: [] };
    answering(fake, 'c31', { ...t1, comments: [{ ...t1.comments[0], replies: [reply] }] });
    // In the threads (ATM-1137); the diff has only its mark
    const chain = page.locator('#review-threads [data-chain="t1"]');
    await chain.getByRole('button', { name: 'Reply' }).click();
    await chain.locator('.chain-reply textarea').fill('Timed reply.');
    const ms = await sendTimed(
      page,
      '#review-threads [data-chain="t1"] .chain-reply textarea',
      `document.querySelector('#review-threads [data-comment="c31"]')`,
    );
    expect(ms).toBeLessThan(BUDGET_MS);
  });
});

test.describe('rounds and decisions while composing (§3.10)', () => {
  test('a new round never switches the view: the round shown stays, the header offers the new one', async ({
    page,
    tasksServer,
  }) => {
    const fake = new ReviewFake(page, tasksServer);
    await typing(page, fake);
    fake.newRound([...fake.data.view.files.filter((f) => f.path !== 'docs/notes.md')]);
    await fake.deliver();
    // Still round 2 (ATM-1140: the new round held behind the toast, offered over the round menu)
    await expect(page.locator('#review-round')).toHaveText('Round 2');
    await expect(page.locator('#review-new-round')).toContainText('Round 3');
    await expect(diffOf(page, 'docs/notes.md')).toBeAttached();
    await expect(box(page)).toHaveValue('Half a thought');
  });

  test('a decision by someone else while composing: the decisions follow, the comment is kept and can still be posted', async ({
    page,
    tasksServer,
  }) => {
    const fake = new ReviewFake(page, tasksServer);
    await typing(page, fake);
    fake.decide('approved');
    await fake.deliver();
    await expect(page.getByRole('button', { name: 'Approve', exact: true })).toHaveCount(0);
    await expect(box(page)).toHaveValue('Half a thought');
    await page.locator('.diff-composer .composer-now').click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'POST', path: '/CR-7/comments', body: { body: 'Half a thought', lines: [40, 40] } });
  });
});

test.describe('where a comment lands (§3.2)', () => {
  const CASES = [
    { name: 'on the new side of the round shown', query: '?file=src/app.rs', side: 'new', round: 2 },
    { name: 'on the old side', query: '?file=src/app.rs', side: 'old', round: 2 },
    {
      name: 'in a view across rounds (round 2 since round 1)',
      query: '?file=src/app.rs&round=2&against=1',
      side: 'new',
      round: 2,
    },
  ] as const;
  for (const c of CASES)
    test(`a comment ${c.name} is sent with its round, side and lines`, async ({ page, tasksServer }) => {
      const fake = new ReviewFake(page, tasksServer);
      await fake.open(c.query);
      await diffOf(page, 'src/app.rs')
        .locator(`.diff-${c.side}`)
        .getByRole('button', { name: 'Line 40', exact: true })
        .first()
        .click();
      await box(page).fill('Here.');
      await page.locator('.diff-composer .composer-now').click();
      await expect
        .poll(() => tasksServer.reviewChanges.at(-1))
        .toMatchObject({
          method: 'POST',
          path: '/CR-7/comments',
          body: { path: 'src/app.rs', side: c.side, lines: [40, 40], round: c.round, body: 'Here.' },
        });
    });
});

test.describe('your own actions (§3.4)', () => {
  test('a comment shows at once, before atm answers', async ({ page, tasksServer }) => {
    test.fail(true, 'ATM-982: a comment shows only once atm has answered and the page asked for the review again');
    const fake = new ReviewFake(page, tasksServer);
    await typing(page, fake);
    const release = fake.holdWrites();
    await page.locator('.diff-composer .composer-now').click();
    await expect(diffOf(page, 'src/app.rs').getByText('Half a thought')).toBeVisible();
    release();
  });

  test('a Resolve shows at once, and a slow answer confirms it later', async ({ page, tasksServer }) => {
    const fake = new ReviewFake(page, tasksServer);
    await fake.open('?file=src/app.rs');
    // In the threads (ATM-1137); its mark in the diff follows
    const chain = page.locator('#review-threads [data-chain="t1"]');
    const release = fake.holdWrites();
    await chain.getByRole('button', { name: /Resolve/ }).click();
    await expect(diffOf(page, 'src/app.rs').locator('.thread-mark[data-chain="t1"]')).toHaveAttribute(
      'data-resolved',
      '',
    );
    await expect(chain).toHaveAttribute('data-resolved', '');
    release();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'PATCH', body: { resolved: true } });
    await expect(chain).toHaveAttribute('data-resolved', '');
  });

  test('a refused comment is put back in its box, with atm’s reason', async ({ page, tasksServer }) => {
    const fake = new ReviewFake(page, tasksServer);
    await typing(page, fake);
    fake.refuseWrites(409, 'CR-7 changed since you opened it.');
    await page.locator('.diff-composer .composer-now').click();
    await expect(page.locator('.diff-composer-problem')).toContainText('CR-7 changed since you opened it.');
    await expect(box(page)).toHaveValue('Half a thought');
  });
});

test.describe('jumps (§3.8)', () => {
  const NO_JUMPS = 'ATM-913: the page design has no jumps between a thread and its place yet';

  test('a thread in the threads jumps to its line in the diff, and back', async ({ page, tasksServer }) => {
    test.fail(true, NO_JUMPS);
    const fake = new ReviewFake(page, tasksServer);
    await fake.open();
    const listed = page.locator('#review-threads [data-chain="t1"]');
    const jump = listed.getByRole('button', { name: 'Show in the diff' });
    await expect(jump).toBeVisible();
    await jump.click();
    await expect(diffOf(page, 'src/app.rs').locator('[data-chain="t1"]')).toBeInViewport();
    await page.getByRole('button', { name: 'Back to the comments' }).click();
    await expect(listed).toBeInViewport();
  });

  test('a thread’s lines, clicked in the threads, scroll its mark into view, each click', async ({
    page,
    tasksServer,
  }) => {
    const fake = new ReviewFake(page, tasksServer);
    fake.comment('c23', 'src/app.rs', 100, 'And here?');
    await fake.open('');
    const mark = page.locator('.thread-mark[data-chain="t-c23"]');
    const where = page.locator('#review-threads [data-chain="t-c23"] .chain-where-link');
    await where.click();
    await expect(page).toHaveURL(/comment=c23/);
    await expect(mark).toBeInViewport();
    // Scrolled away, the same link (the address unchanged) goes there again
    await page.locator('.review-diffs').hover();
    await page.mouse.wheel(0, -5000);
    await expect(mark).not.toBeInViewport();
    await where.click();
    await expect(mark).toBeInViewport();
  });

  test('next and previous thread, and a thread made on another round', async ({ page, tasksServer }) => {
    test.fail(true, NO_JUMPS);
    const fake = new ReviewFake(page, tasksServer);
    fake.comment('c30', 'src/app.rs', 100, 'Down here.');
    await fake.open('?file=src/app.rs');
    await expect(page.getByRole('button', { name: 'Next thread' })).toBeVisible();
    await page.getByRole('button', { name: 'Next thread' }).click();
    await expect(page.locator('[data-chain="t-c30"]')).toBeInViewport();
    await page.getByRole('button', { name: 'Previous thread' }).click();
    await expect(page.locator('[data-chain="t1"]')).toBeInViewport();
  });
});

test.describe('rounds of images, binary files and a submodule (§3.1)', () => {
  test('a changed image is shown old and new, side by side', async ({ page, tasksServer }) => {
    const fake = new ReviewFake(page, tasksServer);
    fake.withFile({
      path: 'docs/shot.png',
      old_path: 'docs/shot.png',
      status: 'modified',
      binary: true,
      submodule: null,
      patch: '',
      before: 'base',
      after: 'r2',
    });
    await fake.open('?file=docs/shot.png');
    const view = page.locator('.review-file-card[data-file="docs/shot.png"]');
    await expect(view.locator('img[src*="shot.png"]')).toHaveCount(2);
  });

  test('a binary file says it is binary, never an empty diff', async ({ page, tasksServer }) => {
    const fake = new ReviewFake(page, tasksServer);
    fake.withFile({
      path: 'data/blob.bin',
      old_path: 'data/blob.bin',
      status: 'added',
      binary: true,
      submodule: null,
      patch: '',
      before: null,
      after: 'r2',
    });
    await fake.open('?file=data/blob.bin');
    await expect(page.locator('.review-file-card[data-file="data/blob.bin"]')).toContainText(/binary/i);
  });

  test('a submodule moved shows the commits it moved between', async ({ page, tasksServer }) => {
    const fake = new ReviewFake(page, tasksServer);
    fake.withFile({
      path: 'lib',
      old_path: 'lib',
      status: 'modified',
      binary: false,
      submodule: { from: 'aaaaaaa1', to: 'bbbbbbb2', repository: null },
      patch: '',
      before: 'base',
      after: 'r2',
    });
    await fake.open('?file=lib');
    const card = page.locator('.review-file-card[data-file="lib"]');
    await expect(card).toContainText('aaaaaaa');
    await expect(card).toContainText('bbbbbbb');
  });
});

test.describe('two tabs, and the feed coming back', () => {
  test('two tabs on one review each keep the comment typed in them as an update arrives', async ({
    page,
    tasksServer,
  }) => {
    const fake = new ReviewFake(page, tasksServer);
    await typing(page, fake);
    const other = await fake.openTab('?file=src/app.rs');
    await diffOf(other, 'src/app.rs')
      .locator('.diff-new')
      .getByRole('button', { name: 'Line 80', exact: true })
      .first()
      .click();
    await box(other).fill('From the other tab');
    fake.reply('t1', 'c21', 'Because it sums.');
    await fake.deliver();
    await expect(box(page)).toHaveValue('Half a thought');
    await expect(box(other)).toHaveValue('From the other tab');
  });

  test('the feed dropping says so, and coming back takes the page up where it was', async ({ page, tasksServer }) => {
    const fake = new ReviewFake(page, tasksServer);
    await typing(page, fake);
    fake.dropFeed();
    await fake.deliver();
    await expect(page.getByText('atm serve isn’t answering')).toBeVisible();
    fake.restoreFeed().reply('t1', 'c21', 'Because it sums.');
    await fake.deliver();
    await expect(page.getByText('atm serve isn’t answering')).toHaveCount(0);
    await expect(box(page)).toHaveValue('Half a thought');
  });
});
