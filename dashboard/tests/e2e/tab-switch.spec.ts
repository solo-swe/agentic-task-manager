import type { Page } from '@playwright/test';
import { expect, projectDocument, test, type TasksServer } from './helpers';

const SWITCHES = 6;

function longReview(tasksServer: TasksServer) {
  tasksServer.use('standard');
  const header = {
    id: 'r2',
    reference: 'CR-2',
    number: 2,
    title: 'A long review',
    status: 'waiting',
    tasks: [],
    author: 'claude:a',
    reviewers: [],
    created: '2026-11-17T10:00:00Z',
    updated: '2026-11-17T10:00:00Z',
  };
  const head = ['line 1', 'line 2', 'line 3'];
  const sizes = Array.from({ length: 94 }, (_, i) => (i % 31 === 0 ? 600 : i % 7 === 0 ? 120 : 12));
  const files = sizes.map((count, i) => {
    const path = `src/d${String(Math.floor(i / 10)).padStart(2, '0')}/f${String(i).padStart(3, '0')}.rs`;
    const added = Array.from({ length: count }, (_, n) => `let value_${n} = "${'x'.repeat(n % 5 === 0 ? 240 : 30)}";`);
    const doc = (lines: string[]) =>
      projectDocument(path, lines.join('\n') + '\n', { kind: 'code', language: 'rust', line_offset: 1 });
    tasksServer.setRevisionDocument(`b${i}`, doc(head)).setRevisionDocument(`a${i}`, doc([...head, ...added]));
    return {
      path,
      old_path: path,
      status: 'modified',
      binary: false,
      patch:
        `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1,3 +1,${count + 3} @@\n line 1\n line 2\n line 3\n` +
        added.map((l) => `+${l}`).join('\n') +
        '\n',
      before: `b${i}`,
      after: `a${i}`,
      annotated_at: `a${i}`,
    };
  });
  tasksServer
    .setReviews({ reviews: [{ review: header, branch: null, chains: 0, open: 0, needs_you: true }], you: 'Ana' })
    .setReview('CR-2', {
      review: header,
      summary: '',
      branch: null,
      rounds: [{ number: 1, kind: { kind: 'range' }, files: [], by: 'claude:a', at: '' }],
      chains: Array.from({ length: 30 }, (_, i) => ({
        id: `t${i}`,
        anchor: { round: 1, path: null, side: 'new', lines: null, quote: null },
        comments: [
          {
            id: `c${i}`,
            author: 'Ana',
            at: '2026-11-17T10:00:00Z',
            body: `Point ${i}: ${'a remark long enough to take a few lines in the threads. '.repeat(3)}`,
            resolved: false,
            replies: [],
          },
        ],
        placed: null,
        drifted: null,
      })),
      view: { round: 1, against: null, files },
      needs_you: true,
      you: 'Ana',
    });
  return `/projects/${tasksServer.projectId}/reviews/CR-2`;
}

interface SwitchFrames {
  shownAt: number;
  settledAt: number;
  frames: number;
  moved: number;
  blank: number;
  states: string[];
}

async function switchBack(page: Page, tab: number): Promise<SwitchFrames> {
  return page.evaluate(async (at) => {
    const frame = () => new Promise<number>((r) => requestAnimationFrame(r));
    const shot = () => {
      const diffs = document.querySelector<HTMLElement>('#review-page .review-diffs');
      if (!diffs) return null;
      const top = diffs.getBoundingClientRect().top;
      const card = [...diffs.querySelectorAll<HTMLElement>('.review-file-card')].find(
        (c) => c.getBoundingClientRect().bottom > top + 1,
      );
      const lines = diffs.querySelectorAll('.diff-line').length;
      return `${card?.dataset.file ?? ''} ${Math.round((card?.getBoundingClientRect().top ?? 0) - top)} ${lines}`;
    };
    const tabs = [...document.querySelectorAll<HTMLElement>('[role="tab"][id^="app-tab-"]')].filter(
      (t) => !t.closest('#app-sidebar-projects'),
    );
    const start = performance.now();
    tabs[at].click();
    const seen: { t: number; shot: string | null }[] = [];
    const stages: Record<string, number> = {};
    const stage = (name: string, selector: string) => {
      if (stages[name] === undefined && document.querySelector(selector))
        stages[name] = Math.round(performance.now() - start);
    };
    const watch = new MutationObserver(() => {
      stage('tab', '#reviews-tab');
      stage('page', '#review-page');
      stage('cards', '.review-file-card');
      stage('threads', '#review-threads [data-comment]');
      stage('line', '.diff-line');
    });
    watch.observe(document.body, { childList: true, subtree: true });
    const asked = performance.getEntriesByType('resource').length;
    let still = 0;
    while (still < 20 && seen.length < 600) {
      await frame();
      const t = performance.now() - start;
      const now = shot();
      still = seen.length && seen[seen.length - 1].shot === now ? still + 1 : 0;
      seen.push({ t, shot: now });
    }
    const last = seen[seen.length - 1].shot;
    const shownAt = seen.find((s) => s.shot !== null)?.t ?? -1;
    const firstFinal = seen.findIndex((s, i) => s.shot === last && seen.slice(i).every((x) => x.shot === last));
    const shown = seen.filter((s) => s.shot !== null);
    return {
      shownAt: Math.round(shownAt),
      settledAt: Math.round(seen[firstFinal].t),
      frames: firstFinal + 1,
      moved: new Set(shown.slice(0, shown.length).map((s) => s.shot)).size - 1,
      blank: seen.slice(0, firstFinal).filter((s) => s.shot === null).length,
      states: [
        JSON.stringify({ ...stages, requests: performance.getEntriesByType('resource').length - asked }),
        ...seen.slice(0, firstFinal + 1).map((s) => `${Math.round(s.t)}: ${s.shot}`),
      ],
    };
  }, tab);
}

test.describe('switching tabs back and forth', () => {
  test.skip(!process.env.ATM_MEASURE, 'a measurement that prints its numbers: ATM_MEASURE=1 runs it');

  test('a long review, scrolled deep, shown again after another tab: measured (ATM-1499) @webkit', async ({
    page,
    tasksServer,
  }) => {
    test.setTimeout(120_000);
    await tasksServer.asApp();
    await page.addInitScript(() => sessionStorage.setItem('atm-review-sidebars:r2', '[]'));
    tasksServer.link(longReview(tasksServer));
    await page.goto('/');
    await expect(page.locator('.review-file-card')).toHaveCount(94);
    await expect(page.locator('.diff-line').first()).toBeVisible();
    const diffs = page.locator('.review-diffs');
    const box = (await diffs.boundingBox())!;
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    for (let i = 0; i < 40; i++) await page.mouse.wheel(0, 600);
    await page.waitForTimeout(500);

    const kept = await page.evaluate(async () => {
      const frame = () => new Promise<number>((r) => requestAnimationFrame(r));
      const root = document.querySelector<HTMLElement>('#review-page')!;
      const diffs = root.querySelector<HTMLElement>('.review-diffs')!;
      const place = () => `${diffs.scrollTop} ${root.querySelector('.review-files')!.scrollTop}`;
      const ways: Record<string, [string, string]> = {
        contentVisibility: ['contentVisibility', 'hidden'],
        visibility: ['visibility', 'hidden'],
        display: ['display', 'none'],
      };
      const found: Record<string, { times: number[]; same: boolean }> = {};
      for (const [name, [property, value]] of Object.entries(ways)) {
        const before = place();
        const times: number[] = [];
        for (let i = 0; i < 6; i++) {
          root.style.setProperty(
            property.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`),
            value,
          );
          root.inert = true;
          await frame();
          await frame();
          const start = performance.now();
          root.style.removeProperty(property.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`));
          root.inert = false;
          void root.offsetHeight;
          const drawn = await frame();
          times.push(Math.round((drawn - start) * 10) / 10);
        }
        found[name] = { times, same: place() === before };
      }
      return found;
    });
    console.log(`a mounted long review hidden and shown again (${test.info().project.name}):`, JSON.stringify(kept));

    await tasksServer.pushLink(`/projects/${tasksServer.projectId}/list`);
    const tabs = page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)');
    await expect(tabs).toHaveCount(2);
    await expect(page.locator('#review-page')).toHaveCount(0);

    const runs: (SwitchFrames & { commands: string[] })[] = [];
    for (let i = 0; i < SWITCHES; i++) {
      const before = tasksServer.commands.length;
      const frames = await switchBack(page, 0);
      runs.push({ ...frames, commands: tasksServer.commands.slice(before).map((c) => c.command) });
      await tabs.nth(1).click();
      await expect(page.locator('#review-page')).toHaveCount(0);
      await page.waitForTimeout(200);
    }
    console.log(`tab switch back to a long review (${test.info().project.name}):`, JSON.stringify(runs));
  });

  test('what a mounted page holds: the long review, the board and the list, in nodes and heap (ATM-1499)', async ({
    page,
    tasksServer,
  }) => {
    test.setTimeout(120_000);
    await tasksServer.asApp();
    await page.addInitScript(() => sessionStorage.setItem('atm-review-sidebars:r2', '[]'));
    const address = longReview(tasksServer);
    const cdp = await page.context().newCDPSession(page);
    await cdp.send('Performance.enable');
    const held = async () => {
      await page.waitForTimeout(300);
      await cdp.send('HeapProfiler.collectGarbage');
      const { metrics } = await cdp.send('Performance.getMetrics');
      const of = (name: string) => metrics.find((m) => m.name === name)!.value;
      return {
        nodes: of('Nodes'),
        heapMb: Math.round(of('JSHeapUsedSize') / 1e5) / 10,
        shown: await page.evaluate(() => document.querySelectorAll('#app-main *').length),
      };
    };
    tasksServer.link(`/projects/${tasksServer.projectId}/list`);
    await page.goto('/');
    await expect(page.locator('.list-group').first()).toBeVisible();
    const list = await held();
    await tasksServer.pushLink(`/projects/${tasksServer.projectId}/kanban`);
    await expect(page.getByRole('link', { name: 'Fix session timeout' })).toBeVisible();
    const board = await held();
    await tasksServer.pushLink(address);
    await expect(page.locator('.review-file-card')).toHaveCount(94);
    await expect(page.locator('.diff-line').first()).toBeVisible();
    const review = await held();
    const diffs = page.locator('.review-diffs');
    const box = (await diffs.boundingBox())!;
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    for (let i = 0; i < 40; i++) await page.mouse.wheel(0, 600);
    const scrolled = await held();
    await page.locator('[role="tab"][id^="app-tab-"]:not(#app-sidebar-projects *)').nth(0).click();
    await expect(page.locator('#review-page')).toHaveCount(0);
    const left = await held();
    console.log('held by the page shown:', JSON.stringify({ list, board, review, scrolled, left }));
  });
});
