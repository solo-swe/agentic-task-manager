import type { Locator, Page } from '@playwright/test';
import {
  addressOf,
  expect,
  loadFixture,
  openDashboard,
  openView,
  projectDocument,
  summary,
  test,
  type TasksServer,
} from './helpers';
import { E2E_SESSION } from './session.mjs';

// The reviews tab and a review's page (docs/code-review-design.md §3.11, ATM-574), and the diff viewer in it (§3.7,
// ATM-573): the fixture plays atm serve's review routes (the list, a review's page for a view, a round's sides by
// revision) and records the changes the page sends. A review's page is a window of its own: the list opens it in a
// browser tab, with its Overview, Diffs and Comments tabs.

/** A test that runs in WebKit too (the `webkit` project, ATM-655): the app's engine on macOS, where the diff viewer's
 * layout and scrolling have differed from Chromium's */
const WEBKIT_TOO = { tag: '@webkit' };

const lines = (n: number, change: (i: number) => string | null = () => null) =>
  Array.from({ length: n }, (_, i) => change(i + 1) ?? `line ${i + 1}`).join('\n') + '\n';

/** A Rust file of 40 lines, round 2 changing lines 3 and 30 (and adding one after 30) */
const OLD_A = lines(40);
const NEW_A = lines(40, (i) => (i === 3 ? 'LINE 3' : i === 30 ? 'line 30\nline 30b' : null));
const PATCH_A = [
  'diff --git a/src/a.rs b/src/a.rs',
  '--- a/src/a.rs',
  '+++ b/src/a.rs',
  '@@ -2,3 +2,3 @@',
  ' line 2',
  '-line 3',
  '+LINE 3',
  ' line 4',
  '@@ -29,3 +29,4 @@',
  ' line 29',
  ' line 30',
  '+line 30b',
  ' line 31',
  '',
].join('\n');
const NEW_B = '# Design\n\nThe plan.\n';
const PATCH_B =
  'diff --git a/docs/b.md b/docs/b.md\nnew file mode 100644\n--- /dev/null\n+++ b/docs/b.md\n@@ -0,0 +1,3 @@\n+# Design\n+\n+The plan.\n';
const PATCH_C = 'diff --git a/README.md b/README.md\n--- a/README.md\n+++ b/README.md\n@@ -1 +1 @@\n-Old\n+New\n';
/** A Markdown file changed in place: both sides */
const OLD_D = '# Plan\n\nFirst step.\n\nOld ending.\n';
const NEW_D = '# Plan\n\nFirst step.\n\nNew ending.\n';
const PATCH_D =
  'diff --git a/docs/plan.md b/docs/plan.md\n--- a/docs/plan.md\n+++ b/docs/plan.md\n@@ -5 +5 @@\n-Old ending.\n+New ending.\n';

/** An hour before the run: a decided review is among the recent ones whatever day the suite runs (after
 * `RECENT_DAYS`, the list folds it under *Older*) */
const RECENTLY = new Date(Date.now() - 60 * 60_000).toISOString();

const header = (n: number, status = 'waiting', more: Record<string, unknown> = {}) => ({
  id: `r${n}`,
  reference: `CR-${n}`,
  number: n,
  title: `Review ${n}`,
  status,
  tasks: ['T-001'],
  author: 'claude:a',
  reviewers: [],
  created: RECENTLY,
  updated: RECENTLY,
  ...more,
});

const comment = (id: string, body: string, resolved: boolean | null = false) => ({
  id,
  author: 'Ana',
  at: '2026-11-17T10:00:00Z',
  body,
  resolved,
  replies: [] as unknown[],
});

const file = (path: string, patch: string, status = 'modified', before: string | null = 'base1') => ({
  path,
  old_path: path,
  status,
  binary: false,
  patch,
  before,
  after: 'head3',
});

/** CR-2's page: three rounds, three files, a chain in place, a drifted one, one on the review (`setReview` adds atm's
 * answers on it, `can` and `editable`, unless it gives them) */
function reviewPage(more: Record<string, unknown> = {}) {
  return {
    review: header(2),
    summary: 'Trims the names.',
    branch: 'dev/1',
    // Commit ranges, whose commits hold every file (a files round's tree holds only its own: ATM-1105)
    rounds: [1, 2, 3].map((number) => ({
      number,
      kind: { kind: 'range', base: 'base1', head: `head${number}` },
      files: [],
      by: 'claude:a',
      at: '',
    })),
    chains: [
      {
        id: 't1',
        anchor: { round: 3, path: 'src/a.rs', side: 'new', lines: [3, 3], quote: 'LINE 3' },
        comments: [comment('c1', 'Why upper case?')],
        placed: [3, 3],
        drifted: null,
      },
      {
        id: 't2',
        anchor: { round: 1, path: 'src/a.rs', side: 'new', lines: [7, 8], quote: 'gone' },
        comments: [comment('c2', 'This went away.')],
        placed: [7, 8],
        drifted: { round: 1, lines: [7, 8] },
      },
      {
        id: 't3',
        anchor: { round: 1, path: null, side: 'new', lines: null, quote: null },
        comments: [comment('c3', 'Nice and small.', true)],
        placed: null,
        drifted: null,
      },
    ],
    view: {
      round: 3,
      against: null,
      files: [file('src/a.rs', PATCH_A), file('docs/b.md', PATCH_B, 'added', null), file('README.md', PATCH_C)],
    },
    needs_you: true,
    you: 'Ana',
    ...more,
  };
}

/** 60 chains on the review, 180 long comments (c10 to c189), each with a list, a TypeScript block and a table (ATM-789) */
function manyComments() {
  const body = (n: number) =>
    `## Point ${n}\n\nA long comment, with **bold**, \`code\` and a [link](docs/x.md).\n\n` +
    Array.from({ length: 8 }, (_, i) => `- item ${i}: ${'words '.repeat(12)}`).join('\n') +
    '\n\n```ts\n' +
    Array.from({ length: 30 }, (_, i) => `const v${i} = compute(${i}, "${'x'.repeat(20)}");`).join('\n') +
    '\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n';
  return Array.from({ length: 60 }, (_, i) => ({
    id: `t${i + 10}`,
    anchor: { round: 3, path: null, side: 'new', lines: null, quote: null },
    comments: [0, 1, 2].map((j) => comment(`c${i * 3 + j + 10}`, body(i * 3 + j))),
    placed: null,
    drifted: null,
  }));
}

/** The fixture's project, with CR-1 and CR-2 listed and CR-2's page and sides served; on `path` */
async function openReviews(page: Page, tasksServer: TasksServer, path = '') {
  tasksServer
    .setReviews({
      reviews: [
        { review: header(2), branch: 'dev/1', chains: 3, open: 2, needs_you: true },
        { review: header(1, 'approved', { author: null }), branch: null, chains: 0, open: 0, needs_you: false },
      ],
      you: 'Ana',
    })
    .setReview('CR-2', reviewPage())
    .setRevisionDocument(
      'base1',
      projectDocument('src/a.rs', OLD_A, { kind: 'code', language: 'rust', line_offset: 1 }),
    )
    .setRevisionDocument(
      'head3',
      projectDocument('src/a.rs', NEW_A, { kind: 'code', language: 'rust', line_offset: 1 }),
    )
    .setRevisionDocument('head3', projectDocument('docs/b.md', NEW_B))
    .setRevisionDocument('base1', projectDocument('docs/plan.md', OLD_D))
    .setRevisionDocument('head3', projectDocument('docs/plan.md', NEW_D))
    .setRevisionDocument('base1', projectDocument('README.md', 'Old\n', { kind: 'text', line_offset: 1 }))
    .setRevisionDocument('head3', projectDocument('README.md', 'New\n', { kind: 'text', line_offset: 1 }));
  await openDashboard(page, tasksServer, 'standard', { tab: 'reviews' });
  if (path) await page.goto(`/projects/${tasksServer.projectId}/reviews/${path}`);
}

const reviewPath = (tasksServer: TasksServer, rest = '') => `/projects/${tasksServer.projectId}/reviews${rest}`;

/** The page's address without its Sprint filter (the fixture's project has sprints, which the page keeps) */
function shown(page: Page): string {
  const url = new URL(addressOf(page), 'http://x');
  url.searchParams.delete('sprint');
  return url.pathname + decodeURIComponent(url.search);
}

const card = (page: Page, path: string) => page.locator(`.review-file-card[data-file="${path}"]`);
const diffOf = (page: Page, path: string) => page.locator(`.diff-view[data-path="${path}"]`);
/** Round `round` shown against round `against` (0: the baseline), picked at the range's two ends (CR-487 c15) */
async function pickRounds(page: Page, round: number, against: number) {
  await page.locator('#review-round').click();
  await page.locator(`#review-round-menu [data-round="${round}"]`).click();
  await expect(page.locator('#review-round-menu')).toHaveCount(0);
  await expect(page.locator('#review-round')).toHaveText(`Round ${round}`);
  await page.locator('#review-against').click();
  await page.locator(`#review-against-menu [data-round="${against}"]`).click();
  await expect(page.locator('#review-against-menu')).toHaveCount(0);
  await expect(page.locator('#review-against')).toHaveText(against ? `Round ${against}` : 'baseline');
}
/** Others' updates held (ATM-1140): the icon beside the poke puts them on the page. Pressed from the keyboard, so the
 * mouse stays where the reader left it (over a line, its hover button stays) */
async function showUpdates(page: Page) {
  const show = page.locator('#review-updates');
  await show.press('Enter');
  await expect(show).toHaveCount(0);
}
/** What the held updates' icon says came (its toast goes after a few seconds; the icon stays) */
const heldSay = (page: Page) => page.locator('#review-updates');
/** The toolbar's Layout combo (ATM-1138): open, `pick` done in it, closed again */
async function inLayoutMenu(page: Page, pick: (menu: Locator) => Promise<void>) {
  await page.locator('#review-layout').click();
  const menu = page.locator('#review-layout-menu');
  await expect(menu).toBeVisible();
  await pick(menu);
  if (await menu.isVisible()) await page.keyboard.press('Escape');
  await expect(menu).toHaveCount(0);
}
async function pickLayout(page: Page, name: 'Split' | 'Unified' | 'Final') {
  await inLayoutMenu(page, (menu) => menu.locator(`[data-layout="${name.toLowerCase()}"]`).click());
  await expect(page.locator('#review-layout')).toContainText(name);
}
/** Wrap long lines set on or off in the Layout combo, whichever it was */
async function setWrap(page: Page, on: boolean) {
  await inLayoutMenu(page, async (menu) => {
    const item = menu.locator('#review-wrap');
    if ((await item.getAttribute('aria-checked')) !== String(on)) await item.click();
    await expect(item).toHaveAttribute('aria-checked', String(on));
  });
}
/** Whether Wrap long lines is on, read in the Layout combo */
async function expectWrap(page: Page, on: boolean) {
  await inLayoutMenu(page, (menu) => expect(menu.locator('#review-wrap')).toHaveAttribute('aria-checked', String(on)));
}
/** CR-2's page, its first file's lines drawn */
async function openDiffs(page: Page, tasksServer: TasksServer, rest = '') {
  await openReviews(page, tasksServer, `CR-2${rest}`);
  await expect(diffOf(page, 'src/a.rs').getByRole('button', { name: 'Line 3', exact: true }).first()).toBeVisible();
  await drawn(diffOf(page, 'src/a.rs'));
}

/** What a refresh did to each file's diff (ATM-910): the DOM changes in its text (its chains aside), whether one of its
 * CompMD blocks went back to loading (a blank), its lines when watched and the fewest it showed meanwhile */
type Redraws = Record<string, { changes: number; blank: boolean; lines: number; fewest: number }>;

/** Start watching `paths`' diffs for redraws, read with `redraws` */
async function watchRedraws(page: Page, paths: string[]) {
  await page.evaluate((ps) => {
    const outside = (n: Node | null) =>
      !(n instanceof Element ? n : n?.parentElement)?.closest('[data-chain], .diff-elsewhere');
    const seen: Redraws = {};
    (window as unknown as { __redraws: Redraws }).__redraws = seen;
    for (const p of ps) {
      const view = document.querySelector(`.diff-view[data-path="${CSS.escape(p)}"]`)!;
      const count = () => view.querySelectorAll('.diff-line').length;
      const mine: Redraws[string] = { changes: 0, blank: false, lines: count(), fewest: count() };
      seen[p] = mine;
      new MutationObserver((records) => {
        mine.changes += records.filter((r) => outside(r.target)).length;
        mine.fewest = Math.min(mine.fewest, count());
        if ([...view.querySelectorAll('.compmd:not([data-compmd="ready"])')].some(outside)) mine.blank = true;
      }).observe(view, { childList: true, subtree: true, characterData: true, attributes: true });
    }
  }, paths);
}

const redraws = (page: Page) => page.evaluate(() => (window as unknown as { __redraws: Redraws }).__redraws);

/** CompMD done drawing what `within` holds (ATM-780, ATM-781): until then its lines still move, and a test that measures
 * a line first and points at it after can point at another. A text that changes (more lines shown) goes back to
 * `loading` before it is drawn again, so this waits for that drawing too */
async function drawn(within: Locator) {
  await expect(within.locator('.compmd[data-compmd="ready"]').first()).toBeAttached();
  await expect(within.locator('.compmd:not([data-compmd="ready"])')).toHaveCount(0);
}

test.describe('the reviews tab', () => {
  test('lists the project’s reviews, which need you, and searches and filters them through the server', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    await expect(page.locator('#tab-reviews')).toHaveAttribute('aria-selected', 'true');
    const rows = page.locator('.review-row');
    await expect(rows).toHaveCount(2);
    await expect(rows.first()).toHaveAttribute('data-review', 'CR-2');
    await expect(rows.first()).toHaveClass(/needs-you/);
    await expect(rows.nth(1)).toContainText('no author yet');
    await page.getByRole('searchbox', { name: 'Search reviews' }).fill('names');
    await expect.poll(() => tasksServer.reviewRequests.at(-1)).toBe('?q=names');
    await page.getByRole('button', { name: 'Open', exact: true }).click();
    await expect.poll(() => tasksServer.reviewRequests.at(-1)).toBe('?q=names&status=open');
  });

  test('what waits for you (ATM-606): a count on the Code Reviews tab, and a review answered since you wrote marked', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.withOwnSummary(
      summary({ needs_you: { review: 0, blocked_on_user: 0, together: 0, code_reviews: 2 }, needs_you_reviews: [] }),
    );
    await openReviews(page, tasksServer);
    const tab = page.locator('#tab-reviews');
    await expect(page.locator('#reviews-waiting')).toHaveText('2');
    await expect(tab).toHaveAccessibleName(
      'Code Reviews, 2 waiting for you: a decision, a round, or an answer to read',
    );
    // CR-1, decided by nobody yet: answered since you last wrote
    tasksServer.setReviews({
      reviews: [
        { review: header(2), branch: 'dev/1', chains: 3, open: 2, needs_you: true, waiting: 'review' },
        {
          review: header(3, 'changes_requested'),
          branch: null,
          chains: 1,
          open: 1,
          needs_you: false,
          waiting: 'answered',
        },
      ],
      you: 'Ana',
    });
    await page.reload();
    const answered = page.locator('.review-row[data-review="CR-3"]');
    await expect(answered).toHaveClass(/needs-you/);
    await expect(answered.locator('.review-needs')).toHaveText('New reply');
    await expect(page.locator('.review-row[data-review="CR-2"] .review-needs')).toHaveText('Needs you');
    // Nothing waiting: no count
    tasksServer.withOwnSummary(summary({ needs_you: { review: 0, blocked_on_user: 0, together: 0, code_reviews: 0 } }));
    await page.reload();
    await expect(page.locator('.review-row')).toHaveCount(2);
    await expect(page.locator('#reviews-waiting')).toHaveCount(0);
    await expect(tab).toHaveAccessibleName('Code Reviews');
  });

  // ATM-610: unfiltered, the reviews in groups, what waits for you first; a filter shows the plain list
  test('the list in groups: waiting for your review first, how long it has waited; a filter lists them plainly', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    const daysAgo = (d: number) => new Date(Date.now() - d * 86_400_000).toISOString();
    tasksServer.setReviews({
      reviews: [
        {
          review: { ...header(4, 'approved'), updated: daysAgo(1) },
          branch: null,
          chains: 1,
          open: 0,
          needs_you: false,
        },
        {
          review: header(2),
          branch: 'dev/1',
          chains: 3,
          open: 2,
          needs_you: true,
          waiting: 'review',
          waiting_since: daysAgo(3),
        },
        { review: header(3, 'changes_requested'), branch: null, chains: 1, open: 1, needs_you: false },
      ],
      you: 'Ana',
    });
    await page.reload();
    const groups = page.locator('.review-group');
    await expect(groups).toHaveCount(3);
    await expect(groups.locator('.review-group-title')).toHaveText([
      'Waiting for your review 1',
      'With open comments 1',
      'Recently decided 1',
    ]);
    await expect(groups.first().locator('.review-row')).toHaveAttribute('data-review', 'CR-2');
    await expect(groups.first().locator('.review-waited')).toHaveText('Waited 3 days');
    // A filter: the plain list, in the server's order
    await page.getByRole('button', { name: 'Open', exact: true }).click();
    await expect(groups).toHaveCount(0);
    await expect(page.locator('.review-row')).toHaveCount(3);
  });

  // ATM-617: CR-13 written by a newer atm, with a status this one doesn't know: a row saying so, not a missing review
  test('a review atm can’t read is a row of its own, saying why, after the others', async ({ page, tasksServer }) => {
    await openReviews(page, tasksServer);
    tasksServer.setReviews({
      reviews: [{ review: header(2), branch: null, chains: 0, open: 0, needs_you: false }],
      unreadable: [{ folder: 'CR-13-3b8e', reference: 'CR-13', problem: 'no status frozen' }],
      you: 'Ana',
    });
    await page.reload();
    const rows = page.locator('.review-row');
    await expect(rows).toHaveCount(2);
    const unreadable = rows.nth(1);
    await expect(unreadable).toHaveAttribute('data-unreadable', 'CR-13');
    await expect(unreadable).toHaveText("CR-13 Can't be read no status frozen A newer atm may have written it.");
    await expect(unreadable.getByRole('link')).toHaveCount(0);
  });

  test('the search is in the title bar, where the tasks’ search is on the other tabs; All’s reviews have it too (ATM-738)', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    const search = page.locator('.topbar .topbar-charts .review-search-box');
    await expect(search).toHaveCount(1);
    await expect(page.locator('#review-list .review-search')).toHaveCount(0);
    // One search there, the page's own: not the tasks' search and Filters, which the reviews don't take
    await expect(page.locator('#task-search, #filters-toggle')).toHaveCount(0);
    // Before the pills, as the tasks' search is
    expect((await search.boundingBox())!.x).toBeLessThan((await page.locator('#progress-card').boundingBox())!.x);
    // "/" focuses it
    await page.locator('#review-list').click({ position: { x: 1, y: 1 } });
    await page.keyboard.press('/');
    await expect(page.getByRole('searchbox', { name: 'Search reviews' })).toBeFocused();
    // Another tab: the tasks' search is back
    await openView(page, 'kanban');
    await expect(page.locator('#task-search')).toHaveCount(1);
    await expect(search).toHaveCount(0);
    // All projects' Code Reviews
    await page.goto('/reviews');
    await expect(page.locator('#overview-reviews')).toBeVisible();
    await expect(page.locator('.topbar .review-search-box')).toHaveCount(1);
    await expect(page.locator('#overview-reviews .review-search')).toHaveCount(0);
  });

  test('opens with the last filter chosen, kept in the browser (not the search words); Clear forgets it', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    const open = page.getByRole('button', { name: 'Open', exact: true });
    const search = page.getByRole('searchbox', { name: 'Search reviews' });
    await search.fill('names');
    await open.click();
    await expect.poll(() => tasksServer.reviewRequests.at(-1)).toBe('?q=names&status=open');
    // A reload keeps both: they are the address's (ATM-697)
    await page.reload();
    await expect(open).toHaveAttribute('aria-pressed', 'true');
    await expect(search).toHaveValue('names');
    // The list opened afresh (an address naming no filter): the filter kept in the browser, not the words
    await page.goto(reviewPath(tasksServer));
    await expect(open).toHaveAttribute('aria-pressed', 'true');
    await expect(search).toHaveValue('');
    await expect.poll(() => tasksServer.reviewRequests.at(-1)).toBe('?status=open');
    await expect.poll(() => shown(page)).toBe(`${reviewPath(tasksServer)}?status=open`);
    await page.getByRole('button', { name: 'Clear' }).click();
    await expect(open).toHaveAttribute('aria-pressed', 'false');
    await page.reload();
    await expect(page.locator('.review-row')).toHaveCount(2);
    await expect(open).toHaveAttribute('aria-pressed', 'false');
    expect(tasksServer.reviewRequests.at(-1)).toBe('');
  });

  test('opens a review in place, and back; the one needing you next too', async ({ page, tasksServer }) => {
    await openReviews(page, tasksServer);
    await page.locator('.review-row[data-review="CR-2"] .review-link').click();
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    expect(shown(page)).toBe(reviewPath(tasksServer, '/CR-2'));
    expect(page.context().pages()).toHaveLength(1);
    await page.getByRole('link', { name: 'Code Reviews', exact: true }).click();
    await expect(page.locator('#review-list')).toBeVisible();
    expect(shown(page)).toBe(reviewPath(tasksServer));
    await page.getByRole('button', { name: /Next review needing you/ }).click();
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    await page.goBack();
    await expect(page.locator('#review-list')).toBeVisible();
  });

  // ATM-686 (Hakan): the back button goes back to where the review was opened from, saying where, not always to the
  // project's reviews; through the history, so Forward comes back to the review
  test.describe('the back button goes back where the review was opened from', () => {
    /** The fixture's project with T-004 in review through CR-2, on `tab`, CR-2's page served */
    async function withReviewedTask(page: Page, tasksServer: TasksServer, tab: 'kanban' | 'list') {
      const data = loadFixture('standard');
      Object.assign(
        data.tasks.find((t) => t.id === 'T-004')!,
        {
          status: 'in_review',
          code_reviews: [{ id: 'r2', ref: 'CR-2' }],
        },
      );
      tasksServer
        .setReviews({
          reviews: [{ review: header(2), branch: 'dev/1', chains: 3, open: 2, needs_you: true }],
          you: 'Ana',
        })
        .setReview('CR-2', reviewPage());
      await openDashboard(page, tasksServer, data, { tab });
    }
    const back = (page: Page) => page.locator('.review-back');

    test('from a Kanban card: back to the board; Forward to the review again', async ({ page, tasksServer }) => {
      await withReviewedTask(page, tasksServer, 'kanban');
      await page.locator('.kanban-card[data-id="T-004"] .card-review .review-link').click();
      await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
      await expect(back(page)).toHaveText('Kanban');
      await back(page).click();
      await expect(page.locator('#kanban')).toBeVisible();
      expect(new URL(page.url()).pathname).toBe(`/projects/${tasksServer.projectId}/kanban`);
      await page.goForward();
      await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    });

    // ATM-784 (IN-2): a decision adds no history entry, so one Back goes from the review to where it was opened from
    const decisions = [
      { decision: 'approve', from: 'waiting', to: 'approved' },
      { decision: 'request_changes', from: 'waiting', to: 'changes_requested' },
      { decision: 'close', from: 'live', to: 'closed' },
    ];
    for (const { decision, from, to } of decisions) {
      test(`after ${decision.replace('_', ' ')}: one Back to the board`, async ({ page, tasksServer }) => {
        await withReviewedTask(page, tasksServer, 'kanban');
        const chains = reviewPage().chains.map((c) => ({
          ...c,
          comments: c.comments.map((x) => ({ ...x, resolved: true })),
        }));
        tasksServer.setReview('CR-2', reviewPage({ review: header(2, from), chains }));
        await page.locator('.kanban-card[data-id="T-004"] .card-review .review-link').click();
        await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
        await expect(page.locator('.review-status')).toHaveClass(new RegExp(`status-${from}`));
        const depth = await page.evaluate(() => history.length);
        // What atm serves once it is decided: the review decided
        tasksServer.setReview('CR-2', reviewPage({ review: header(2, to), chains }));
        const made = tasksServer.reviewChanges.length;
        if (decision === 'approve') await page.locator('#review-approve').click();
        else {
          if (decision === 'close') {
            await page.locator('#review-more').click();
            await page.locator('#review-more-menu [data-more="close"]').click();
          } else await page.locator('#review-request-changes').click();
          await page.locator('#review-summary-body').fill('Not this way.');
          await page.locator(`[data-decision="${decision}"]`).click();
        }
        await expect.poll(() => tasksServer.reviewChanges.length).toBeGreaterThan(made);
        await expect(page.locator('.review-status')).toHaveClass(new RegExp(`status-${to}`));
        expect(await page.evaluate(() => history.length), 'no entry added').toBe(depth);
        await page.goBack();
        await expect(page.locator('#kanban')).toBeVisible();
        expect(new URL(page.url()).pathname).toBe(`/projects/${tasksServer.projectId}/kanban`);
      });
    }

    test('from a task’s details: back to them, open over the page they were on', async ({ page, tasksServer }) => {
      await withReviewedTask(page, tasksServer, 'list');
      await page.locator('.task-card[data-id="T-004"] .task-name').first().click();
      await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
      await page.locator('#detail-review .review-link').first().click();
      await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
      await expect(back(page)).toHaveText('T-004');
      await back(page).click();
      await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
      const url = new URL(page.url());
      expect([url.pathname, url.searchParams.get('task')]).toEqual([
        `/projects/${tasksServer.projectId}/list`,
        'T-004',
      ]);
    });

    // ATM-789 (IN-8, Hakan in CR-193): a review of many long comments, from a task's details and back. Its comments are
    // drawn in turns, the text as written until then, so the page shows at once; Back leaves nothing of the review, and
    // the details' × closes them
    test(
      'a review of many comments shows them as written until drawn; back, nothing of it is left',
      WEBKIT_TOO,
      async ({ page, tasksServer }) => {
        await withReviewedTask(page, tasksServer, 'list');
        tasksServer.setReview('CR-2', reviewPage({ chains: [...reviewPage().chains, ...manyComments()] }));
        await page.locator('.task-card[data-id="T-004"] .task-name').first().click();
        await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
        await page.locator('#detail-review .review-link').first().click();
        await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
        // The last comment is there as written, before its turn
        const last = page.locator('#review-conversation .chain-comment[data-comment="c189"]');
        await expect(last).toContainText('## Point 179');
        // Each drawn in its turn
        await expect(last.locator('.compmd')).toHaveAttribute('data-compmd', 'ready', { timeout: 30_000 });
        await expect(last.locator('h2')).toHaveText('Point 179');
        await back(page).click();
        await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
        expect(await page.locator('#review-page, #review-page iframe').count()).toBe(0);
        await page.locator('#detail-panel .detail-close').click();
        await expect(page.locator('#detail-overlay')).not.toHaveClass(/open/);
      },
    );

    test('with a task’s details opened over the review and closed, and another file, still back to the board', async ({
      page,
      tasksServer,
    }) => {
      await withReviewedTask(page, tasksServer, 'kanban');
      await page.locator('.kanban-card[data-id="T-004"] .card-review .review-link').click();
      await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
      // A task named in the review, its details over it, closed
      await page.locator('#review-page a[data-task="T-001"]').first().click();
      await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
      await page.keyboard.press('Escape');
      await expect(page.locator('#detail-overlay')).not.toHaveClass(/open/);
      await expect(back(page)).toHaveText('Kanban');
      await back(page).click();
      await expect(page.locator('#kanban')).toBeVisible();
    });

    test('opened on its own (its address typed, a link from elsewhere): up to its reviews', async ({
      page,
      tasksServer,
    }) => {
      await openReviews(page, tasksServer, 'CR-2');
      // Its reviews as their tab names them (ATM-964)
      await expect(back(page)).toHaveText('Code Reviews');
      const depth = await page.evaluate(() => history.length);
      await back(page).click();
      await expect(page.locator('#review-list')).toBeVisible();
      // In the review's place (ATM-696): no entry added, so Back doesn't come back to it
      expect(await page.evaluate(() => history.length)).toBe(depth);
    });

    test('from the Reviews list: back to it, through the history', async ({ page, tasksServer }) => {
      await openReviews(page, tasksServer);
      await page.locator('.review-row[data-review="CR-2"] .review-link').click();
      await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
      await expect(back(page)).toHaveText('Code Reviews');
      await back(page).click();
      await expect(page.locator('#review-list')).toBeVisible();
      await page.goForward();
      await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
    });
  });

  // ATM-697 (docs/tabs-and-navigation-design.md §4.4): everything a review's page and the list show has an address
  test.describe('an address for everything the reviews tab shows', () => {
    // ATM-1136: one page, no sub-tabs; the old sub-tabs' addresses still open it
    test('an old sub-tab’s address opens the review’s one page, the files, the diffs and the threads at once', async ({
      page,
      tasksServer,
    }) => {
      for (const section of ['diffs', 'comments']) {
        await openReviews(page, tasksServer, `CR-2/${section}`);
        await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-2');
        await expect(page.locator('.review-files')).toBeVisible();
        await expect(card(page, 'src/a.rs')).toBeVisible();
        await expect(page.locator('#review-threads #review-comments')).toBeVisible();
        await expect(page.locator('.review-back')).toHaveText('Code Reviews');
      }
    });

    test('a comment in view is in the query: going to it from the threads, a link to it, Back', async ({
      page,
      tasksServer,
    }) => {
      await openReviews(page, tasksServer, 'CR-2');
      await page.locator('#review-comments').getByRole('button', { name: 'src/a.rs · Line 3' }).click();
      await expect.poll(() => shown(page)).toBe(`${reviewPath(tasksServer, '/CR-2/diffs')}?file=src/a.rs&comment=c1`);
      // Marked in the threads, and its thread's mark in the diff (ATM-1137)
      await expect(page.locator('#review-threads .review-comment-in-view')).toHaveAttribute('data-comment', 'c1');
      await expect(page.locator('.thread-mark.review-comment-in-view')).toHaveAttribute('data-chain', 't1');
      await page.goBack();
      await expect.poll(() => shown(page)).toBe(reviewPath(tasksServer, '/CR-2'));
      // A link from outside (as an atm:// link opens it): the review at the comment, marked, both in view
      await page.goto(`${reviewPath(tasksServer, '/CR-2/diffs')}?file=src/a.rs&comment=c1`);
      const marked = page.locator('#review-threads .review-comment-in-view');
      await expect(marked).toHaveAttribute('data-comment', 'c1');
      await expect(marked).toBeInViewport();
      await expect(page.locator('.thread-mark.review-comment-in-view')).toBeInViewport();
    });

    test('the list’s filter and search are in its address: kept over a reload, and Back goes to the one before', async ({
      page,
      tasksServer,
    }) => {
      await openReviews(page, tasksServer);
      await page.getByRole('searchbox', { name: 'Search reviews' }).fill('names');
      await expect.poll(() => shown(page)).toBe(`${reviewPath(tasksServer)}?q=names`);
      await expect.poll(() => tasksServer.reviewRequests.at(-1)).toBe('?q=names');
      await page.reload();
      await expect(page.getByRole('searchbox', { name: 'Search reviews' })).toHaveValue('names');
      // Words typed are the entry's own: Back goes to before the search
      await page.goBack();
      await expect.poll(() => shown(page)).toBe(reviewPath(tasksServer));
      await expect(page.getByRole('searchbox', { name: 'Search reviews' })).toHaveValue('');
      await page.goForward();
      await expect(page.getByRole('searchbox', { name: 'Search reviews' })).toHaveValue('names');
    });
  });

  test('⌘ or Ctrl opens a review in a browser tab of its own; the list stays', async ({ page, tasksServer }) => {
    // The new tab's own page has no fixture behind it (it is the page's): its address is what is checked here
    await openReviews(page, tasksServer);
    const [opened] = await Promise.all([
      page.waitForEvent('popup'),
      page.locator('.review-row[data-review="CR-2"] .review-link').click({ modifiers: ['ControlOrMeta'] }),
    ]);
    await opened.waitForURL(/\/reviews\/CR-2/);
    expect(shown(opened)).toBe(reviewPath(tasksServer, '/CR-2'));
    expect(await opened.evaluate(() => window.opener)).toBeNull();
    await opened.close();
    await expect(page.locator('#review-list')).toBeVisible();
    expect(shown(page)).toBe(reviewPath(tasksServer));
  });

  test('a reference two reviews share offers both to choose from', async ({ page, tasksServer }) => {
    tasksServer.refuseReview(
      'CR-8',
      400,
      'CR-8 is 2 reviews: CR-8.1 (Theirs), CR-8.2 (Mine) (two clones took the number; name one)',
    );
    await openReviews(page, tasksServer);
    tasksServer.setReviews({
      reviews: [
        {
          review: header(8, 'waiting', { reference: 'CR-8.1', title: 'Theirs' }),
          branch: null,
          chains: 0,
          open: 0,
          needs_you: false,
        },
        {
          review: header(9, 'waiting', { reference: 'CR-8.2', title: 'Mine' }),
          branch: null,
          chains: 0,
          open: 0,
          needs_you: false,
        },
        { review: header(1, 'waiting'), branch: null, chains: 0, open: 0, needs_you: false },
      ],
      you: 'Ana',
    });
    await page.goto(reviewPath(tasksServer, '/CR-8'));
    await expect(page.getByRole('alert')).toContainText('CR-8 is 2 reviews');
    const choices = page.getByRole('list', { name: 'The reviews CR-8 names' });
    await expect(choices.getByRole('listitem')).toHaveText([/CR-8\.1\s+Theirs/, /CR-8\.2\s+Mine/]);
    tasksServer.setReview(
      'CR-8.2',
      reviewPage({ review: header(9, 'waiting', { reference: 'CR-8.2', title: 'Mine' }) }),
    );
    await choices.getByRole('link', { name: 'CR-8.2' }).click();
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-8.2');
  });

  test('a review the project doesn’t have says so, and goes back to all reviews', async ({ page, tasksServer }) => {
    await openReviews(page, tasksServer, 'CR-9');
    await expect(page.getByRole('alert')).toHaveText('no review CR-9');
    await page.getByRole('button', { name: 'All reviews' }).click();
    await expect(page.locator('#review-list')).toBeVisible();
    expect(shown(page)).toBe(reviewPath(tasksServer));
  });
});

test.describe('a review’s page', () => {
  test('a window of its own: titled by the project, the reference and the title, without the dashboard around it', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer, 'CR-2');
    await expect(page.locator('#review-window #review-page')).toBeVisible();
    await expect(page).toHaveTitle(/^\S.* CR-2: Review 2$/);
    await expect(page.locator('#tab-reviews')).toHaveCount(0);
    // Its tasks are links in the bar under the heading (ATM-1136): a task's key says the project, so the project's isn't
    // said
    await expect(page.locator('.review-bar-tasks .review-title-task').first()).toHaveAttribute('href', /task=/);
    await expect(page.locator('.review-title .review-project')).toHaveCount(0);
    // Back to the list, in the dashboard again
    await page.getByRole('link', { name: 'Code Reviews', exact: true }).click();
    await expect(page.locator('#review-list')).toBeVisible();
    await expect(page.locator('#tab-reviews')).toHaveAttribute('aria-selected', 'true');
  });

  // ATM-593: a task named in a review opens its details over the review, closed back to the review as it was
  test('a task named in a review opens its details over it; closed, the review as it was; ⌘-click a tab of its own', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    const own = reviewPage();
    tasksServer.setReview(
      'CR-2',
      reviewPage({
        chains: [
          ...own.chains,
          {
            id: 't4',
            anchor: { round: 3, path: null, side: 'new', lines: null, quote: null },
            comments: [comment('c4', 'Like T-002, not ZZZ-9.')],
            placed: null,
            drifted: null,
          },
        ],
      }),
    );
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    const overlay = page.locator('#detail-overlay');
    // Its task, on the row under the title: T-001's details over the review, its address the review's with ?task=
    await page.locator('.review-bar .review-title-task[data-task="T-001"]').click();
    await expect(overlay).toHaveClass(/open/);
    await expect(page.locator('#detail-panel h3')).toContainText('T-001');
    await expect.poll(() => shown(page)).toBe(reviewPath(tasksServer, '/CR-2?task=T-001'));
    await expect(page.locator('#review-page')).toBeVisible();
    // Closed: the review as it was
    await page.keyboard.press('Escape');
    await expect(overlay).not.toHaveClass(/open/);
    await expect.poll(() => shown(page)).toBe(reviewPath(tasksServer, '/CR-2'));
    // A key written in a comment: a link only for a task there is
    const chain = page.locator('.review-conversation [data-chain="t4"]');
    await expect(chain.getByRole('link', { name: 'T-002' })).toBeVisible();
    await expect(chain.getByRole('link', { name: 'ZZZ-9' })).toHaveCount(0);
    await expect(chain).toContainText('ZZZ-9');
    await chain.getByRole('link', { name: 'T-002' }).click();
    await expect(page.locator('#detail-panel h3')).toContainText('T-002');
    await page.keyboard.press('Escape');
    // ⌘-click (Ctrl elsewhere): a browser tab of its own, at the task's project page with its details
    const [tab] = await Promise.all([
      page.context().waitForEvent('page'),
      page
        .locator('.review-bar .review-title-task[data-task="T-001"]')
        .click({ modifiers: [process.platform === 'darwin' ? 'Meta' : 'Control'] }),
    ]);
    await expect.poll(() => new URL(tab.url()).searchParams.get('task')).toBe('T-001');
    expect(new URL(tab.url()).pathname).toMatch(/\/list$/);
    await tab.close();
    await expect(overlay).not.toHaveClass(/open/);
  });

  test('the reviews list: a row’s tasks are links to their details, the row’s own link the review', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    const row = page.locator('.review-row[data-review="CR-2"]');
    await row.locator('.review-task-link[data-task="T-001"]').click();
    await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
    await expect(page.locator('#detail-panel h3')).toContainText('T-001');
    // Still the list under it
    await expect(page.locator('.review-row')).toHaveCount(2);
  });

  // ATM-586: links in a review's texts to the project's documents: a file of the round opens its diff, anything else
  // the document viewer
  test('a link in the summary or a comment: a file the round changed opens its diff, another document the viewer', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    const own = reviewPage();
    tasksServer.setReview(
      'CR-2',
      reviewPage({
        summary: 'Trims the names: see [the design](docs/design.md) and [the change](src/a.rs).',
        chains: [
          ...own.chains,
          {
            id: 't4',
            anchor: { round: 3, path: null, side: 'new', lines: null, quote: null },
            comments: [comment('c4', 'As [the plan](docs/plan.md) says.')],
            placed: null,
            drifted: null,
          },
        ],
      }),
    );
    tasksServer.setDocument(projectDocument('docs/design.md', '# The design\n\nHow.\n'));
    tasksServer.setDocument(projectDocument('docs/plan.md', '# The plan\n\nWhen.\n'));
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    const summary = page.locator('#review-about');
    await summary.getByRole('link', { name: 'the design' }).click();
    await expect(page.locator('#doc-title')).toHaveText('The design');
    await page.keyboard.press('Escape');
    await expect(page.locator('#doc-title')).toHaveCount(0);
    // A comment's link, the same
    await page.locator('.review-conversation [data-chain="t4"]').getByRole('link', { name: 'the plan' }).click();
    await expect(page.locator('#doc-title')).toHaveText('The plan');
    await page.keyboard.press('Escape');
    // A file the round changed: its diff, scrolled to
    await summary.getByRole('link', { name: 'the change' }).click();
    await expect(card(page, 'src/a.rs')).toBeInViewport();
    await expect(page.locator('#doc-title')).toHaveCount(0);
  });

  // CR-487 c1, c18: About folded is its heading and the description's first three lines, cut there
  test(
    'About folded shows three lines of the description, opened all of it',
    WEBKIT_TOO,
    async ({ page, tasksServer }) => {
      await openReviews(page, tasksServer);
      const paragraphs = Array.from({ length: 6 }, (_, i) => `Paragraph ${i + 1} of the description.`);
      tasksServer.setReview('CR-2', reviewPage({ summary: paragraphs.join('\n\n') }));
      await page.goto(reviewPath(tasksServer, '/CR-2'));
      const text = page.locator('#review-about-text');
      await expect(text).toContainText('Paragraph 6');
      const lineHeight = await text.evaluate((el) =>
        parseFloat(getComputedStyle(el.querySelector('p') ?? el).lineHeight),
      );
      await page.locator('#review-about-toggle').click();
      await expect(text).toHaveClass(/clamped/);
      const folded = await text.evaluate((el) => el.getBoundingClientRect().height);
      expect(folded).toBeGreaterThan(lineHeight * 2.5);
      expect(folded).toBeLessThan(lineHeight * 3.5);
      await page.locator('#review-about-toggle').click();
      const opened = await text.evaluate((el) => el.getBoundingClientRect().height);
      expect(opened).toBeGreaterThan(lineHeight * 6);
    },
  );

  // ATM-1115, ATM-1136: each round's note's first line in the round menu; the round shown's in the threads' About,
  // folded, rendered when opened, a link in it opening the document viewer
  test(
    'the rounds’ notes in the round menu, and the round shown’s in the threads',
    WEBKIT_TOO,
    async ({ page, tasksServer }) => {
      await openReviews(page, tasksServer);
      const notes: Record<number, string> = {
        1: 'Trims the names.',
        2: '## Fixed c1\n\nNames are **trimmed** at both ends.',
        3: 'Answered c2: see [the plan](docs/plan.md).\n\n- kept the old names\n- one more test',
      };
      const own = reviewPage();
      tasksServer.setReview('CR-2', { ...own, rounds: own.rounds.map((r) => ({ ...r, note: notes[r.number] })) });
      tasksServer.setDocument(projectDocument('docs/plan.md', '# The plan\n\nWhen.\n'));
      // Round 3 shown alone, so its note is the one in the threads
      await page.goto(reviewPath(tasksServer, '/CR-2?round=3&against=2'));
      await page.locator('#review-round').click();
      await expect(page.locator('#review-round-menu [data-round] .review-menu-note')).toHaveText([
        'Answered c2: see the plan.',
        'Fixed c1',
        'Trims the names.',
      ]);
      await page.keyboard.press('Escape');
      // Round 3's note in the threads' About, folded; opened, its link opens the viewer
      const shownNote = page.locator('#review-threads #review-round-note');
      await expect(shownNote.locator('summary')).toHaveText(/Round 3's note\s*Answered c2/);
      await expect(shownNote.getByRole('listitem')).toBeHidden();
      await shownNote.locator('summary').click();
      await expect(shownNote.getByRole('listitem')).toHaveText(['kept the old names', 'one more test']);
      await shownNote.getByRole('link', { name: 'the plan' }).click();
      await expect(page.locator('#doc-title')).toHaveText('The plan');
    },
  );

  // ATM-588: Wrap, in Unified: a long line wraps at the column's width, its row as tall as it, its number on its first
  // visual line, the next line's row right under it; no sideways scroll
  test(
    'Wrap: a long line wraps in Unified, the next line level with its text',
    WEBKIT_TOO,
    async ({ page, tasksServer }) => {
      const long = `fn long() { let x = "${'word '.repeat(80)}"; }`;
      const text = `fn a() {}\n${long}\nfn b() {}\n`;
      const patch =
        'diff --git a/src/long.rs b/src/long.rs\nnew file mode 100644\n--- /dev/null\n+++ b/src/long.rs\n@@ -0,0 +1,3 @@\n' +
        text
          .trimEnd()
          .split('\n')
          .map((l) => `+${l}`)
          .join('\n') +
        '\n';
      tasksServer.setRevisionDocument(
        'head3',
        projectDocument('src/long.rs', text, { kind: 'code', language: 'rust', line_offset: 1 }),
      );
      await openReviews(page, tasksServer);
      tasksServer.setReview(
        'CR-2',
        reviewPage({ view: { round: 3, against: null, files: [file('src/long.rs', patch, 'added', null)] } }),
      );
      await page.goto(reviewPath(tasksServer, '/CR-2'));
      // Unified, wrapped
      await pickLayout(page, 'Unified');
      await setWrap(page, true);
      const diff = diffOf(page, 'src/long.rs');
      await expect(diff.locator('.diff-code.wrap')).toBeVisible();
      await expect(diff.locator('[data-compmd="ready"]').first()).toBeAttached();
      const rows = () =>
        diff.locator('.diff-code.wrap').evaluate((code) => {
          const lines = [...code.querySelectorAll<HTMLElement>('.diff-line')].map((l) => ({
            top: parseFloat(l.style.top),
            height: parseFloat(l.style.height),
          }));
          const pre = code.querySelector('.compmd-page pre') as HTMLElement | null;
          return { lines, sideways: pre ? pre.scrollWidth > pre.clientWidth + 1 : true };
        });
      await expect.poll(async () => (await rows()).lines[1]?.height ?? 0).toBeGreaterThan(40);
      const { lines, sideways } = await rows();
      expect(lines).toHaveLength(3);
      // The long line is several of the others tall; the next line's row starts where it ends
      expect(lines[1].height).toBeGreaterThan(lines[0].height * 2);
      expect(Math.abs(lines[2].top - (lines[1].top + lines[1].height))).toBeLessThan(2);
      expect(sideways).toBe(false);
      // Kept for the next page
      await page.reload();
      await expectWrap(page, true);
    },
  );

  // ATM-616 (Hakan): Wrap in Split too. A line wrapped on one side makes its counterpart on the other as tall (CompMD
  // 0.8.0's line heights), so the lines after it stay level across the two sides, and each side's numbers stay on
  // their lines' first visual lines
  test(
    'Wrap in Split: a line wrapped on one side keeps the two sides level after it',
    WEBKIT_TOO,
    async ({ page, tasksServer }) => {
      const long = `fn long() { let x = "${'word '.repeat(80)}"; }`;
      // Names of their own, each one token, so each side's text can be found where it is drawn
      const oldText = 'fn alpha() {}\nfn short() {}\nfn beta() {}\nfn gamma() {}\n';
      const newText = `fn alpha() {}\n${long}\nfn beta() {}\nfn gamma() {}\n`;
      const patch =
        'diff --git a/src/long.rs b/src/long.rs\n--- a/src/long.rs\n+++ b/src/long.rs\n@@ -1,4 +1,4 @@\n fn alpha() {}\n' +
        `-fn short() {}\n+${long}\n fn beta() {}\n fn gamma() {}\n`;
      const code = (text: string) =>
        projectDocument('src/long.rs', text, { kind: 'code', language: 'rust', line_offset: 1 });
      tasksServer.setRevisionDocument('base1', code(oldText)).setRevisionDocument('head3', code(newText));
      await openReviews(page, tasksServer);
      tasksServer.setReview(
        'CR-2',
        reviewPage({ view: { round: 3, against: null, files: [file('src/long.rs', patch)] } }),
      );
      await page.goto(reviewPath(tasksServer, '/CR-2'));
      await pickLayout(page, 'Split');
      await setWrap(page, true);
      const diff = diffOf(page, 'src/long.rs');
      await expect(diff.locator('.diff-old .diff-code.wrap [data-compmd="ready"]').first()).toBeAttached();
      await expect(diff.locator('.diff-new .diff-code.wrap [data-compmd="ready"]').first()).toBeAttached();
      /** Where `needle`'s text is drawn on each side (its first character's middle), and each side's gutter rows */
      const sides = () =>
        diff.evaluate((root) => {
          const at = (side: string, needle: string) => {
            for (const pre of root.querySelectorAll(`.diff-${side} .compmd-page pre`)) {
              const walker = document.createTreeWalker(pre, NodeFilter.SHOW_TEXT);
              for (let n = walker.nextNode() as Text | null; n; n = walker.nextNode() as Text | null) {
                const i = n.data.indexOf(needle);
                if (i < 0) continue;
                const range = document.createRange();
                range.setStart(n, i);
                range.setEnd(n, i + 1);
                const r = range.getBoundingClientRect();
                return (r.top + r.bottom) / 2;
              }
            }
            return null;
          };
          const rows = (side: string) =>
            [...root.querySelectorAll<HTMLElement>(`.diff-${side} .diff-code .diff-line`)].map((l) => ({
              top: l.getBoundingClientRect().top,
              height: l.getBoundingClientRect().height,
              number: l.querySelector('.diff-number')?.getBoundingClientRect(),
            }));
          return {
            b: [at('old', 'beta'), at('new', 'beta')],
            c: [at('old', 'gamma'), at('new', 'gamma')],
            old: rows('old'),
            now: rows('new'),
          };
        });
      // The long line wraps on the new side, and the old side's short line is made as tall: the lines after it level,
      // and the old side's rows placed from its taller line (they follow CompMD's layout, a moment after its text's)
      await expect
        .poll(async () => {
          const s = await sides();
          const text = s.b[0] !== null && s.b[1] !== null ? Math.abs(s.b[0] - s.b[1]) : 999;
          const rows = s.old[1] && s.now[1] ? Math.abs(s.old[1].height - s.now[1].height) : 999;
          return Math.max(text, rows);
        })
        .toBeLessThan(2);
      const s = await sides();
      expect(Math.abs(s.c[0]! - s.c[1]!)).toBeLessThan(2);
      // The changed line's rows: several lines tall on both sides, the same height
      expect(s.now[1].height).toBeGreaterThan(s.now[0].height * 2);
      expect(Math.abs(s.old[1].height - s.now[1].height)).toBeLessThan(2);
      // Each side's rows meet its text: fn b's row starts where the changed line's ends, on both sides
      for (const rows of [s.old, s.now]) expect(Math.abs(rows[2].top - (rows[1].top + rows[1].height))).toBeLessThan(2);
      // Hakan: no line drawn between two lines. Each row on whole pixels, from where the one before it ends: a row's
      // edge inside a pixel was half covered by both rows, and their tints drew a seam there
      const tiled = async () => {
        const t = await sides();
        for (const rows of [t.old, t.now]) {
          const offset = rows[0].top % 1;
          for (const [k, r] of rows.entries()) {
            expect(Math.abs(((r.top - offset) % 1) - Math.round((r.top - offset) % 1))).toBeLessThan(0.01);
            expect(Math.abs(r.height - Math.round(r.height))).toBeLessThan(0.01);
            if (k > 0) expect(r.top - (rows[k - 1].top + rows[k - 1].height)).toBeCloseTo(0, 2);
          }
        }
      };
      await tiled();
      // Unwrapped again: one line height each, the two sides level as before
      await setWrap(page, false);
      await expect
        .poll(async () => {
          const t = await sides();
          return t.now[1]?.height ?? 0;
        })
        .toBeLessThan(30);
      await tiled();
    },
  );

  // ATM-652 (Hakan): the numbers weren't level with their lines, and Wrap moved them up or down. Each number's text is
  // centered on its line's first visual line, within 1 px, wrapped or not, in Unified and Split
  test(
    'every line number is level with its line’s text, and Wrap doesn’t move it',
    WEBKIT_TOO,
    async ({ page, tasksServer }) => {
      const long = `fn long() { let x = "${'word '.repeat(80)}"; }`;
      const text = `fn a() {}\n${long}\nfn b() {}\n\n// done\n`;
      const patch =
        'diff --git a/src/long.rs b/src/long.rs\nnew file mode 100644\n--- /dev/null\n+++ b/src/long.rs\n@@ -0,0 +1,5 @@\n' +
        text
          .slice(0, -1)
          .split('\n')
          .map((l) => `+${l}`)
          .join('\n') +
        '\n';
      tasksServer.setRevisionDocument(
        'head3',
        projectDocument('src/long.rs', text, { kind: 'code', language: 'rust', line_offset: 1 }),
      );
      await openReviews(page, tasksServer);
      tasksServer.setReview(
        'CR-2',
        reviewPage({ view: { round: 3, against: null, files: [file('src/long.rs', patch, 'added', null)] } }),
      );
      await page.goto(reviewPath(tasksServer, '/CR-2'));
      const diff = diffOf(page, 'src/long.rs');
      await expect(diff.locator('[data-compmd="ready"]').first()).toBeAttached();
      /** Each numbered line: its number's text center less its text's (the first character of its first visual line) */
      const offsets = () =>
        diff.evaluate((view) =>
          [...view.querySelectorAll<HTMLElement>('.diff-code')].flatMap((run) => {
            const code = run.querySelector<HTMLElement>('.compmd-page pre > code');
            if (!code) return [];
            // Where each line starts in the code's text
            const starts: { node: Text; offset: number }[] = [];
            const walker = document.createTreeWalker(code, NodeFilter.SHOW_TEXT);
            let atStart = true;
            for (let node = walker.nextNode() as Text | null; node; node = walker.nextNode() as Text | null)
              for (let at = 0; at <= node.data.length; at++) {
                if (atStart && at < node.data.length) {
                  starts.push({ node, offset: at });
                  atStart = false;
                }
                if (node.data[at] === '\n') atStart = true;
              }
            const center = (r: DOMRect) => (r.top + r.bottom) / 2;
            const range = document.createRange();
            return [...run.querySelectorAll<HTMLElement>('.diff-line')].flatMap((line, i) => {
              const number = line.querySelector('.diff-number span:last-child')?.firstChild;
              const start = starts[i];
              if (!number || !start || start.node.data[start.offset] === '\n') return [];
              range.selectNodeContents(number);
              const n = center(range.getBoundingClientRect());
              range.setStart(start.node, start.offset);
              range.setEnd(start.node, start.offset + 1);
              return [Math.round((n - center(range.getClientRects()[0])) * 10) / 10];
            });
          }),
        );
      // Once the rows are placed: they follow CompMD's layout, which comes a moment after a switch (Wrap's rows from the
      // wrapped text's boxes; read at once, the lines after the long one were still one visual line apart)
      const level = async (what: string) => {
        await expect
          .poll(async () => {
            const found = await offsets();
            return found.length >= 4 && found.every((d) => Math.abs(d) <= 1);
          })
          .toBe(true);
        const found = await offsets();
        for (const d of found) expect(Math.abs(d), `${what}: ${JSON.stringify(found)}`).toBeLessThanOrEqual(1);
        return found;
      };
      await pickLayout(page, 'Split');
      await level('split');
      await pickLayout(page, 'Unified');
      const plain = await level('unified');
      await setWrap(page, true);
      await expect(diff.locator('.diff-code.wrap')).toBeVisible();
      await expect.poll(async () => (await offsets()).length).toBe(plain.length);
      const wrapped = await level('unified, wrapped'); // Wrap moves no number against its text (it was 4 px: 1.5 above it, then 2.5 below)
      wrapped.forEach((d, i) =>
        expect(Math.abs(d - plain[i]), JSON.stringify({ plain, wrapped })).toBeLessThanOrEqual(1),
      );
    },
  );

  test(
    'Rendered: every line number is level with its text, a heading’s and a paragraph’s',
    WEBKIT_TOO,
    async ({ page, tasksServer }) => {
      await openReviews(page, tasksServer);
      tasksServer.setReview(
        'CR-2',
        reviewPage({ view: { round: 3, against: null, files: [file('docs/plan.md', PATCH_D)] } }),
      );
      await page.goto(reviewPath(tasksServer, '/CR-2?file=docs/plan.md'));
      const view = diffOf(page, 'docs/plan.md');
      await expect(view.locator('.diff-line').first()).toBeVisible();
      await page.getByRole('button', { name: 'Rendered' }).click();
      const newSide = view.locator('.diff-pane.diff-new');
      await newSide.getByRole('button', { name: 'Show 2 unchanged lines' }).click();
      await expect(newSide.locator('.doc-gutter-lines [data-line="1"]')).toBeVisible();
      await drawn(newSide);
      // Each number's text center less its block's first line of text's (the text, not the block's box)
      const offsets = await newSide.evaluate((side) => {
        const center = (r: DOMRect) => (r.top + r.bottom) / 2;
        const range = document.createRange();
        return (
          [
            [1, 'h1'],
            [3, 'p:nth-of-type(1)'],
            [5, 'p:nth-of-type(2)'],
          ] as const
        ).map(([line, block]) => {
          const number = side.querySelector(`.doc-gutter-lines [data-line="${line}"]`)!.firstChild!;
          range.selectNodeContents(number);
          const n = center(range.getBoundingClientRect());
          range.selectNodeContents(side.querySelector(`.compmd-page ${block}`)!);
          return Math.round((n - center(range.getClientRects()[0])) * 10) / 10;
        });
      });
      for (const d of offsets) expect(Math.abs(d), JSON.stringify(offsets)).toBeLessThanOrEqual(1);
    },
  );

  // ATM-656 (Hakan): a jump to a file from the tree sometimes ended elsewhere: the files above it drawn after the jump
  // grew and pushed it out of view. The file's header stays where the jump put it (the pane's top, or as near as the
  // pane can scroll), frame after frame, while the files around it are drawn
  test(
    'a jump to a file stays on it while the files above it are drawn: one in the middle, the last, one scrolled at once',
    WEBKIT_TOO,
    async ({ page, tasksServer }) => {
      // Shaped as the long review of the performance tests (94 files, a few long ones, some long lines)
      const sizes = Array.from({ length: 94 }, (_, i) => (i % 31 === 0 ? 600 : i % 7 === 0 ? 120 : 12));
      const files = sizes.map((added, i) => {
        const path = `src/d${String(Math.floor(i / 10)).padStart(2, '0')}/f${String(i).padStart(3, '0')}.rs`;
        const body = Array.from(
          { length: added },
          (_, n) => `+let value_${n} = "${'x'.repeat(n % 5 === 0 ? 240 : 30)}";`,
        ).join('\n');
        return {
          path,
          old_path: path,
          status: 'modified',
          binary: false,
          patch: `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1,3 +1,${added + 3} @@\n line 1\n line 2\n line 3\n${body}\n`,
          before: `b${i}`,
          after: `a${i}`,
        };
      });
      await openReviews(page, tasksServer);
      files.forEach((f, i) => {
        const head = ['line 1', 'line 2', 'line 3'];
        const added = f.patch
          .split('\n')
          .filter((l) => l.startsWith('+') && !l.startsWith('+++'))
          .map((l) => l.slice(1));
        const doc = (text: string) => projectDocument(f.path, text, { kind: 'code', language: 'rust', line_offset: 1 });
        tasksServer
          .setRevisionDocument(`b${i}`, doc(head.join('\n') + '\n'))
          .setRevisionDocument(`a${i}`, doc([...head, ...added].join('\n') + '\n'));
      });
      tasksServer.setReview('CR-2', reviewPage({ chains: [], view: { round: 3, against: null, files } }));
      await page.goto(reviewPath(tasksServer, '/CR-2'));
      await expect(diffOf(page, files[0].path).locator('.diff-line').first()).toBeVisible();
      /** The file's card top against the pane's, as each frame was drawn (read right after it: a read in the frame's own
       * callback comes before the page holds the file in place for it), for 1.5 s from when the jump brought it in */
      const followed = (path: string) =>
        page.evaluate(
          (p) =>
            new Promise<number[]>((done) => {
              const pane = document.querySelector<HTMLElement>('.review-diffs')!;
              const tops: number[] = [];
              let start: number | null = null;
              const after = new MessageChannel();
              after.port1.onmessage = () => read();
              const frame = () => after.port2.postMessage(null);
              const read = () => {
                const card = document.querySelector(`.review-file-card[data-file="${CSS.escape(p)}"]`);
                const top = card
                  ? Math.round(card.getBoundingClientRect().top - pane.getBoundingClientRect().top)
                  : null;
                if (start === null && top !== null && top > -40 && top < pane.clientHeight) start = performance.now();
                if (start !== null && top !== null) tops.push(top);
                if (start === null || performance.now() - start < 1500) requestAnimationFrame(frame);
                else done(tops);
              };
              requestAnimationFrame(frame);
            }),
          path,
        );
      // A file in the middle, the last file, and one scrolled a little at once (the reader's own scroll ends the jump's
      // hold: what is in view stays put all the same while the cards above it are drawn)
      for (const [target, scrolled] of [
        [files[47], false],
        [files.at(-1)!, false],
        [files[70], true],
      ] as const) {
        const name = target.path.split('/').at(-1)!;
        const tops = followed(target.path);
        await page.locator('.review-file-name', { hasText: name }).first().click();
        if (scrolled) {
          const box = (await page.locator('.review-diffs').boundingBox())!;
          await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
          await page.mouse.wheel(0, 30);
        }
        // From the frame it reached the place it ends at (the first frames may catch it on its way there, or the wheel's
        // own scroll still landing)
        const all = await tops;
        const last = all.at(-1)!;
        const seen = all.slice(all.findIndex((t) => Math.abs(t - last) < 4));
        const pane = (await page.locator('.review-diffs').boundingBox())!;
        expect(last, `${name}: ${JSON.stringify(seen)}`).toBeLessThan(pane.height / 2);
        // At the top (scrolled: as far below it as the wheel went, when WebKit took the wheel in time)
        if (target !== files.at(-1)) {
          expect(last, `${name}: ${JSON.stringify(seen)}`).toBeLessThan(16);
          expect(last, `${name}: ${JSON.stringify(seen)}`).toBeGreaterThan(scrolled ? -60 : -16);
        }
        // Once there, it stays: no frame after it arrived moves it (it moved 400 px for a frame in WebKit, or for good)
        for (const top of seen) expect(Math.abs(top - last), `${name}: ${JSON.stringify(seen)}`).toBeLessThan(4);
        await expect(diffOf(page, target.path)).toBeInViewport();
      }
    },
  );

  // ATM-689 (Hakan, CR-60's screenshots): a binary file isn't in the round's diff, but an image shows its sides, each
  // as its revision has it; another binary file stays listed, not shown
  test('an image file shows its images: a new one its after side, a changed one both; another binary file is listed', async ({
    page,
    tasksServer,
  }) => {
    const png = Buffer.from(
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=',
      'base64',
    );
    const binary = (path: string, status: string, before: string | null, after: string | null) => ({
      path,
      old_path: path,
      status,
      binary: true,
      patch: '',
      before,
      after,
    });
    tasksServer.setImage('docs/new.png', 'image/png', png, 'head3');
    tasksServer.setImage('docs/shot.png', 'image/png', png, 'base1');
    tasksServer.setImage('docs/shot.png', 'image/png', png, 'head3');
    await openReviews(page, tasksServer);
    tasksServer.setReview(
      'CR-2',
      reviewPage({
        chains: [],
        view: {
          round: 3,
          against: null,
          files: [
            binary('docs/new.png', 'added', null, 'head3'),
            binary('docs/shot.png', 'modified', 'base1', 'head3'),
            binary('bin/tool.wasm', 'modified', 'base1', 'head3'),
          ],
        },
      }),
    );
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    const sides = (path: string) => card(page, path).locator('.review-image');
    // Added: its after side; changed: before and after, side by side
    await expect(sides('docs/new.png')).toHaveCount(1);
    await expect(sides('docs/new.png').locator('figcaption')).toHaveText('After');
    await expect(sides('docs/shot.png').locator('figcaption')).toHaveText(['Before', 'After']);
    // Each image loaded, from its revision
    for (const path of ['docs/new.png', 'docs/shot.png'])
      await expect
        .poll(() =>
          sides(path)
            .locator('img')
            .evaluateAll((imgs) => imgs.map((i) => (i as HTMLImageElement).naturalWidth)),
        )
        .toEqual(path === 'docs/new.png' ? [1] : [1, 1]);
    expect(tasksServer.fileRequests).toEqual(
      expect.arrayContaining(['docs/new.png@head3', 'docs/shot.png@base1', 'docs/shot.png@head3']),
    );
    // Not an image: listed, not shown
    await expect(card(page, 'bin/tool.wasm')).toContainText('A binary file: listed, not shown.');
    await expect(sides('bin/tool.wasm')).toHaveCount(0);
  });

  // ATM-898: a rendered side's relative images as its own revision has them, not the working copy's
  test('Rendered: each side’s relative image loads at that side’s revision', async ({ page, tasksServer }) => {
    const png = Buffer.from(
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=',
      'base64',
    );
    const doc = 'docs/guide.md';
    const before = '# Guide\n\n![the old flow](img/flow.png)\n';
    const after = '# Guide\n\n![the new flow](img/flow.png)\n';
    tasksServer.setRevisionDocument('base1', projectDocument(doc, before, { kind: 'markdown', line_offset: 1 }));
    tasksServer.setRevisionDocument('head3', projectDocument(doc, after, { kind: 'markdown', line_offset: 1 }));
    tasksServer.setImage('docs/img/flow.png', 'image/png', png, 'base1');
    tasksServer.setImage('docs/img/flow.png', 'image/png', png, 'head3');
    const patch =
      `diff --git a/${doc} b/${doc}\n--- a/${doc}\n+++ b/${doc}\n@@ -3,1 +3,1 @@\n` +
      '-![the old flow](img/flow.png)\n+![the new flow](img/flow.png)\n';
    await openReviews(page, tasksServer);
    tasksServer.setReview('CR-2', reviewPage({ view: { round: 3, against: null, files: [file(doc, patch)] } }));
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    await page.getByRole('button', { name: 'Rendered', exact: true }).click();
    for (const alt of ['the old flow', 'the new flow'])
      await expect
        .poll(() =>
          diffOf(page, doc)
            .locator(`.doc-sheet img[alt="${alt}"]`)
            .evaluate((el) => (el as HTMLImageElement).naturalWidth),
        )
        .toBe(1);
    expect(tasksServer.fileRequests).toEqual(
      expect.arrayContaining(['docs/img/flow.png@base1', 'docs/img/flow.png@head3']),
    );
  });

  // ATM-1105 (CR-359 round 3 showed none of its screenshots): a files round's tree holds only the files it names, so a
  // document's image it doesn't name is the working copy's
  test('Rendered: a files round’s document shows an image it doesn’t name, from the working copy', async ({
    page,
    tasksServer,
  }) => {
    const png = Buffer.from(
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=',
      'base64',
    );
    const doc = 'docs/report.md';
    const text = '# Report\n\n![the dashboard](shots/dashboard.png)\n';
    tasksServer.setRevisionDocument('tree1', projectDocument(doc, text, { kind: 'markdown', line_offset: 1 }));
    tasksServer.setImage('docs/shots/dashboard.png', 'image/png', png);
    const patch = `diff --git a/${doc} b/${doc}\nnew file mode 100644\n--- /dev/null\n+++ b/${doc}\n@@ -0,0 +1,3 @@\n+# Report\n+\n+![the dashboard](shots/dashboard.png)\n`;
    await openReviews(page, tasksServer);
    tasksServer.setReview(
      'CR-2',
      reviewPage({
        rounds: [{ number: 1, kind: { kind: 'files' }, files: [{ path: doc, binary: false }], by: 'claude:a', at: '' }],
        chains: [],
        view: { round: 1, against: null, files: [{ ...file(doc, patch, 'added', null), after: 'tree1' }] },
      }),
    );
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    await page.getByRole('button', { name: 'Rendered', exact: true }).click();
    await expect
      .poll(() =>
        diffOf(page, doc)
          .locator('.doc-sheet img[alt="the dashboard"]')
          .evaluate((el) => (el as HTMLImageElement).naturalWidth),
      )
      .toBe(1);
    expect(tasksServer.fileRequests).toContain('docs/shots/dashboard.png');
    expect(tasksServer.fileRequests).not.toContain('docs/shots/dashboard.png@tree1');
  });

  // ATM-626 (Hakan, the app): the Rendered view of a new Markdown document showed only about its first page
  for (const added of [true, false])
    test(`Rendered: a long ${added ? 'new' : 'changed'} document is drawn to its end`, async ({
      page,
      tasksServer,
    }) => {
      const section = (n: number) =>
        `## Section ${n}\n\n${'A paragraph of the plan, long enough to wrap. '.repeat(8)}\n`;
      const after = ['# Plan', ...Array.from({ length: 30 }, (_, n) => section(n + 1))].join('\n') + '\n';
      const before = added ? null : after.replace('## Section 30', '## Section thirty');
      const lines = (t: string) => t.trimEnd().split('\n');
      const doc = 'docs/long-plan.md';
      const patch = added
        ? `diff --git a/${doc} b/${doc}\nnew file mode 100644\n--- /dev/null\n+++ b/${doc}\n@@ -0,0 +1,${lines(after).length} @@\n` +
          lines(after)
            .map((l) => `+${l}`)
            .join('\n') +
          '\n'
        : (() => {
            const at = lines(after).indexOf('## Section 30') + 1;
            return `diff --git a/${doc} b/${doc}\n--- a/${doc}\n+++ b/${doc}\n@@ -${at},1 +${at},1 @@\n-## Section thirty\n+## Section 30\n`;
          })();
      tasksServer.setRevisionDocument('head3', projectDocument(doc, after, { kind: 'markdown', line_offset: 1 }));
      if (before)
        tasksServer.setRevisionDocument('base1', projectDocument(doc, before, { kind: 'markdown', line_offset: 1 }));
      await openReviews(page, tasksServer);
      tasksServer.setReview(
        'CR-2',
        reviewPage({
          view: {
            round: 3,
            against: null,
            files: [added ? file(doc, patch, 'added', null) : file(doc, patch)],
          },
        }),
      );
      await page.goto(reviewPath(tasksServer, '/CR-2'));
      await page.getByRole('button', { name: 'Rendered', exact: true }).click();
      const side = diffOf(page, doc).locator('.doc-sheet').last();
      // A new document is all one change, drawn whole; a changed one shows its blocks near the change (ATM-591)
      if (added) await expect(side.getByRole('heading', { name: 'Plan', exact: true })).toBeAttached();
      // The last section is drawn, and in view once scrolled to
      const last = side.getByRole('heading', { name: 'Section 30' });
      await expect(last).toBeAttached();
      await last.scrollIntoViewIfNeeded();
      await expect(last).toBeInViewport();
      if (added) await expect(side.getByRole('heading', { name: /^Section \d+$/ })).toHaveCount(30);
    });

  // ATM-1174 (Hakan): scrolling up through a long rendered document, Unified, the pane jumped back down now and then
  test(
    'Rendered, unified: scrolling up through long documents, the pane moves only as scrolled',
    WEBKIT_TOO,
    async ({ page, tasksServer }) => {
      // About 100 wheel steps, each waited out: some 40 s in WebKit
      test.setTimeout(120_000);
      const section = (n: number) =>
        `## Section ${n}\n\n${'A paragraph of the plan, long enough to wrap over a few lines. '.repeat(10)}\n\n- one\n- two\n`;
      const docOf = (count: number) =>
        ['# Plan', ...Array.from({ length: count }, (_, n) => section(n + 1))].join('\n') + '\n';
      const texts = ['docs/a.md', 'docs/b.md', 'docs/c.md', 'docs/d.md'].map((path) => [path, docOf(40)] as const);
      const patchOf = (path: string, text: string) => {
        const all = text.trimEnd().split('\n');
        return (
          `diff --git a/${path} b/${path}\nnew file mode 100644\n--- /dev/null\n+++ b/${path}\n@@ -0,0 +1,${all.length} @@\n` +
          all.map((l) => `+${l}`).join('\n') +
          '\n'
        );
      };
      for (const [path, text] of texts)
        tasksServer.setRevisionDocument('head3', projectDocument(path, text, { kind: 'markdown', line_offset: 1 }));
      await openReviews(page, tasksServer);
      tasksServer.setReview(
        'CR-2',
        reviewPage({
          view: {
            round: 3,
            against: null,
            files: texts.map(([path, text]) => file(path, patchOf(path, text), 'added', null)),
          },
        }),
      );
      await page.goto(reviewPath(tasksServer, '/CR-2'));
      await pickLayout(page, 'Unified');
      await page.getByRole('button', { name: 'Rendered', exact: true }).click();
      const pane = page.locator('.review-diffs');
      await expect(diffOf(page, 'docs/a.md').locator('[data-compmd="ready"]').first()).toBeAttached();
      // To the end of the review, as a reader scrolls: each card made as it comes near, given back once far behind
      const box = await pane.boundingBox();
      if (!box) throw new Error('no pane');
      await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      /** The pane's place once a wheel's scrolling has ended (WebKit animates it), the page drawn */
      const settled = () =>
        pane.evaluate(
          (p) =>
            new Promise<number>((done) => {
              let [was, still, frames] = [p.scrollTop, 0, 0];
              const look = () => {
                still = p.scrollTop === was ? still + 1 : 0;
                was = p.scrollTop;
                if (still >= 3 || ++frames > 120) done(was);
                else requestAnimationFrame(look);
              };
              requestAnimationFrame(look);
            }),
        );
      for (let i = 0; i < 200; i++) {
        const [top, max] = await pane.evaluate((p) => [p.scrollTop, p.scrollHeight - p.clientHeight]);
        if (top >= max - 2) break;
        await page.mouse.wheel(0, 600);
        await settled();
      }
      // Then up to its top: each step moves the pane up by the step, never down. In WebKit it went to the review's end,
      // again at every try: docs/c.md, given back below the view, made again as it came near above it, stood a line high
      // while its CompMD page drew, and WebKit's scroll anchoring threw the pane to the end once it was drawn
      const STEP = 400;
      const jumps: string[] = [];
      let before = await settled();
      for (let i = 0; i < 200 && before > 0; i++) {
        await page.mouse.wheel(0, -STEP);
        const after = await settled();
        const expected = -Math.min(before, STEP);
        if (Math.abs(after - before - expected) > 40) jumps.push(`${before} → ${after}`);
        before = after;
      }
      expect(jumps, `steps of ${STEP} px that moved otherwise`).toEqual([]);
      expect(before).toBe(0);
    },
  );

  // ATM-625 (Hakan, the app): + on a wrapped long line of a Markdown file sent the pane to near the end of the review
  for (const wrapped of [true, false])
    test(
      `+ on a line ${wrapped ? 'wrapped' : 'not wrapped'} opens the comment box where it is; the pane stays`,
      WEBKIT_TOO,
      async ({ page, tasksServer }) => {
        const long = (n: number) => `Line ${n}: ${'a long sentence of the plan, '.repeat(12)}`;
        const texts = ['docs/a.md', 'docs/b.md', 'docs/c.md'].map(
          (path, k) => [path, Array.from({ length: 40 }, (_, n) => long(k * 100 + n)).join('\n') + '\n'] as const,
        );
        const patchOf = (path: string, text: string) =>
          `diff --git a/${path} b/${path}\nnew file mode 100644\n--- /dev/null\n+++ b/${path}\n@@ -0,0 +1,40 @@\n` +
          text
            .trimEnd()
            .split('\n')
            .map((l) => `+${l}`)
            .join('\n') +
          '\n';
        for (const [path, text] of texts)
          tasksServer.setRevisionDocument('head3', projectDocument(path, text, { kind: 'markdown', line_offset: 1 }));
        await openReviews(page, tasksServer);
        tasksServer.setReview(
          'CR-2',
          reviewPage({
            view: {
              round: 3,
              against: null,
              files: texts.map(([path, text]) => file(path, patchOf(path, text), 'added', null)),
            },
          }),
        );
        await page.goto(reviewPath(tasksServer, '/CR-2'));
        await pickLayout(page, 'Unified');
        await setWrap(page, wrapped);
        const diff = diffOf(page, 'docs/a.md');
        await expect(diff.locator('[data-compmd="ready"]').first()).toBeAttached();
        // Hakan: no line drawn between two lines. Its 40 added lines are tinted by one box, from the first line's top to
        // the last's bottom: a box per line drew a pale line wherever two met, in the app's WebKit
        await expect(diff.locator('.diff-tint')).toHaveCount(1);
        // Once the rows are placed (wrapped: from CompMD's layout, a moment after its text)
        await expect
          .poll(() =>
            diff.evaluate((d, wrapped) => {
              const box = (el: Element | null) => el?.getBoundingClientRect();
              const rows = d.querySelectorAll('.diff-line');
              const [tint, first, last] = [
                box(d.querySelector('.diff-tint')),
                box(rows[0]),
                box(rows[rows.length - 1]),
              ];
              if (!tint || !first || !last) return 99;
              // Wrapped, each line is several visual lines tall: until then the rows are still the unwrapped ones
              if (wrapped && first.height < 30) return 98;
              return Math.max(Math.abs(tint.top - first.top), Math.abs(tint.bottom - last.bottom));
            }, wrapped),
          )
          .toBeLessThan(1);
        // A line in the middle of the first file, in the middle of the pane
        const line = diff.locator('.diff-line').nth(20);
        await line.evaluate((l) => l.scrollIntoView({ block: 'center' }));
        const pane = page.locator('.review-diffs');
        const before = await pane.evaluate((p) => p.scrollTop);
        // Over the line's text (CompMD's code lies over the rows; the run finds the line from the pointer's height)
        await line.hover({ force: true });
        await diff.locator('.diff-plus').click();
        const box = page.getByRole('textbox', { name: /Comment/ }).first();
        await expect(box).toBeFocused();
        // The comment box opens under the line, in view; the pane stays (it moved 444 px, 1,564 wrapped: the run's old
        // drawing, still all 40 lines while the box under its first half took the focus). In WebKit (ATM-655) it moved
        // by the run's height a few frames later, the run's text replaced by its highlighted text: WebKit's scroll
        // anchoring, anchored inside the run
        await page.waitForTimeout(300);
        const after = await pane.evaluate((p) => p.scrollTop);
        expect(Math.abs(after - before), `the pane moved from ${before} to ${after}`).toBeLessThan(40);
        await expect(box).toBeInViewport();
        const below = await box.evaluate(
          (b, l) => b.getBoundingClientRect().top - (l as HTMLElement).getBoundingClientRect().bottom,
          await line.elementHandle(),
        );
        expect(below).toBeGreaterThanOrEqual(-1);
        expect(below).toBeLessThan(120);
      },
    );

  // ATM-589: a run that ends with an empty line, before the fold that ends the file: the empty line is drawn, its
  // number beside it, and nothing over the fold
  test('a run ending with an empty line before the last fold: its number on its line, nothing over the fold', async ({
    page,
    tasksServer,
  }) => {
    const old = lines(40, (i) => (i === 31 ? '' : null));
    const now = lines(40, (i) => (i === 29 ? 'LINE 29' : i === 31 ? '' : null));
    const patch = [
      'diff --git a/src/e.rs b/src/e.rs',
      '--- a/src/e.rs',
      '+++ b/src/e.rs',
      '@@ -28,4 +28,4 @@',
      ' line 28',
      '-line 29',
      '+LINE 29',
      ' line 30',
      ' ',
      '',
    ].join('\n');
    tasksServer
      .setRevisionDocument(
        'base1',
        projectDocument('src/e.rs', old, { kind: 'code', language: 'rust', line_offset: 1 }),
      )
      .setRevisionDocument(
        'head3',
        projectDocument('src/e.rs', now, { kind: 'code', language: 'rust', line_offset: 1 }),
      );
    await openReviews(page, tasksServer);
    tasksServer.setReview('CR-2', reviewPage({ view: { round: 3, against: null, files: [file('src/e.rs', patch)] } }));
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    const diff = diffOf(page, 'src/e.rs');
    for (const mode of ['Split', 'Unified'] as const) {
      await pickLayout(page, mode);
      await expect(diff.locator('[data-compmd="ready"]').first()).toBeAttached();
      const fold = diff.locator('.diff-fold').last();
      await expect(fold).toContainText('Show 9 unchanged lines');
      const placed = await diff.evaluate((view) => {
        const fold = [...view.querySelectorAll('.diff-fold')].at(-1)!.getBoundingClientRect();
        const run = [...view.querySelectorAll('.diff-run')].at(-1)!;
        const code = run.querySelector('.compmd-page pre')!.getBoundingClientRect();
        const rows = [...run.querySelectorAll('.diff-code')[0].querySelectorAll('.diff-line')].map((l) =>
          l.getBoundingClientRect(),
        );
        const first = rows[0];
        return {
          fold: fold.top,
          last: rows.at(-1)!.bottom,
          code: code.bottom,
          rows: rows.length,
          // The code's lines are as tall as the first row: the empty last line drawn, not the rows squeezed to fit
          lineHeight: first.height,
          text: run.querySelector('.compmd-page pre code')!.textContent,
        };
      });
      // The empty line 31 is a row of its own (Unified: the changed line 29 is two), drawn in the code: the code ends
      // with it, the last row with the code, above the fold
      expect(placed.rows).toBe(mode === 'Split' ? 4 : 5);
      expect(placed.text?.endsWith('line 30\n\n')).toBe(true);
      expect(placed.last).toBeLessThanOrEqual(placed.fold + 1);
      expect(placed.lineHeight).toBeGreaterThan(18);
    }
  });

  // ATM-590: a long line's horizontal scroll bar stays below its code, above the fold row after it
  test('a long line scrolls sideways, its scroll bar below the code: the fold row after it stays clickable', async ({
    page,
    tasksServer,
  }) => {
    const longLine = `let x = "${'word '.repeat(120)}";`;
    const old = lines(40);
    const now = lines(40, (i) => (i === 30 ? longLine : null));
    const patch = [
      'diff --git a/src/w.rs b/src/w.rs',
      '--- a/src/w.rs',
      '+++ b/src/w.rs',
      '@@ -29,3 +29,3 @@',
      ' line 29',
      '-line 30',
      `+${longLine}`,
      ' line 31',
      '',
    ].join('\n');
    tasksServer
      .setRevisionDocument(
        'base1',
        projectDocument('src/w.rs', old, { kind: 'code', language: 'rust', line_offset: 1 }),
      )
      .setRevisionDocument(
        'head3',
        projectDocument('src/w.rs', now, { kind: 'code', language: 'rust', line_offset: 1 }),
      );
    await openReviews(page, tasksServer);
    tasksServer.setReview('CR-2', reviewPage({ view: { round: 3, against: null, files: [file('src/w.rs', patch)] } }));
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    const diff = diffOf(page, 'src/w.rs');
    for (const mode of ['Split', 'Unified'] as const) {
      await pickLayout(page, mode);
      await expect(diff.locator('[data-compmd="ready"]').first()).toBeAttached();
      const fold = diff.locator('.diff-fold').last();
      await expect(fold).toContainText('Show 9 unchanged lines');
      await fold.scrollIntoViewIfNeeded();
      const hit = await fold.evaluate((button) => {
        const box = button.getBoundingClientRect();
        const at = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
        // And just inside its top edge, where a scroll bar above it would reach
        const top = document.elementFromPoint(box.left + box.width / 2, box.top + 2);
        const scroller = [...button.closest('.diff-view')!.querySelectorAll('.compmd-page pre')].find(
          (pre) => pre.scrollWidth > pre.clientWidth,
        );
        // A scroll bar laid over the content (macOS's) can't be had headless: what keeps one off the fold is that a
        // run draws nothing past its end, and the fold row is above whatever it would
        const run = scroller?.closest('.diff-code');
        return {
          center: at === button || button.contains(at),
          top: top === button || button.contains(top),
          scrolls: !!scroller,
          below: scroller ? scroller.getBoundingClientRect().bottom <= box.top + 0.5 : true,
          clipped: run ? getComputedStyle(run).overflowY === 'clip' : false,
          above: getComputedStyle(button).zIndex === '1',
        };
      });
      expect(hit).toEqual({ center: true, top: true, scrolls: true, below: true, clipped: true, above: true });
    }
  });

  // ATM-1136 (docs/review-page-design.md §3): the header on one page, the threads beside the diffs
  test('the one page: the title, whose turn, the tasks as links, the counts; About and the conversation beside the diffs', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer, 'CR-2');
    await expect(page.locator('.review-title')).toContainText('Review 2');
    await expect(page.locator('#review-turn')).toHaveText('Waiting on you');
    await expect(page.locator('.review-bar .review-title-task', { hasText: 'T-001' })).toHaveAttribute(
      'href',
      /task=T-001/,
    );
    // The counts are the threads' filter's alone (CR-487 c27)
    await expect(page.locator('#review-counts')).toHaveCount(0);
    await expect(page.locator('#review-threads [data-filter="open"] .review-count')).toHaveText(/^\d+$/);
    const threads = page.locator('#review-threads');
    await expect(threads.locator('.review-summary')).toContainText('Trims the names.');
    await expect(threads.locator('#review-facts')).toContainText('dev/1');
    await expect(threads.locator('.review-conversation [data-chain="t3"]')).toBeVisible();
    // The diffs at once, in the middle, between the files and the threads
    await expect(card(page, 'src/a.rs')).toBeVisible();
    const [files, middle, side] = await Promise.all(
      ['.review-files', '.review-middle', '#review-threads'].map((s) => page.locator(s).boundingBox()),
    );
    expect(files!.x + files!.width).toBeLessThanOrEqual(middle!.x);
    expect(middle!.x + middle!.width).toBeLessThanOrEqual(side!.x + 1);
  });

  test('the files and the threads close by their toggles, the diffs taking their room', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer, 'CR-2');
    const middle = page.locator('.review-middle');
    const wide = (await middle.boundingBox())!.width;
    // CR-487 c3: each toggle in its own panel's header while it is open, at the diffs' header's edge once closed
    await expect(page.locator('.review-files-head #review-files-toggle')).toBeVisible();
    await expect(page.locator('.review-threads-head #review-threads-toggle')).toBeVisible();
    await page.locator('#review-files-toggle').click();
    await page.locator('#review-threads-toggle').click();
    await expect(page.locator('.review-files')).toBeHidden();
    await expect(page.locator('#review-threads')).toBeHidden();
    await expect(page.locator('.review-tools #review-files-toggle')).toBeVisible();
    await expect(page.locator('.review-tools #review-threads-toggle')).toBeVisible();
    await expect.poll(async () => (await middle.boundingBox())!.width).toBeGreaterThan(wide + 300);
    await page.locator('#review-threads-toggle').click();
    await expect(page.locator('#review-threads')).toBeVisible();
    await expect(page.locator('.review-threads-head #review-threads-toggle')).toBeVisible();
    // ATM-1139: the keys, Ctrl+B the files, Ctrl+Alt+B the threads; what is closed is kept for the review on a reload
    await page.keyboard.press('Control+Alt+KeyB');
    await expect(page.locator('#review-threads')).toBeHidden();
    await page.keyboard.press('Control+KeyB');
    await expect(page.locator('.review-files')).toBeVisible();
    await page.reload();
    await expect(page.locator('.review-files')).toBeVisible();
    await expect(page.locator('#review-threads')).toBeHidden();
    await expect(page.locator('.review-tools #review-threads-toggle')).toBeVisible();
  });

  // ATM-1142: ? lists the page's keys; typed in a box it is the box's, as every key is
  test('? lists the page’s keys, Escape closes it; typed in a comment box, ? and n are text', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer, 'CR-2');
    await expect(card(page, 'src/a.rs')).toBeVisible();
    const list = page.locator('#review-keys-panel');
    await page.keyboard.press('Shift+Slash');
    await expect(list).toBeVisible();
    await expect(list.locator('tr')).toHaveCount(9);
    await expect(list.getByRole('row', { name: /The threads sidebar/ })).toContainText('Ctrl+Alt+B');
    await page.keyboard.press('Escape');
    await expect(list).toBeHidden();
    await page.getByRole('button', { name: 'Comment on the review' }).click();
    const box = page.locator('#review-comment-body');
    await box.pressSequentially('?n');
    await expect(box).toHaveValue('?n');
    await expect(list).toBeHidden();
  });

  test('Diffs: the files as a tree beside their cards, each diff’s sides read at their revisions', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    await expect(page.locator('.review-files li')).toHaveText([
      'docs',
      /A\s*b\.md/,
      'src',
      /M\s*a\.rs/,
      /M\s*README\.md/,
    ]);
    await expect(page.locator('.review-file-card')).toHaveCount(3);
    expect(tasksServer.documentRequests).toEqual(expect.arrayContaining(['src/a.rs@base1', 'src/a.rs@head3']));
    // A new file has no side before: only its side after is read
    await expect
      .poll(() => tasksServer.documentRequests.filter((r) => r.startsWith('docs/b.md')))
      .toEqual(['docs/b.md@head3']);
  });

  // ATM-985 (ATM-IN-38): a new document in split view gets the whole width, not half of it beside an empty side
  test('split, a new document: one column across the card, labeled New file; a changed file is split', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    const added = diffOf(page, 'docs/b.md');
    await expect(added).toHaveAttribute('data-mode', 'split');
    await expect(added).toHaveAttribute('data-one-side', 'added');
    await expect(added.locator('.diff-one-side')).toHaveText('New file');
    await expect(added.locator('.diff-old')).toHaveCount(0);
    const column = await added.locator('.diff-run .diff-column').first().boundingBox();
    const card = await added.boundingBox();
    expect(column!.width).toBeGreaterThan(card!.width * 0.9);
    // Rendered, the same: one page across the card
    await page.getByRole('group', { name: 'View' }).getByRole('button', { name: 'Rendered' }).click();
    await expect(added.locator('.diff-pane')).toHaveCount(1);
    await expect(added.getByText('New file')).toBeVisible();
    // A file with both sides keeps its two
    await expect(diffOf(page, 'src/a.rs').locator('.diff-run').first().locator('.diff-column')).toHaveCount(2);
  });

  // ATM-1025: CompMD's code-block bar over each run (since CompMD 0.20.0) in the page's style, not the browser's
  test('a run’s code bar: its language and lines, and Copy a text button in the page’s style', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    const bar = diffOf(page, 'src/a.rs').locator('.compmd-code-bar').first();
    await expect(bar).toBeVisible();
    const label = await bar.evaluate((el) => ({
      language: getComputedStyle(el, '::before').content,
      lines: getComputedStyle(el, '::after').content,
    }));
    expect(label).toEqual({ language: '"rust"', lines: '"· 2 lines"' });
    const copy = bar.locator('.compmd-code-copy');
    const style = () =>
      copy.evaluate((el) => {
        const s = getComputedStyle(el);
        const page = getComputedStyle(document.documentElement);
        return {
          background: s.backgroundColor,
          border: s.borderTopColor,
          radius: s.borderTopLeftRadius,
          font: s.fontFamily === getComputedStyle(document.body).fontFamily,
          // The theme's border color, as a computed color (a token's value is as written)
          themeBorder: (() => {
            const probe = document.createElement('div');
            probe.style.color = page.getPropertyValue('--border');
            document.body.append(probe);
            const color = getComputedStyle(probe).color;
            probe.remove();
            return color;
          })(),
        };
      });
    const resting = await style();
    // No fill and no edge at rest: a text button, not the browser's gray one
    expect(resting).toMatchObject({
      background: 'rgba(0, 0, 0, 0)',
      border: 'rgba(0, 0, 0, 0)',
      radius: '4px',
      font: true,
    });
    // On hover, the theme's edge
    await copy.hover();
    await expect
      .poll(async () => {
        const hovered = await style();
        return hovered.border === hovered.themeBorder && hovered.background !== 'rgba(0, 0, 0, 0)';
      })
      .toBe(true);
  });

  // ATM-596 (Hakan: CompMD's CR-1 had pnpm-lock.yaml last in the tree, mid-way in the diffs)
  test('the diffs come in the tree’s order, not git’s; the next file is the tree’s next', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    // As git lists them, by path: README.md between nothing and the folders
    tasksServer.setReview(
      'CR-2',
      reviewPage({
        view: {
          round: 3,
          against: null,
          files: [file('README.md', PATCH_C), file('docs/b.md', PATCH_B, 'added', null), file('src/a.rs', PATCH_A)],
        },
      }),
    );
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    const tree = ['docs/b.md', 'src/a.rs', 'README.md'];
    await expect
      .poll(() => page.locator('.review-file-name').evaluateAll((els) => els.map((e) => e.getAttribute('data-file'))))
      .toEqual(tree);
    await expect
      .poll(() => page.locator('.review-file-card').evaluateAll((els) => els.map((e) => e.getAttribute('data-file'))))
      .toEqual(tree);
    // Moving from the first file goes down the tree
    await page.locator('.review-file-name[data-file="docs/b.md"]').click();
    await page.locator('.review-diffs').focus();
    await page.keyboard.press(']');
    await expect(page.locator('.review-file.current .review-file-name')).toHaveAttribute('data-file', 'src/a.rs');
    await page.keyboard.press(']');
    await expect(page.locator('.review-file.current .review-file-name')).toHaveAttribute('data-file', 'README.md');
  });

  // ATM-595: a folder folds, all of them at once, kept across a reload; going to a file in a folded folder opens it
  test('the tree’s folders fold: one, or all at once, kept across a reload; going to a file opens its folder', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    const rows = page.locator('.review-files li');
    await page.getByRole('button', { name: 'Collapse src' }).click();
    await expect(rows).toHaveText(['docs', /A\s*b\.md/, /src\s*1 file/, /M\s*README\.md/]);
    await expect(page.locator('.review-folder[data-folder="src"]')).toHaveAttribute('aria-expanded', 'false');
    await page.reload();
    await expect(rows).toHaveText(['docs', /A\s*b\.md/, /src\s*1 file/, /M\s*README\.md/]);
    await page.getByRole('button', { name: 'Collapse all folders' }).click();
    await expect(rows).toHaveText([/docs\s*1 file/, /src\s*1 file/, /M\s*README\.md/]);
    // The next file, from the keyboard: src/a.rs, in a folded folder, opens it
    await page.locator('.review-diffs').focus();
    await page.keyboard.press(']');
    await expect(page.locator('.review-file.current .review-file-name')).toHaveAttribute('data-file', /./);
    const current = await page.locator('.review-file.current .review-file-name').getAttribute('data-file');
    const folder = current!.split('/')[0];
    await expect(page.locator(`.review-folder[data-folder="${folder}"]`)).toHaveAttribute('aria-expanded', 'true');
    await page.getByRole('button', { name: 'Expand all folders' }).click();
    await expect(rows).toHaveCount(5);
  });

  test('the file gone to, the round and the round against are the address’s, and are asked of the server', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    await page.locator('.review-file-name[data-file="README.md"]').click();
    await expect(page.locator('.review-file.current .review-file-name')).toHaveAttribute('data-file', 'README.md');
    await expect(card(page, 'README.md')).toBeInViewport();
    // The address follows once the page is idle
    await expect.poll(() => shown(page)).toBe(reviewPath(tasksServer, '/CR-2/diffs?file=README.md'));
    // The address's file opens the page at it
    await page.reload();
    await expect(page.locator('.review-file.current .review-file-name')).toHaveAttribute('data-file', 'README.md');
    await pickRounds(page, 3, 1);
    await expect.poll(() => tasksServer.reviewRequests.at(-1)).toBe('CR-2?round=3&against=1');
    expect(shown(page)).toBe(reviewPath(tasksServer, '/CR-2/diffs?round=3&against=1&file=README.md'));
    await pickRounds(page, 2, 1);
    await expect.poll(() => tasksServer.reviewRequests.at(-1)).toBe('CR-2?round=2&against=1');
  });

  // ATM-725, CR-487 c15: the rounds shown, a range on one line on the diffs' header, each end its own list
  test('the range: each end lists the rounds, an end that can’t be disabled; each view asked of the server', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    // In the title row, before the poke (CR-487 c24)
    const bar = page.locator('.review-title-row .review-bar');
    await expect(bar.locator('#review-round')).toHaveText('Round 3');
    await expect(bar.locator('#review-against')).toHaveText('baseline');
    await page.locator('#review-against').click();
    expect(
      await page.locator('#review-against-menu [data-round]').evaluateAll((items) => items.map((i) => i.dataset.round)),
    ).toEqual(['3', '2', '1', '0']);
    await expect(page.locator('#review-against-menu [data-round="3"]')).toHaveAttribute('data-disabled', '');
    await expect(page.locator('#review-against-menu [data-round="0"]')).toHaveAttribute('aria-checked', 'true');
    await page.locator('#review-against-menu [data-round="2"]').click();
    await expect.poll(() => tasksServer.reviewRequests.at(-1)).toBe('CR-2?round=3&against=2');
    await expect(page.locator('#review-against')).toHaveText('Round 2');
    // Against round 2, rounds 1 and 2 can't be the end
    await page.locator('#review-round').click();
    await expect(page.locator('#review-round-menu [data-round="2"]')).toHaveAttribute('data-disabled', '');
    await page.keyboard.press('Escape');
    // Back to the baseline: the view the page opened on
    await pickRounds(page, 3, 0);
    await pickRounds(page, 1, 0);
    await expect.poll(() => tasksServer.reviewRequests.at(-1)).toBe('CR-2?round=1');
  });

  test('a comment on a round the view doesn’t hold is listed, linking to its round, not placed', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    // Since round 2: c1, made on round 2, is on a round the view doesn't hold
    const chains: Record<string, unknown>[] = reviewPage().chains;
    chains[0] = { ...chains[0], anchor: { ...reviewPage().chains[0].anchor, round: 2 }, in_view: false };
    tasksServer.setReview('CR-2', reviewPage({ chains, view: { ...reviewPage().view, against: 2 } }));
    await page.reload();
    const listed = card(page, 'src/a.rs').locator('.review-elsewhere[data-chain="t1"]');
    await expect(listed).toContainText('A comment on round 2');
    await expect(card(page, 'src/a.rs').locator('[data-comment="c1"]')).toHaveCount(0);
    await listed.getByRole('button', { name: /see it on round 2, lines 3–3/ }).click();
    await expect.poll(() => tasksServer.reviewRequests.at(-1)).toBe('CR-2?round=2');
  });

  test('a drifted chain links to the round it was made on', async ({ page, tasksServer }) => {
    await openDiffs(page, tasksServer);
    await page.getByRole('button', { name: /see it where it was made, round 1, lines 7–8/ }).click();
    await expect.poll(() => tasksServer.reviewRequests.at(-1)).toBe('CR-2?round=1');
  });

  // ATM-1130: atm follows a comment's line from its blame origin; the page shows it where atm found it
  test('a comment follows its line to the file a rename moved it to; an outdated one names the commit, with its snippet', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    const chains: Record<string, unknown>[] = reviewPage().chains;
    // Made on src/old.rs in round 1, found on src/a.rs's line 3 in round 3
    chains[0] = {
      ...chains[0],
      anchor: { ...reviewPage().chains[0].anchor, round: 1, path: 'src/old.rs', lines: [2, 2] },
      path: 'src/a.rs',
    };
    // Its line changed by a later commit: outdated, its lines as they were kept
    chains[1] = { ...chains[1], placed: null, outdated_by: 'abcdef0123456789abcdef0123456789abcdef01' };
    tasksServer.setReview('CR-2', reviewPage({ chains }));
    await page.reload();
    const a = card(page, 'src/a.rs');
    // Its mark on src/a.rs (the chain itself in the threads, ATM-1137)
    await expect(a.locator('.thread-mark[data-chain="t1"]')).toBeVisible();
    const outdated = a.locator('.review-drifted.review-outdated[data-chain="t2"]');
    await expect(outdated).toContainText("Commit abcdef0 changed a comment's line");
    await expect(a.locator('.review-snippet[data-chain="t2"]')).toHaveText('gone');
    await outdated.getByRole('button', { name: /see it where it was made, round 1, lines 7–8/ }).click();
    await expect.poll(() => tasksServer.reviewRequests.at(-1)).toBe('CR-2?round=1');
  });

  // ATM-1129: whose each line is, as atm says: the files sidebar shows this review's files or the range's every one,
  // and its lines can be colored apart from other tasks'
  test('This review lists its own files, Everything in the range all; its lines colored apart from others’ on asking', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    const files = [
      { ...file('src/a.rs', PATCH_A), review_lines: { in_review: true, added: [3], deleted: [3] } },
      { ...file('docs/b.md', PATCH_B, 'added', null), review_lines: { in_review: false, added: [], deleted: [] } },
      file('README.md', PATCH_C),
    ];
    tasksServer.setReview('CR-2', reviewPage({ view: { round: 3, against: null, files } }));
    await page.reload();
    const listed = page.locator('.review-files .review-file-name');
    // This review's, the default: another task's docs/b.md isn't listed, nor shown
    await expect(page.locator('#review-scope-review')).toHaveAttribute('aria-checked', 'true');
    await expect(listed).toHaveText([/a\.rs/, /README\.md/]);
    await expect(page.locator('.diff-view[data-path="docs/b.md"]')).toHaveCount(0);
    await page.locator('#review-scope-range').click();
    await expect(listed).toHaveText([/b\.md/, /a\.rs/, /README\.md/]);
    await expect(diffOf(page, 'docs/b.md')).toBeVisible();
    // Kept in this browser
    await page.reload();
    await expect(page.locator('#review-scope-range')).toHaveAttribute('aria-checked', 'true');
    // Off by default; on, a.rs's line 31, another task's, is gray, its line 3 the review's; README.md, whose lines
    // atm didn't attribute, has none apart
    const a = diffOf(page, 'src/a.rs');
    // In the Layout combo (ATM-1138): this review's lines colored, or all
    const color = (coloring: 'review' | 'all') =>
      inLayoutMenu(page, async (menu) => {
        const other = menu.locator(`[data-coloring="${coloring === 'review' ? 'all' : 'review'}"]`);
        await expect(other).toHaveAttribute('aria-checked', 'true');
        await menu.locator(`[data-coloring="${coloring}"]`).click();
        await expect(menu.locator(`[data-coloring="${coloring}"]`)).toHaveAttribute('aria-checked', 'true');
      });
    await expect(page.locator('.diff-line.other')).toHaveCount(0);
    await color('review');
    await expect(a.locator('.diff-line.other')).toHaveCount(1);
    await expect(a.locator('.diff-line.other .diff-number')).toHaveText('31');
    await expect(a.locator('.diff-tint.other')).toHaveCount(1);
    await expect(diffOf(page, 'README.md').locator('.diff-line.other')).toHaveCount(0);
    await color('all');
    await expect(page.locator('.diff-line.other')).toHaveCount(0);
  });

  test('a refresh that changed nothing changes nothing on the page: no diff made again, nothing read again', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    await page.locator('.diff-view[data-path="src/a.rs"]').evaluate((el) => ((el as HTMLElement).dataset.kept = 'yes'));
    const reads = tasksServer.documentRequests.length;
    const asked = tasksServer.reviewRequests.length;
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect.poll(() => tasksServer.reviewRequests.length).toBeGreaterThan(asked);
    await page.waitForTimeout(200);
    await expect(page.locator('.diff-view[data-path="src/a.rs"]')).toHaveAttribute('data-kept', 'yes');
    await expect(page.locator('.diff-loading')).toHaveCount(0);
    expect(tasksServer.documentRequests.length).toBe(reads);
  });

  test('the threads’ comments: every chain on a file, all, open or resolved; a chain’s place goes to its file', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer, 'CR-2');
    const list = page.locator('#review-comments');
    const listed = list.locator('.chain');
    // t3, on the review as a whole, is the conversation's only (CR-487 c2)
    await expect(listed).toHaveCount(2);
    await expect(page.locator('#review-conversation [data-chain="t3"]')).toHaveCount(1);
    // The filter is the Conversation heading's, for both (CR-487 c12)
    // t3, resolved, goes under Open and stays under Resolved
    const filter = page.locator('#review-threads-heading .review-filter');
    await filter.getByRole('button', { name: /^Open/ }).click();
    await expect(listed).toHaveCount(2);
    await expect(page.locator('#review-conversation [data-chain="t3"]')).toHaveCount(0);
    await expect(page.locator('#review-conversation')).toContainText('Nothing open on the review as a whole.');
    await filter.getByRole('button', { name: /^Resolved/ }).click();
    await expect(listed).toHaveCount(0);
    await expect(list).toContainText('Nothing resolved on the files yet.');
    await expect(page.locator('#review-conversation [data-chain="t3"]')).toHaveCount(1);
    await filter.getByRole('button', { name: /^All/ }).click();
    await list.getByRole('button', { name: 'src/a.rs · Line 3', exact: true }).click();
    await expect(card(page, 'src/a.rs')).toBeInViewport();
  });
});

test.describe('the diff viewer on a review’s page', () => {
  test('split and unified for every file, kept for the next page; unchanged runs folded until shown', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    const view = diffOf(page, 'src/a.rs');
    await expect(view).toHaveAttribute('data-mode', 'split');
    await expect(view.locator('.diff-run').first().locator('.diff-column')).toHaveCount(2);
    await pickLayout(page, 'Unified');
    await expect(page.locator('.diff-view[data-mode="unified"]')).toHaveCount(3);
    await expect(view.locator('.diff-run').first().locator('.diff-column')).toHaveCount(1);
    // CompMD done drawing the file again in Unified, as openDiffs waits (ATM-780): until then its rows are still being
    // made, and a fold counted and clicked then is one being replaced (2 runs in 5 on CompMD 0.12.0)
    await expect(view.locator('.compmd:not([data-compmd="ready"])')).toHaveCount(0);
    // Between the two hunks: lines 5 to 28 folded
    const fold = view.getByRole('button', { name: /Show \d+ unchanged lines/ }).nth(1);
    const shownBefore = await view.locator('.diff-line').count();
    await fold.click();
    await expect.poll(() => view.locator('.diff-line').count()).toBeGreaterThan(shownBefore);
    await page.reload();
    await expect(diffOf(page, 'src/a.rs')).toHaveAttribute('data-mode', 'unified');
  });

  // ATM-1133: what is behind a line, on the line under the pointer, with Annotations on
  test('Annotations: off by default; on, a line shows a button per kind behind it, one item opening at once, several a list', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setLineAnnotations('src/a.rs', 'head3', 3, {
      lines: [
        {
          line: 3,
          owner: { Task: 'T-001' },
          history: [{ commit: 'head3', owner: { Task: 'T-001' } }],
          reviews: [
            { review: 'CR-1', round: 1 },
            { review: 'CR-2', round: 3 },
          ],
          chains: [{ chain: { review: 'CR-2', chain: 't1' }, version: { kind: 'current' } }],
        },
      ],
      tasks: [{ key: 'T-001', name: '<b>Set up</b> the project' }],
      reviews: [
        { review: 'CR-1', title: 'Review 1' },
        { review: 'CR-2', title: 'Review 2' },
      ],
      comments: [{ review: 'CR-2', chain: 't1', author: 'Ana', excerpt: 'Why upper case?', resolved: false }],
    });
    await openDiffs(page, tasksServer);
    // In the Layout combo (ATM-1138)
    const annotations = (on: boolean) =>
      inLayoutMenu(page, async (menu) => {
        const item = menu.locator('#review-annotate');
        if ((await item.getAttribute('aria-checked')) !== String(on)) await item.click();
        await expect(item).toHaveAttribute('aria-checked', String(on));
      });
    const annotationsOn = (on: boolean) =>
      inLayoutMenu(page, (menu) =>
        expect(menu.locator('#review-annotate')).toHaveAttribute('aria-checked', String(on)),
      );
    await annotationsOn(false);
    const newSide = diffOf(page, 'src/a.rs').locator('.diff-new').first();
    const line3 = newSide.getByRole('button', { name: 'Line 3', exact: true });
    // Off: nothing asked, whatever the pointer rests on
    await line3.hover();
    await page.waitForTimeout(400);
    expect(tasksServer.annotationRequests).toEqual([]);

    await annotations(true);
    await drawn(diffOf(page, 'src/a.rs'));
    await line3.hover();
    const marks = newSide.locator('.line-marks');
    await expect(marks.getByRole('button', { name: 'Open T-001' })).toBeVisible();
    expect(tasksServer.annotationRequests).toContain('src/a.rs@head3:3');
    // A task's name is text: its markup shows as written
    await expect(marks.getByRole('button', { name: 'Open T-001' })).toHaveAttribute(
      'title',
      'T-001: <b>Set up</b> the project',
    );

    // One comment: opened at once, in a tab of its own, in its review
    const comment = page.context().waitForEvent('page');
    await marks.getByRole('button', { name: 'Open CR-2 t1' }).click();
    const commentTab = await comment;
    await expect.poll(() => decodeURIComponent(commentTab.url())).toMatch(/reviews\/CR-2.*comment=t1/);
    await commentTab.close();

    // Two reviews: a list, each opening at its round
    await line3.hover();
    await marks.getByRole('button', { name: '2 reviews behind line 3' }).click();
    const list = page.getByRole('dialog', { name: 'The reviews behind line 3' });
    await expect(list.getByText('Review 1')).toBeVisible();
    const review = page.context().waitForEvent('page');
    await list.getByRole('button', { name: /CR-1 round 1/ }).click();
    const reviewTab = await review;
    await expect.poll(() => decodeURIComponent(reviewTab.url())).toMatch(/reviews\/CR-1.*round=1/);
    await reviewTab.close();
    await expect(list).toHaveCount(0);

    // Kept for the next page
    await page.reload();
    await annotationsOn(true);
  });

  // ATM-731 (Hakan): the file as it is after the change, nothing marked
  test('Final: each file as it is after the change, whole and unmarked; its chains on their lines; kept for the next page', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    await pickLayout(page, 'Final');
    const view = diffOf(page, 'src/a.rs');
    await expect(page.locator('.diff-view[data-mode="final"]')).toHaveCount(3);
    // src/a.rs after round 3: 41 lines (40, and line 30b added), each numbered once, nothing folded or marked
    await expect(view.locator('.diff-line')).toHaveCount(41);
    await expect(view.getByRole('button', { name: /Show \d+ unchanged/ })).toHaveCount(0);
    for (const marked of ['.diff-removed', '.diff-added', '.diff-changed'])
      await expect(view.locator(`.diff-line${marked}`), marked).toHaveCount(0);
    await expect(view.locator('.diff-code.both')).toHaveCount(0);
    // The chain on LINE 3 (new side): its mark stays under its line, in the file
    await expect(view.locator('.diff-run + .thread-mark-row [data-chain="t1"]').first()).toBeVisible();
    await expect(view.locator('.diff-elsewhere [data-chain="t1"]')).toHaveCount(0);
    await page.reload();
    await expect(diffOf(page, 'src/a.rs')).toHaveAttribute('data-mode', 'final');
    // The Layout combo's three, Final checked and named on its button (ATM-1138)
    await expect(page.locator('#review-layout')).toContainText('Final');
    await inLayoutMenu(page, async (menu) => {
      await expect(menu.locator('[data-layout]')).toHaveCount(3);
      await expect(menu.locator('[data-layout="final"]')).toHaveAttribute('aria-checked', 'true');
    });
  });

  // ATM-910: Final flickered now and then, as the page asked for the review again
  test('Final across refreshes: the same review redraws nothing; a reply redraws only its chain', async ({
    page,
    tasksServer,
  }) => {
    await page.clock.install();
    await openDiffs(page, tasksServer);
    await pickLayout(page, 'Final');
    const paths = ['src/a.rs', 'docs/b.md', 'README.md'];
    for (const p of paths) await drawn(diffOf(page, p));
    // Settled first: what is drawn when the page is idle drawn
    await page.clock.runFor(2000);
    for (const p of paths) await drawn(diffOf(page, p));
    const nothing = { changes: 0, blank: false, lines: 0, fewest: 0 };
    await watchRedraws(page, paths);
    await page.clock.runFor(10_000);
    for (const [p, seen] of Object.entries(await redraws(page)))
      expect(seen, p).toEqual({ ...nothing, lines: seen.lines, fewest: seen.lines });
    // A reply on the chain at line 3: shown, the file's text untouched
    const replied = reviewPage();
    replied.chains[0].comments[0].replies.push(comment('c9', 'Because.'));
    tasksServer.setReview('CR-2', replied);
    await watchRedraws(page, paths);
    await page.clock.runFor(10_000);
    // In the threads (ATM-1137); its mark in the diff counts it (the reader's own: shown at once, ATM-1140)
    await expect(page.locator('#review-threads [data-chain="t1"]').getByText('Because.')).toBeVisible();
    await expect(diffOf(page, 'src/a.rs').locator('.thread-mark[data-chain="t1"] .thread-mark-count')).toHaveText('2');
    for (const [p, seen] of Object.entries(await redraws(page)))
      expect(seen, p).toEqual({ ...nothing, lines: seen.lines, fewest: seen.lines });
  });

  // ATM-910: a live review's every refresh is a new revision of each file; a file longer than a chunk (Final shows each
  // whole) was drawn again from its first chunk each time, its CompMD blocks blank until drawn
  for (const view of ['source', 'rendered'] as const)
    test(
      `Final on a live review (${view}): a new revision of the same long text redraws nothing`,
      WEBKIT_TOO,
      async ({ page, tasksServer }) => {
        await page.clock.install();
        const code = Array.from({ length: 300 }, (_, k) => `let value_${k} = ${k};`);
        // Short, so the long file after it is in view and made
        const plan = Array.from({ length: 60 }, (_, k) =>
          k % 3 === 0 ? `## Part ${k}` : `Paragraph ${k} of the plan.`,
        );
        /** A file grown from one line to `lines`, its after side the revision `rev` */
        const entry = (
          path: string,
          lines: string[],
          rev: string,
          doc: (text: string) => ReturnType<typeof projectDocument>,
        ) => {
          const added = lines.map((l) => `+${l}`).join('\n');
          const patch = `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1 +1,${lines.length} @@\n-old\n${added}\n`;
          tasksServer
            .setRevisionDocument(`base-${path}`, doc('old\n'))
            .setRevisionDocument(rev, doc(lines.join('\n') + '\n'));
          return { ...file(path, patch, 'modified', `base-${path}`), after: rev };
        };
        const rust = { kind: 'code', language: 'rust', line_offset: 1 } as const;
        const live = (rev: string) =>
          reviewPage({
            review: header(5, 'live', { tasks: [], baseline: 'a1b2c3d4e5'.repeat(4) }),
            rounds: [],
            chains: [],
            view: {
              round: 1,
              against: null,
              now: true,
              files: [
                entry('src/long.rs', code, `${rev}-rs`, (t) => projectDocument('src/long.rs', t, rust)),
                entry('docs/plan.md', plan, `${rev}-md`, (t) => projectDocument('docs/plan.md', t)),
              ],
            },
            needs_you: false,
          });
        tasksServer.setReview('CR-5', live('a'));
        await openReviews(page, tasksServer, 'CR-5');
        await pickLayout(page, 'Final');
        if (view === 'rendered') await page.getByRole('button', { name: 'Rendered', exact: true }).click();
        const paths = ['src/long.rs', 'docs/plan.md'];
        for (const p of paths) await drawn(diffOf(page, p));
        // Every chunk drawn first
        await page.clock.runFor(2000);
        await expect(diffOf(page, 'src/long.rs').locator('.diff-line')).toHaveCount(300);
        for (const rev of ['b', 'c', 'd']) {
          tasksServer.setReview('CR-5', live(rev));
          await watchRedraws(page, paths);
          await page.clock.runFor(5000);
          // The new revision read (the refresh happened), then time for what it would draw a chunk at a time
          await expect.poll(() => tasksServer.documentRequests, rev).toContain(`src/long.rs@${rev}-rs`);
          await page.clock.runFor(2000);
          for (const [p, seen] of Object.entries(await redraws(page)))
            expect(seen, `${rev}: ${p}`).toEqual({ changes: 0, blank: false, lines: seen.lines, fewest: seen.lines });
        }
      },
    );

  test('Rendered: a Markdown file on the document viewer’s page, with its line numbers; Unified shows one side', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    tasksServer.setReview(
      'CR-2',
      reviewPage({ view: { round: 3, against: null, files: [file('docs/plan.md', PATCH_D)] } }),
    );
    await page.goto(reviewPath(tasksServer, '/CR-2?file=docs/plan.md'));
    const view = diffOf(page, 'docs/plan.md');
    await expect(view.locator('.diff-line').first()).toBeVisible();
    // ATM-691 (Hakan): its tooltip says where its look is set
    await expect(page.getByRole('button', { name: 'Rendered' })).toHaveAttribute(
      'title',
      /document style and text size are in Settings/,
    );
    await page.getByRole('button', { name: 'Rendered' }).click();
    await expect(view).toHaveAttribute('data-view', 'rendered');
    await expect(view.locator('.diff-pane')).toHaveCount(2);
    // Each side's lines numbered beside their text, as the document viewer numbers them; the changed line marked
    const newSide = view.locator('.diff-pane.diff-new');
    await expect(newSide.locator('.doc-gutter-lines [data-line="5"]')).toHaveClass(/marked/);
    await expect(newSide.locator('.diff-block-mark.diff-added')).not.toHaveCount(0);
    // The heading is more than three lines from the change: folded, as the source view folds it (ATM-591); opened
    await expect(newSide.locator('.doc-gutter-lines [data-line="1"]')).toHaveCount(0);
    await newSide.getByRole('button', { name: 'Show 2 unchanged lines' }).click();
    await expect(newSide.locator('.doc-gutter-lines [data-line="1"]')).toBeVisible();
    await drawn(newSide);
    // The document viewer's own page on a desk (ATM-645: DocumentPage), all shown, its last text inside it; the numbers
    // in its margin, clear of the text
    await expect(newSide).toHaveClass(/doc-sheet/);
    await expect(newSide.locator('.doc-fold')).toHaveCount(0);
    const sheet = (await newSide.locator('.doc-page').boundingBox())!;
    const last = (await newSide.locator('.compmd-page > :last-child').boundingBox())!;
    expect(last.y + last.height).toBeLessThanOrEqual(sheet.y + sheet.height);
    const number = (await newSide.locator('.doc-gutter-lines [data-line="1"]').boundingBox())!;
    const heading = (await newSide.locator('.compmd-page h1').boundingBox())!;
    expect(number.x + number.width).toBeLessThanOrEqual(heading.x);
    // ATM-691: the text size from Settings (on <html>) scales the rendered side's text; its numbers follow it
    const text = newSide.locator('.compmd').first();
    const fontSize = () => text.evaluate((el) => parseFloat(getComputedStyle(el).fontSize));
    const medium = await fontSize();
    await page.evaluate(() => (document.documentElement.dataset.docSize = 'huge'));
    await expect.poll(fontSize).toBeCloseTo(medium * 1.3, 1);
    // Level with the heading's text, not its box (a style's heading has padding and a rule under it, ATM-706)
    const headingText = () =>
      newSide.locator('.compmd-page h1').evaluate((el) => {
        const r = document.createRange();
        r.selectNodeContents(el);
        const box = r.getClientRects()[0];
        return box.top + box.height / 2;
      });
    await expect
      .poll(async () => {
        const n = (await newSide.locator('.doc-gutter-lines [data-line="1"]').boundingBox())!;
        return Math.abs(n.y + n.height / 2 - (await headingText()));
      })
      .toBeLessThan(4);
    await pickLayout(page, 'Unified');
    await expect(view.locator('.diff-pane')).toHaveCount(1);
    await expect(view.locator('.diff-pane')).toHaveClass(/diff-new/);
  });

  // ATM-978: zoom where people read. The source view's code text grows, its rows with it; the rendered view's page is
  // drawn larger as a whole, laid out as at 100% (as a PDF zooms), and the side scrolls sideways. ⌘ or Ctrl with + − 0,
  // and the bar's buttons; a level per view, kept for the next page; the keys left alone in a box
  test(
    'zoom: the code’s text in the source view, the page whole in the rendered view; keys and buttons, a level per view',
    WEBKIT_TOO,
    async ({ page, tasksServer }) => {
      await openReviews(page, tasksServer);
      tasksServer.setReview(
        'CR-2',
        reviewPage({ view: { round: 3, against: null, files: [file('docs/plan.md', PATCH_D)] } }),
      );
      await page.goto(reviewPath(tasksServer, '/CR-2?file=docs/plan.md'));
      const view = diffOf(page, 'docs/plan.md');
      await expect(view.locator('.diff-line').first()).toBeVisible();
      // The diffs the window's width but the files' (ATM-1136): the zoomed page's heading in its side
      await page.locator('#review-threads-toggle').click();
      await expect(page.locator('#review-threads')).toBeHidden();
      const level = page.locator('#review-zoom-level');
      await expect(level).toHaveText('100%');

      // Source: the code's text size, and the rows measured from it
      // Found and read in one call in the page: CompMD renders the code twice, and an element found before its second
      // render and read after it is out of the page, with no computed size (NaN; CI)
      const codeSize = () =>
        view
          .locator('.diff-code .compmd-page code')
          .evaluateAll((els) => (els[0] ? parseFloat(getComputedStyle(els[0]).fontSize) : 0));
      const row = view.locator('.diff-line').first();
      const rowHeight = async () => (await row.boundingBox())!.height;
      await expect.poll(codeSize).toBeGreaterThan(0);
      const [size100, row100] = [await codeSize(), await rowHeight()];
      await page.keyboard.press('ControlOrMeta+Equal');
      await expect(level).toHaveText('110%');
      await page.locator('#review-zoom-in').click();
      await expect(level).toHaveText('125%');
      await expect.poll(codeSize).toBeCloseTo(size100 * 1.25, 0);
      await expect.poll(rowHeight).toBeGreaterThan(row100 * 1.15);
      await page.keyboard.press('ControlOrMeta+Minus');
      await expect(level).toHaveText('110%');

      // Rendered: its own level, from 100%; the page drawn larger as a whole, the same lines in it
      await page.getByRole('button', { name: 'Rendered' }).click();
      await expect(view).toHaveAttribute('data-view', 'rendered');
      await expect(level).toHaveText('100%');
      const newSide = view.locator('.diff-pane.diff-new');
      await newSide.getByRole('button', { name: 'Show 2 unchanged lines' }).click();
      await drawn(newSide);
      const sheet = newSide.locator('.doc-page');
      const heading = newSide.locator('.compmd-page h1');
      const [sheet100, heading100] = [(await sheet.boundingBox())!, (await heading.boundingBox())!];
      for (let i = 0; i < 3; i += 1) await page.locator('#review-zoom-in').click();
      await expect(level).toHaveText('150%');
      await expect(newSide).toHaveAttribute('data-zoom', '150');
      await expect.poll(async () => (await sheet.boundingBox())!.width / sheet100.width).toBeCloseTo(1.5, 1);
      const heading150 = (await heading.boundingBox())!;
      expect(heading150.height / heading100.height).toBeCloseTo(1.5, 1);
      // Wider than its side: the side scrolls sideways
      expect(await newSide.evaluate((el) => el.scrollWidth > el.clientWidth + 10)).toBe(true);
      // The margin's numbers drawn with the page, level with their text
      const number = (await newSide.locator('.doc-gutter-lines [data-line="1"]').boundingBox())!;
      expect(Math.abs(number.y + number.height / 2 - (heading150.y + heading150.height / 2))).toBeLessThan(8);
      // A comment picked on the zoomed page lands on its line, its box level with it in the margin
      await page.mouse.move(heading150.x + 30, heading150.y + heading150.height / 2);
      await newSide.getByRole('button', { name: 'Comment on line 1' }).click();
      const composer = view.locator('.diff-composer');
      await expect(composer).toContainText('Line 1'); // In a box, the keys are the box's
      await page.getByRole('textbox', { name: 'Comment on line 1' }).press('ControlOrMeta+Equal');
      await expect(level).toHaveText('150%');
      await composer.getByRole('button', { name: 'Cancel' }).click();

      // Each view keeps its own level, and both are kept for the next page
      await page.getByRole('button', { name: 'Source' }).click();
      await expect(level).toHaveText('110%');
      await page.reload();
      await expect(diffOf(page, 'docs/plan.md').locator('.diff-line').first()).toBeVisible();
      await expect(level).toHaveText('110%');
      await page.getByRole('button', { name: 'Rendered' }).click();
      await expect(level).toHaveText('150%');
      await level.click();
      await expect(level).toHaveText('100%');
      await expect(diffOf(page, 'docs/plan.md').locator('.diff-pane.diff-new')).toHaveAttribute('data-zoom', '100');
    },
  );

  // ATM-983 (ATM-IN-42): the rendered view's page is the document viewer's sheet of paper: a narrower window, a side of
  // a split, never squishes it or breaks its lines elsewhere; the side scrolls it sideways instead. Split and Unified
  test(
    'Rendered: the page a sheet of paper, the same width and line breaks at any window width; narrower, the side scrolls sideways',
    WEBKIT_TOO,
    async ({ page, tasksServer }) => {
      const long = (ending: string) => `# A long line\n\n${'A word or two more. '.repeat(40)}\n\n${ending}\n`;
      const patch =
        'diff --git a/docs/long.md b/docs/long.md\n--- a/docs/long.md\n+++ b/docs/long.md\n' +
        '@@ -5 +5 @@\n-Old ending.\n+New ending.\n';
      await openReviews(page, tasksServer);
      tasksServer
        .setRevisionDocument('base1', projectDocument('docs/long.md', long('Old ending.')))
        .setRevisionDocument('head3', projectDocument('docs/long.md', long('New ending.')));
      tasksServer.setReview(
        'CR-2',
        reviewPage({ view: { round: 3, against: null, files: [{ ...file('docs/long.md', patch), after: 'head3' }] } }),
      );
      // Wide enough for both sides of a split at the page's width, beside the files and the threads (ATM-1136)
      await page.setViewportSize({ width: 3200, height: 900 });
      await page.goto(reviewPath(tasksServer, '/CR-2?file=docs/long.md'));
      const view = diffOf(page, 'docs/long.md');
      await expect(view.locator('.diff-line').first()).toBeVisible();
      await page.getByRole('button', { name: 'Rendered' }).click();
      for (const layout of ['Split', 'Unified']) {
        await page.setViewportSize({ width: 3200, height: 900 });
        if (layout === 'Unified') await pickLayout(page, 'Unified');
        const side = view.locator('.diff-pane.diff-new');
        // The paragraph is near the change: shown, not folded
        await expect(side.locator('.compmd-page p').first()).toBeVisible();
        await drawn(side);
        /** The page's width, its paragraph's lines and height, and whether the side scrolls sideways */
        const measure = () =>
          side.evaluate((pane) => {
            const sheet = pane.querySelector('.doc-page')!;
            const p = sheet.querySelector('.compmd-page p')!;
            const range = document.createRange();
            range.selectNodeContents(p);
            return {
              width: Math.round(sheet.getBoundingClientRect().width),
              lines: new Set([...range.getClientRects()].map((r) => Math.round(r.top))).size,
              height: Math.round(p.getBoundingClientRect().height),
              sideways: pane.scrollWidth > pane.clientWidth + 1,
            };
          });
        const wide = await measure();
        expect(wide.width, layout).toBe(980);
        expect(wide.lines, layout).toBeGreaterThan(2);
        expect(wide.sideways, layout).toBe(false);
        for (const width of layout === 'Split' ? [1600, 1100, 700] : [1100, 700]) {
          await page.setViewportSize({ width, height: 900 });
          await expect.poll(async () => (await measure()).sideways, `${layout} at ${width} px`).toBe(true);
          const at = await measure();
          expect(at.width, `${layout} at ${width} px`).toBe(wide.width);
          expect(at.lines, `${layout} at ${width} px`).toBe(wide.lines);
          expect(at.height, `${layout} at ${width} px`).toBe(wide.height);
        }
        // Scrolled sideways, the page's right edge comes into view inside the side
        await side.evaluate((pane) => (pane.scrollLeft = pane.scrollWidth));
        const [pane, sheet] = [(await side.boundingBox())!, (await side.locator('.doc-page').boundingBox())!];
        expect(sheet.x + sheet.width).toBeLessThanOrEqual(pane.x + pane.width + 1);
      }
    },
  );

  // ATM-651 (Hakan): a comment on rendered Markdown shows beside the page, "like a callout from the line, like MS Word":
  // each chain in a balloon in a margin right of the page, level with its text, a line from the text to it; the page
  // whole (cut under each block, it drew its footnotes in every piece). Open and resolved ones, in Split and Unified; a
  // new one written there, and shown there once sent
  test(
    'Rendered: each chain in a balloon in the margin, beside its text, a callout to it; the page whole; a new comment there too',
    WEBKIT_TOO,
    async ({ page, tasksServer }) => {
      const chain = (id: string, lines: [number, number], body: string, resolved: boolean | null = false) => ({
        id,
        anchor: { round: 3, path: 'docs/plan.md', side: 'new', lines, quote: null },
        comments: [{ ...comment(`c-${id}`, body, resolved) }],
        placed: lines,
        drifted: null,
      });
      const chains = [chain('t5', [5, 5], 'Why this ending?'), chain('t6', [3, 3], 'The first step is fine.', true)];
      await openReviews(page, tasksServer);
      tasksServer.setReview(
        'CR-2',
        reviewPage({ chains, view: { round: 3, against: null, files: [file('docs/plan.md', PATCH_D)] } }),
      );
      await page.goto(reviewPath(tasksServer, '/CR-2?file=docs/plan.md'));
      const view = diffOf(page, 'docs/plan.md');
      await expect(view.locator('.diff-line').first()).toBeVisible();
      await page.getByRole('button', { name: 'Rendered' }).click();
      const newSide = view.locator('.diff-pane.diff-new');
      const pageBox = newSide.locator('.doc-page');
      /** The balloon right of the page, level with its paragraph (its top within a line of the text's) or below the
       * balloon above it, and its callout drawn */
      const beside = async (id: string, text: string, below = 0) => {
        const balloon = newSide.locator(`.doc-balloon[data-balloon="${id}"]`);
        await expect(balloon.locator(id === 'new' ? '.diff-composer' : `[data-chain="${id}"]`)).toBeVisible();
        await expect
          .poll(async () => {
            const [para, at, sheet] = [
              (await newSide.locator('.compmd-page p', { hasText: text }).boundingBox())!,
              (await balloon.boundingBox())!,
              (await pageBox.boundingBox())!,
            ];
            const level = Math.abs(at.y - (para.y + para.height / 2 - 16)) < 4;
            return { right: at.x >= sheet.x + sheet.width, placed: level || at.y >= below };
          })
          .toEqual({ right: true, placed: true });
        return (await balloon.boundingBox())!;
      };
      for (const layout of ['Split', 'Unified'] as const) {
        await pickLayout(page, layout);
        const first = await beside('t6', 'First step.');
        await beside('t5', 'New ending.', first.y + first.height);
        // A callout per chain, from its text to its balloon
        await expect(newSide.locator('.doc-callouts polyline')).toHaveCount(2);
        // The resolved one folded, as in the source view; nothing after the document
        await expect(newSide.locator('[data-chain="t6"]')).toHaveAttribute('data-resolved', '');
        await expect(view.locator('.diff-elsewhere [data-chain]')).toHaveCount(0);
        // The page whole: one part, the paragraphs as close as without comments
        await expect(newSide.locator('.doc-part')).toHaveCount(1);
        const [step, ending] = [
          (await newSide.locator('.compmd-page p', { hasText: 'First step.' }).boundingBox())!,
          (await newSide.locator('.compmd-page p', { hasText: 'New ending.' }).boundingBox())!,
        ];
        expect(ending.y - (step.y + step.height)).toBeLessThan(60);
      }
      // A new comment: written in a balloon beside its text, and shown there once the page has it
      await pickLayout(page, 'Split');
      const plus = newSide.locator('.doc-gutter-lines [data-line="3"]');
      await plus.hover();
      await newSide.getByRole('button', { name: 'Comment on line 3' }).click();
      await beside('new', 'First step.');
      const composer = newSide.locator('.doc-balloon[data-balloon="new"] .diff-composer');
      await expect(composer).toBeVisible();
      await composer.getByRole('textbox').fill('Say why.');
      tasksServer.setReview(
        'CR-2',
        reviewPage({
          chains: [...chains, chain('t7', [3, 3], 'Say why.')],
          view: { round: 3, against: null, files: [file('docs/plan.md', PATCH_D)] },
        }),
      );
      await composer.getByRole('button', { name: 'Comment' }).click();
      await expect.poll(() => tasksServer.reviewChanges.at(-1)?.path).toBe('/CR-2/comments');
      // Beside the same text as the resolved one there, under its balloon; the balloons never overlap
      const resolved = (await newSide.locator('.doc-balloon[data-balloon="t6"]').boundingBox())!;
      await beside('t7', 'First step.', resolved.y + resolved.height);
      const boxes = await newSide
        .locator('.doc-balloon')
        .evaluateAll((els) => els.map((e) => e.getBoundingClientRect()).sort((a, b) => a.top - b.top));
      for (let i = 1; i < boxes.length; i++) expect(boxes[i].top).toBeGreaterThanOrEqual(boxes[i - 1].bottom);
      // The lines' numbers and marks beside their text (both read together: the pane may have scrolled). The pointer
      // off the balloons: one under it selects its chain, whose lines are then marked as the chain's, not as changed
      await page.mouse.move(0, 0);
      const endingText = newSide.locator('.compmd-page p', { hasText: 'New ending.' });
      await expect
        .poll(async () => {
          const number = (await newSide.locator('.doc-gutter-lines [data-line="5"]').boundingBox())!;
          const text = (await endingText.boundingBox())!;
          return Math.abs(number.y + number.height / 2 - (text.y + text.height / 2));
        })
        .toBeLessThan(4);
      const ending = (await endingText.boundingBox())!;
      // Its change mark on its text (the glyphs' box, inside the paragraph's line), not where the text was
      await expect
        .poll(() =>
          newSide
            .locator('.diff-block-mark.diff-added')
            .evaluateAll(
              (marks, top) => marks.some((m) => Math.abs(m.getBoundingClientRect().top - top) < 8),
              ending.y,
            ),
        )
        .toBe(true);
    },
  );

  // ATM-866: reviewing a document, an agent's reply arriving moved the page and could lose what was being written
  test(
    'Rendered: an agent’s reply arriving keeps the scroll, a comment being written and a reply being written',
    WEBKIT_TOO,
    async ({ page, tasksServer }) => {
      const chain = (id: string, lines: [number, number], body: string) => ({
        id,
        anchor: { round: 3, path: 'docs/plan.md', side: 'new', lines, quote: null },
        comments: [{ ...comment(`c-${id}`, body) }],
        placed: lines,
        drifted: null,
      });
      const chains = [chain('t5', [5, 5], 'Why this ending?')];
      const view_ = { round: 3, against: null, files: [file('docs/plan.md', PATCH_D)] };
      await openReviews(page, tasksServer);
      tasksServer.setReview('CR-2', reviewPage({ chains, view: view_ }));
      await page.goto(reviewPath(tasksServer, '/CR-2?file=docs/plan.md'));
      const view = diffOf(page, 'docs/plan.md');
      await expect(view.locator('.diff-line').first()).toBeVisible();
      await page.getByRole('button', { name: 'Rendered' }).click();
      const newSide = view.locator('.diff-pane.diff-new');
      // The chain's mark on the page; the chain itself in the threads (ATM-1137)
      await expect(newSide.locator('.thread-mark[data-chain="t5"]')).toBeVisible();
      const thread = page.locator('#review-threads [data-chain="t5"]');
      // A reply half written on the chain, and a new comment half written on line 3, its cursor inside it
      await thread.getByRole('button', { name: 'Reply' }).click();
      const reply = thread.getByLabel('Reply to Ana');
      await reply.fill('Half a reply');
      await newSide.locator('.doc-gutter-lines [data-line="3"]').hover();
      await newSide.getByRole('button', { name: 'Comment on line 3' }).click();
      const box = newSide.locator('.doc-balloon[data-balloon="new"] .diff-composer textarea');
      await box.fill('Half a comment');
      await box.press('ArrowLeft');
      const caret = 'Half a comment'.length - 1;
      const ending = newSide.locator('.compmd-page p', { hasText: 'New ending.' });
      const before = (await ending.boundingBox())!.y;
      // The agent replies on the chain (the page as atm then serves it, asked again)
      const replied = chain('t5', [5, 5], 'Why this ending?');
      replied.comments.push({ ...comment('c-t5-2', 'It closes the plan.'), author: 'claude:b' });
      tasksServer.setReview(
        'CR-2',
        reviewPage({
          review: { ...header(2), updated: '2026-11-19T12:00:00Z' },
          chains: [replied],
          view: view_,
        }),
      );
      await page.evaluate(() => window.dispatchEvent(new Event('focus')));
      // Held behind the toast (ATM-1140) until the reader's Show, which keeps the place and both boxes
      await expect(heldSay(page)).toHaveAccessibleName(/1 new reply/);
      await expect(thread).not.toContainText('It closes the plan.');
      await showUpdates(page);
      // Show took the focus; the reader goes back to their comment, its cursor where they left it
      await box.focus();
      await expect(thread).toContainText('It closes the plan.');
      // Nothing moved under the reader (the tabs' "new" badges take no room); both boxes kept their text, the comment
      // its focus and cursor
      expect(Math.abs((await ending.boundingBox())!.y - before)).toBeLessThan(2);
      await expect(reply).toHaveValue('Half a reply');
      await expect(box).toHaveValue('Half a comment');
      await expect(box).toBeFocused();
      expect(await box.evaluate((el: HTMLTextAreaElement) => [el.selectionStart, el.selectionEnd])).toEqual([
        caret,
        caret,
      ]);
      // Then a new round from the agent: offered, and still nothing moves
      const withRound = reviewPage({
        review: { ...header(2), updated: '2026-11-19T12:05:00Z' },
        chains: [replied],
        view: view_,
      });
      tasksServer.setReview('CR-2', {
        ...withRound,
        rounds: [1, 2, 3, 4].map((number) => ({
          number,
          kind: { kind: 'range', base: 'base1', head: `head${number}` },
          files: [],
          by: 'claude:a',
          at: '',
        })),
      });
      await page.evaluate(() => window.dispatchEvent(new Event('focus')));
      await expect(page.locator('#review-new-round')).toHaveText('Round 4 new');
      expect(Math.abs((await ending.boundingBox())!.y - before)).toBeLessThan(2);
      await expect(box).toHaveValue('Half a comment');
      // The offer is whole and can be pressed: the element under its middle is itself
      expect(
        await page.locator('#review-new-round').evaluate((el) => {
          const r = el.getBoundingClientRect();
          return el.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2));
        }),
      ).toBe(true);
    },
  );

  // ATM-979 (Hakan, CR-443 c1; ATM-IN-43: "flickers", "looses draft comments … when there is an update"): ATM-866's case
  // with the update atm really sends. The address names no round, so the next ask gets the latest: round 4's page, held
  // behind the toast (ATM-1140)
  test('a new round arriving while round 3 is read keeps round 3: the comment being written, the place and the file stay, round 4 offered', async ({
    page,
    tasksServer,
  }) => {
    const view3 = { round: 3, against: null, files: [file('docs/plan.md', PATCH_D)] };
    const round = (number: number) => ({
      number,
      kind: { kind: 'range', base: 'base1', head: `head${number}` },
      files: [],
      by: 'claude:a',
      at: '',
    });
    await openReviews(page, tasksServer);
    tasksServer.setReview('CR-2', reviewPage({ chains: [], view: view3 }));
    await page.goto(reviewPath(tasksServer, '/CR-2?file=docs/plan.md'));
    const view = diffOf(page, 'docs/plan.md');
    await expect(view.locator('.diff-line').first()).toBeVisible();
    await page.getByRole('button', { name: 'Rendered' }).click();
    const newSide = view.locator('.diff-pane.diff-new');
    // A comment half written on line 3
    await newSide.locator('.doc-gutter-lines [data-line="3"]').hover();
    await newSide.getByRole('button', { name: 'Comment on line 3' }).click();
    const box = newSide.locator('.doc-balloon[data-balloon="new"] .diff-composer textarea');
    await box.fill('Half a comment');
    const ending = newSide.locator('.compmd-page p', { hasText: 'New ending.' });
    const before = (await ending.boundingBox())!.y;
    // The page drawn now, marked: drawn again, the mark is gone
    await newSide.locator('.compmd-page').evaluate((el) => el.setAttribute('data-seen', ''));
    // The agent adds round 4, another file changed; atm answers round 4 to an ask naming no round, round 3 to one
    // naming it
    const rounds = [1, 2, 3, 4].map(round);
    const updated = { ...header(2), updated: '2026-11-19T12:05:00Z' };
    tasksServer
      .setReview(
        'CR-2',
        reviewPage({
          review: updated,
          rounds,
          chains: [],
          view: { round: 4, against: null, files: [file('docs/plan.md', PATCH_D), file('src/a.rs', PATCH_A)] },
        }),
      )
      .setReviewRound('CR-2', 3, reviewPage({ review: updated, rounds, chains: [], view: view3 }));
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect(page.locator('#review-new-round')).toHaveText('Round 4 new');
    // Still round 3, as it was: the comment, the place, the page not drawn again
    await expect(page.locator('#review-round')).toHaveText('Round 3');
    await expect(box).toHaveValue('Half a comment');
    await expect(box).toBeFocused();
    expect(Math.abs((await ending.boundingBox())!.y - before)).toBeLessThan(2);
    await expect(newSide.locator('.compmd-page[data-seen]')).toHaveCount(1);
    await expect(card(page, 'src/a.rs')).toHaveCount(0);
  });

  // ATM-692 (Hakan): the numbers in the margin are subtle gray, a changed line's only a little darker (it was bold blue);
  // a row of several lines (a paragraph's two short lines on one visual line) shows its first, not a range
  test('Rendered: line numbers subtle gray, a changed one a little darker; a row of several lines shows its first', async ({
    page,
    tasksServer,
  }) => {
    const text = (ending: string) => `# Plan\n\nFirst half\nsecond half.\n\n${ending}\n`;
    const patch =
      'diff --git a/docs/short.md b/docs/short.md\n--- a/docs/short.md\n+++ b/docs/short.md\n' +
      '@@ -6 +6 @@\n-Old ending.\n+New ending.\n';
    await openReviews(page, tasksServer);
    tasksServer
      .setRevisionDocument('base1', projectDocument('docs/short.md', text('Old ending.')))
      .setRevisionDocument('head3', projectDocument('docs/short.md', text('New ending.')));
    tasksServer.setReview(
      'CR-2',
      reviewPage({ view: { round: 3, against: null, files: [{ ...file('docs/short.md', patch), after: 'head3' }] } }),
    );
    await page.goto(reviewPath(tasksServer, '/CR-2?file=docs/short.md'));
    const view = diffOf(page, 'docs/short.md');
    await expect(view.locator('.diff-line').first()).toBeVisible();
    await page.getByRole('button', { name: 'Rendered' }).click();
    const newSide = view.locator('.diff-pane.diff-new');
    const changed = newSide.locator('.doc-gutter-lines [data-line="6"]');
    await expect(changed).toHaveClass(/marked/);
    const look = (row: typeof changed) =>
      row.evaluate((el) => {
        const s = getComputedStyle(el);
        const accent = getComputedStyle(el.closest('.doc-page')!).getPropertyValue('--accent');
        const probe = document.createElement('span');
        probe.style.color = accent;
        el.append(probe);
        const accentColor = getComputedStyle(probe).color;
        probe.remove();
        return { color: s.color, weight: s.fontWeight, accent: accentColor };
      });
    const mark = await look(changed);
    const plain = await look(newSide.locator('.doc-gutter-lines [data-line="3"]'));
    // Not the accent, not bold; a little darker than another line's, which is gray too
    expect(mark.color).not.toBe(mark.accent);
    expect(mark.weight).toBe('400');
    expect(plain.color).not.toBe(mark.color);
    expect(plain.color).not.toBe(plain.accent);
    // The paragraph's two lines, on one visual line: its row says 3, not 3–4
    const row = newSide.locator('.doc-gutter-lines [data-line="3"]');
    await expect(row).toHaveText('3');
    // The + still says both lines
    await row.hover();
    await expect(newSide.getByRole('button', { name: 'Comment on line 3–4' })).toBeVisible();
  });

  // ATM-690 (Hakan, CR-58's design in the app): a darker line at every blank line and new block of an added Markdown
  // file, Wrap on. Each wrapped row was at least a line tall, so it overlapped the next where that one's text began less
  // than a line below, and the two tints doubled there. The rows now meet exactly, and a run of lines is one tint
  test(
    'an added document, wrapped or not: one tint for its lines, and its rows meet exactly',
    WEBKIT_TOO,
    async ({ page, tasksServer }) => {
      const para = (n: number) =>
        `Paragraph ${n} says what a task's status, claim and reviews do together. ${'At some length. '.repeat(12)}\n` +
        `It takes two source lines, each long enough to wrap. ${'Still more of it. '.repeat(10)}`;
      const text =
        [
          '# The machine',
          '',
          para(1),
          '',
          '- **One:** a list item',
          '  over two lines.',
          '',
          '## 2. Parts',
          '',
          para(2),
        ].join('\n') + '\n';
      const lines = text.trimEnd().split('\n');
      const patch =
        'diff --git a/docs/m.md b/docs/m.md\nnew file mode 100644\n--- /dev/null\n+++ b/docs/m.md\n' +
        `@@ -0,0 +1,${lines.length} @@\n${lines.map((l) => `+${l}`).join('\n')}\n`;
      tasksServer.setRevisionDocument(
        'head3',
        projectDocument('docs/m.md', text, { kind: 'markdown', line_offset: 1 }),
      );
      await openReviews(page, tasksServer);
      tasksServer.setReview(
        'CR-2',
        reviewPage({ view: { round: 3, against: null, files: [file('docs/m.md', patch, 'added', null)] } }),
      );
      await page.goto(reviewPath(tasksServer, '/CR-2'));
      await pickLayout(page, 'Unified');
      const diff = diffOf(page, 'docs/m.md');
      await expect(diff.locator('[data-compmd="ready"]').first()).toBeAttached();
      /** How far the rows are from meeting (the most any row's top is off the one before it's bottom), and the tints */
      const fit = () =>
        diff.evaluate((d) => {
          const rows = [...d.querySelectorAll('.diff-line')].map((r) => r.getBoundingClientRect());
          let off = 0;
          for (let i = 1; i < rows.length; i++) off = Math.max(off, Math.abs(rows[i].top - rows[i - 1].bottom));
          return { off, tints: d.querySelectorAll('.diff-tint').length, tall: rows[2]?.height ?? 0 };
        });
      for (const wrapped of [true, false]) {
        await setWrap(page, wrapped);
        // Wrapped: once the rows are placed from the text (a paragraph's line is then more than one line tall)
        await expect
          .poll(async () => {
            const f = await fit();
            return wrapped && f.tall < 30 ? 'unplaced' : f;
          })
          .toEqual({ off: 0, tints: 1, tall: expect.any(Number) });
      }
    },
  );

  test('Rendered (ATM-592): a document of several pages grows its page; its last paragraph is there, numbered beside it', async ({
    page,
    tasksServer,
  }) => {
    // 120 paragraphs (240 lines), the last one changed
    const paragraphs = (last: string) =>
      Array.from({ length: 120 }, (_, i) => (i === 119 ? last : `Paragraph ${i + 1} of a long plan.`)).join('\n\n') +
      '\n';
    const before = paragraphs('The old ending.');
    const after = paragraphs('The new ending.');
    const patch =
      'diff --git a/docs/long.md b/docs/long.md\n--- a/docs/long.md\n+++ b/docs/long.md\n' +
      '@@ -237,3 +237,3 @@\n Paragraph 119 of a long plan.\n \n-The old ending.\n+The new ending.\n';
    await openReviews(page, tasksServer);
    tasksServer
      .setRevisionDocument('base1', projectDocument('docs/long.md', before))
      .setRevisionDocument('head3', projectDocument('docs/long.md', after));
    tasksServer.setReview(
      'CR-2',
      reviewPage({
        view: { round: 3, against: null, files: [{ ...file('docs/long.md', patch), after: 'head3' }] },
      }),
    );
    await page.goto(reviewPath(tasksServer, '/CR-2?file=docs/long.md'));
    const view = diffOf(page, 'docs/long.md');
    await expect(view.locator('.diff-line').first()).toBeVisible();
    await page.getByRole('button', { name: 'Rendered' }).click();
    const newSide = view.locator('.diff-pane.diff-new');
    const ending = newSide.locator('.compmd-page p', { hasText: 'The new ending.' });
    // Folded (ATM-591): the change and what is near it, the rest behind one fold; opened, the whole document
    await expect(ending).toBeVisible();
    await expect(newSide.locator('.compmd-page p', { hasText: 'Paragraph 1 of' })).toHaveCount(0);
    await newSide.getByRole('button', { name: /^Show \d+ unchanged lines$/ }).click();
    await expect(newSide.locator('.compmd-page p', { hasText: 'Paragraph 1 of' })).toBeVisible();
    await ending.scrollIntoViewIfNeeded();
    await expect(ending).toBeVisible();
    // Inside its page, which is as tall as its document (more than one letter page)
    const sheet = (await newSide.locator('.doc-page').boundingBox())!;
    const text = (await ending.boundingBox())!;
    expect(text.y + text.height).toBeLessThanOrEqual(sheet.y + sheet.height);
    expect(sheet.height).toBeGreaterThan((sheet.width * 11) / 8.5 + 100);
    // Its line number beside it, marked as changed
    const number = newSide.locator('.doc-gutter-lines [data-line="239"]');
    await expect(number).toHaveClass(/marked/);
    const numberBox = (await number.boundingBox())!;
    expect(Math.abs(numberBox.y - text.y)).toBeLessThan(text.height);
    // ATM-645: in Unified, as wide as the document viewer's page (its style's, GitHub's 980 px by default since
    // ATM-706; ATM-983: whatever room the desk has), its margin the viewer's: one component
    await pickLayout(page, 'Unified');
    const one = view.locator('.diff-pane.diff-new');
    const widths = await one.evaluate((desk) => {
      const page = desk.querySelector<HTMLElement>('.doc-page')!;
      const style = getComputedStyle(desk);
      const room = desk.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
      return {
        page: Math.round(page.getBoundingClientRect().width),
        room: Math.round(room),
        max: getComputedStyle(page).maxWidth,
      };
    });
    expect(widths.max).toBe('980px');
    expect(widths.page).toBe(980);
  });

  // ATM-627 (Hakan, the app): writing a comment on the rendered view, the document was drawn over the comment box
  for (const unified of [false, true])
    test(`Rendered${unified ? ', unified' : ''}: text selected opens its comment box, on top and near it`, async ({
      page,
      tasksServer,
    }) => {
      const paragraphs = (last: string) =>
        Array.from({ length: 120 }, (_, i) => (i === 119 ? last : `Paragraph ${i + 1} of a long plan.`)).join('\n\n') +
        '\n';
      const patch =
        'diff --git a/docs/long.md b/docs/long.md\n--- a/docs/long.md\n+++ b/docs/long.md\n' +
        '@@ -237,3 +237,3 @@\n Paragraph 119 of a long plan.\n \n-The old ending.\n+The new ending.\n';
      await openReviews(page, tasksServer);
      tasksServer
        .setRevisionDocument('base1', projectDocument('docs/long.md', paragraphs('The old ending.')))
        .setRevisionDocument('head3', projectDocument('docs/long.md', paragraphs('The new ending.')));
      tasksServer.setReview(
        'CR-2',
        reviewPage({
          view: { round: 3, against: null, files: [{ ...file('docs/long.md', patch), after: 'head3' }] },
        }),
      );
      await page.goto(reviewPath(tasksServer, '/CR-2?file=docs/long.md'));
      const view = diffOf(page, 'docs/long.md');
      await expect(view.locator('.diff-line').first()).toBeVisible();
      if (unified) await pickLayout(page, 'Unified');
      await page.getByRole('button', { name: 'Rendered' }).click();
      const newSide = view.locator('.diff-pane.diff-new');
      // The whole document, so the text picked is far from its end
      await newSide.getByRole('button', { name: /^Show \d+ unchanged lines$/ }).click();
      const picked = newSide.locator('.compmd-page p', { hasText: /^Paragraph 3 of/ });
      await picked.scrollIntoViewIfNeeded();
      // Its text selected, as a drag over it selects it
      await picked.evaluate((p) => {
        const range = document.createRange();
        range.selectNodeContents(p);
        window.getSelection()!.removeAllRanges();
        window.getSelection()!.addRange(range);
        p.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }));
      });
      const box = page.getByRole('textbox', { name: /^Comment on/ });
      await expect(box).toBeFocused();
      await expect(box).toBeInViewport();
      // The box is what is drawn at its center, not the document
      const composer = view.locator('.diff-composer');
      const center = (await composer.boundingBox())!;
      const top = await page.evaluate(
        ([x, y]) => document.elementFromPoint(x, y)?.closest('.diff-composer') !== null,
        [center.x + center.width / 2, center.y + center.height / 2],
      );
      expect(top).toBe(true);
      // Beside the text it comments on, in the margin right of the page (ATM-651), not at the end of the document
      const text = (await picked.boundingBox())!;
      const sheet = (await view.locator(`.diff-pane.diff-new .doc-page`).boundingBox())!;
      expect(center.x).toBeGreaterThanOrEqual(sheet.x + sheet.width);
      expect(Math.abs(center.y - (text.y + text.height / 2 - 16))).toBeLessThan(40);
    });

  // ATM-650 (Hakan): the rendered view takes comments as the source view does: the + of the line under the pointer
  test('Rendered: the + of a block under the pointer, clicked, opens the comment box under it, on its lines', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    tasksServer.setReview(
      'CR-2',
      reviewPage({ view: { round: 3, against: null, files: [file('docs/plan.md', PATCH_D)] } }),
    );
    await page.goto(reviewPath(tasksServer, '/CR-2?file=docs/plan.md'));
    const view = diffOf(page, 'docs/plan.md');
    await expect(view.locator('.diff-line').first()).toBeVisible();
    // The diffs the window's width but the files' (ATM-1136): the page's first block whole in its side
    await page.locator('#review-threads-toggle').click();
    await expect(page.locator('#review-threads')).toBeHidden();
    await page.getByRole('button', { name: 'Rendered' }).click();
    const newSide = view.locator('.diff-pane.diff-new');
    await newSide.getByRole('button', { name: 'Show 2 unchanged lines' }).click();
    // The whole page drawn again before the heading is measured (ATM-781: a slow run pointed where it had been)
    await drawn(newSide);
    // No + until the pointer is over a block; then the + of that block's line, beside its number
    await expect(newSide.locator('.diff-plus')).toHaveCount(0);
    const heading = newSide.locator('.compmd-page h1');
    const text = (await heading.boundingBox())!;
    await page.mouse.move(text.x + 20, text.y + text.height / 2);
    const plus = newSide.getByRole('button', { name: 'Comment on line 1' });
    await expect(plus).toBeVisible();
    await expect(newSide.locator('.diff-plus')).toHaveCount(1);
    const number = (await newSide.locator('.doc-gutter-lines [data-line="1"]').boundingBox())!;
    const plusBox = (await plus.boundingBox())!;
    expect(plusBox.x).toBeGreaterThanOrEqual(number.x + number.width);
    expect(plusBox.x + plusBox.width).toBeLessThanOrEqual(text.x);
    expect(Math.abs(plusBox.y + plusBox.height / 2 - (number.y + number.height / 2))).toBeLessThan(2);
    // A blank line between blocks has no +
    const blank = (await newSide.locator('.doc-gutter-lines [data-line="2"]').boundingBox())!;
    await page.mouse.move(text.x + 20, blank.y + blank.height / 2);
    await expect(newSide.locator('.diff-plus')).toHaveCount(0);
    // Clicked: the box, on line 1, right under the heading; the + stays while the comment is written
    await page.mouse.move(text.x + 20, text.y + text.height / 2);
    await plus.click();
    const composer = view.locator('.diff-composer');
    await expect(composer).toContainText('Line 1');
    await expect(page.getByRole('textbox', { name: 'Comment on line 1' })).toBeFocused();
    // Beside the heading, in the margin right of the page (ATM-651), level with it
    const box = (await composer.boundingBox())!;
    const sheet = (await newSide.locator('.doc-page').boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(sheet.x + sheet.width);
    // Level with line 1's number, which is on the heading's text (its box has padding and a rule in a style, ATM-706)
    expect(Math.abs(box.y - (number.y + number.height / 2 - 16))).toBeLessThan(4);
    await page.mouse.move(0, 0);
    await expect(newSide.locator('.diff-plus.held')).toHaveCount(1);
    await expect(newSide.locator('.diff-block-mark.diff-picked')).not.toHaveCount(0);
    // Its number, pressed, picks it too
    await composer.getByRole('button', { name: 'Cancel' }).click();
    await expect(composer).toHaveCount(0);
    await newSide.locator('.doc-gutter-lines [data-line="3"]').click();
    await expect(view.locator('.diff-composer')).toContainText('Line 3');
  });

  test('Rendered: the + dragged over two blocks picks their lines; the comment is sent on them and shows in the source view', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    tasksServer.setReview(
      'CR-2',
      reviewPage({ view: { round: 3, against: null, files: [file('docs/plan.md', PATCH_D)] } }),
    );
    await page.goto(reviewPath(tasksServer, '/CR-2?file=docs/plan.md'));
    const view = diffOf(page, 'docs/plan.md');
    await expect(view.locator('.diff-line').first()).toBeVisible();
    await page.getByRole('button', { name: 'Rendered' }).click();
    const newSide = view.locator('.diff-pane.diff-new');
    // Pressed where it shows, as a person does: the fold is as wide as the page (ATM-983), wider than a side of the
    // split, and Playwright's click() would first scroll the side sideways to show its middle, the + then out of view
    const fold = (await newSide.getByRole('button', { name: 'Show 2 unchanged lines' }).boundingBox())!;
    const shown = (await newSide.boundingBox())!;
    await page.mouse.click(Math.max(fold.x, shown.x) + 40, fold.y + fold.height / 2);
    // The whole page drawn again before its blocks are measured (ATM-781)
    await drawn(newSide);
    const first = (await newSide.locator('.compmd-page p', { hasText: 'First step.' }).boundingBox())!;
    const last = (await newSide.locator('.compmd-page p', { hasText: 'New ending.' }).boundingBox())!;
    await page.mouse.move(first.x + 10, first.y + first.height / 2);
    const plus = (await newSide.getByRole('button', { name: 'Comment on line 3' }).boundingBox())!;
    await page.mouse.move(plus.x + plus.width / 2, plus.y + plus.height / 2);
    await page.mouse.down();
    await page.mouse.move(plus.x + plus.width / 2, last.y + last.height / 2, { steps: 4 });
    await page.mouse.up();
    const composer = view.locator('.diff-composer');
    await expect(composer).toContainText('Lines 3–5');
    // The two blocks keep their + (the blank line between them draws nothing)
    await expect(newSide.locator('.diff-plus.held')).toHaveCount(2);
    await composer.getByRole('textbox').fill('Both steps.');
    await composer.getByRole('button', { name: 'Comment' }).click();
    await expect.poll(() => tasksServer.reviewChanges.length).toBe(1);
    expect(tasksServer.reviewChanges[0]).toMatchObject({
      method: 'POST',
      path: '/CR-2/comments',
      body: {
        path: 'docs/plan.md',
        lines: [3, 5],
        side: 'new',
        quote: 'First step.\n\nNew ending.',
        round: 3,
        body: 'Both steps.',
      },
    });
    // The page shows it again: in the source view, under the same lines
    tasksServer.setReview(
      'CR-2',
      reviewPage({
        view: { round: 3, against: null, files: [file('docs/plan.md', PATCH_D)] },
        chains: [
          {
            id: 'tr',
            anchor: { round: 3, path: 'docs/plan.md', side: 'new', lines: [3, 5], quote: 'First step.' },
            comments: [comment('cr', 'Both steps.')],
            placed: [3, 5],
            drifted: null,
          },
        ],
      }),
    );
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await page.getByRole('button', { name: 'Source' }).click();
    const chain = view.locator('[data-chain="tr"]');
    await expect(chain).toBeVisible();
    const lineFive = (await view.locator('.diff-new [data-row]').last().boundingBox())!;
    expect((await chain.boundingBox())!.y).toBeGreaterThanOrEqual(lineFive.y + lineFive.height - 1);
  });

  // ATM-591: the rendered view folds as the source view does: whole blocks near the change, the rest folded
  test('Rendered folds: the blocks near a change, with their own line numbers; the rest folded, each fold opened by a click', async ({
    page,
    tasksServer,
  }) => {
    // 40 paragraphs, each on its line with a blank line after: paragraph k on line 2k-1; paragraph 20 (line 39) changed
    const doc = (twenty: string) =>
      Array.from({ length: 40 }, (_, i) => (i === 19 ? twenty : `Paragraph ${i + 1}.`)).join('\n\n') + '\n';
    const patch =
      'diff --git a/docs/mid.md b/docs/mid.md\n--- a/docs/mid.md\n+++ b/docs/mid.md\n' +
      '@@ -36,7 +36,7 @@\n \n Paragraph 19.\n \n-The old twentieth.\n+The new twentieth.\n \n Paragraph 21.\n \n';
    await openReviews(page, tasksServer);
    tasksServer
      .setRevisionDocument('base1', projectDocument('docs/mid.md', doc('The old twentieth.')))
      .setRevisionDocument('head3', projectDocument('docs/mid.md', doc('The new twentieth.')));
    tasksServer.setReview(
      'CR-2',
      reviewPage({ view: { round: 3, against: null, files: [file('docs/mid.md', patch)] } }),
    );
    await page.goto(reviewPath(tasksServer, '/CR-2?file=docs/mid.md'));
    const view = diffOf(page, 'docs/mid.md');
    await expect(view.locator('.diff-line').first()).toBeVisible();
    await page.getByRole('button', { name: 'Rendered' }).click();
    const newSide = view.locator('.diff-pane.diff-new');
    const paragraphs = newSide.locator('.compmd-page p');
    // The change and the blocks within three lines of it, whole: paragraphs 19 (line 37), 20 (39) and 21 (41)
    await expect(paragraphs).toHaveText(['Paragraph 19.', 'The new twentieth.', 'Paragraph 21.']);
    // Their line numbers are the source's
    await expect(newSide.locator('.doc-gutter-lines [data-line="39"]')).toHaveClass(/marked/);
    await expect(newSide.locator('.doc-gutter-lines [data-line="37"]')).toBeVisible();
    await expect(newSide.locator('.doc-gutter-lines [data-line="1"]')).toHaveCount(0);
    // A fold before and one after, each saying how many lines it holds
    const folds = newSide.locator('.doc-fold');
    // (the document's 79 lines: lines 1–36 before, 43–79 after)
    await expect(folds).toHaveText(['Show 36 unchanged lines', 'Show 37 unchanged lines']);
    // Opened, the fold's blocks join the change's, numbered from line 1
    await folds.first().click();
    await expect(paragraphs.first()).toHaveText('Paragraph 1.');
    await expect(paragraphs).toHaveCount(21);
    await expect(newSide.locator('.doc-gutter-lines [data-line="1"]')).toBeVisible();
    await expect(newSide.locator('.doc-fold')).toHaveText(['Show 37 unchanged lines']);
    // The other side folds the same way, on its own
    await expect(view.locator('.diff-pane.diff-old .doc-fold')).toHaveCount(2);
  });

  test('the + on a line, dragged over three lines, opens the comment under them; sent as the user with the page’s token', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    // The new side's runs: the chain on line 3 cuts the first hunk after it
    const newSide = diffOf(page, 'src/a.rs').locator('.diff-new');
    const lineBox = async (n: number) =>
      (await newSide
        .getByRole('button', { name: `Line ${n}`, exact: true })
        .first()
        .boundingBox())!;
    const two = await lineBox(2);
    // The pointer over line 2 shows its +
    await page.mouse.move(two.x + two.width + 40, two.y + two.height / 2);
    const plus = newSide.getByRole('button', { name: 'Comment on line 2' });
    await expect(plus).toBeVisible();
    const box = (await plus.boundingBox())!;
    const four = await lineBox(4);
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width / 2, four.y + four.height / 2, { steps: 4 });
    await page.mouse.up();
    const composer = page.locator('.diff-composer');
    await expect(composer).toContainText('Lines 2–4');
    // Each line picked keeps its + while the comment is written
    await expect(newSide.locator('.diff-plus.held')).toHaveCount(3);
    await composer.getByRole('textbox').fill('Three lines, one thought.');
    await composer.getByRole('button', { name: 'Comment' }).click();
    await expect.poll(() => tasksServer.reviewChanges.length).toBe(1);
    expect(tasksServer.reviewChanges[0]).toEqual({
      method: 'POST',
      path: '/CR-2/comments',
      body: {
        path: 'src/a.rs',
        lines: [2, 4],
        side: 'new',
        quote: 'line 2\nLINE 3\nline 4',
        round: 3,
        body: 'Three lines, one thought.',
      },
      session: E2E_SESSION,
    });
    // And the page asks for the review again, to show it
    await expect.poll(() => tasksServer.reviewRequests.filter((r) => r === 'CR-2').length).toBeGreaterThan(1);
  });

  test('a comment on a line inside another comment’s lines is sent, and both show, each on its own', async ({
    page,
    tasksServer,
  }) => {
    const wide = {
      id: 'tw',
      anchor: { round: 3, path: 'src/a.rs', side: 'new', lines: [2, 4], quote: null },
      comments: [comment('cw', 'Three lines here.')],
      placed: [2, 4],
      drifted: null,
    };
    await openReviews(page, tasksServer);
    tasksServer.setReview('CR-2', reviewPage({ chains: [wide] }));
    await page.goto(reviewPath(tasksServer, '/CR-2?file=src/a.rs'));
    const view = diffOf(page, 'src/a.rs');
    await expect(view.locator('[data-chain="tw"]')).toBeVisible();
    await view.locator('.diff-new').getByRole('button', { name: 'Line 3', exact: true }).first().click();
    await page.locator('.diff-composer textarea').fill('Just this one.');
    await page.locator('.diff-composer').getByRole('button', { name: 'Comment' }).click();
    await expect.poll(() => tasksServer.reviewChanges.at(-1)).toMatchObject({ body: { lines: [3, 3], side: 'new' } });
    const narrow = {
      id: 'tn',
      anchor: { round: 3, path: 'src/a.rs', side: 'new', lines: [3, 3], quote: null },
      comments: [comment('cn', 'Just this one.')],
      placed: [3, 3],
      drifted: null,
    };
    tasksServer.setReview('CR-2', reviewPage({ chains: [wide, narrow] }));
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect(view.locator('[data-chain="tn"]')).toBeVisible();
    await expect(view.locator('[data-chain="tw"]')).toBeVisible();
  });

  // ATM-638: your own comments and replies are edited in place; another's have no Edit
  test('edit your own reply in place; another’s comment has no Edit', async ({ page, tasksServer }) => {
    await openReviews(page, tasksServer);
    const theirs = {
      ...comment('c1', 'Why upper case?'),
      author: 'claude:a',
      replies: [comment('c9', 'Because.', null)],
    };
    tasksServer.setReview(
      'CR-2',
      reviewPage({
        chains: [
          {
            id: 't1',
            anchor: { round: 3, path: null, side: 'new', lines: null, quote: null },
            comments: [theirs],
            placed: null,
            drifted: null,
          },
        ],
      }),
    );
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    const conversation = page.locator('.review-conversation');
    // c1's own header: its replies are inside it, and your reply (c9) has Edit. Once c9 has it, the page knows you,
    // so c1 having none is said, not just not yet drawn
    const mine = conversation.locator('[data-comment="c9"]');
    await expect(mine.getByRole('button', { name: 'Edit comment' })).toBeVisible();
    await expect(
      conversation.locator('[data-comment="c1"] > .chain-meta').getByRole('button', { name: 'Edit comment' }),
    ).toHaveCount(0);
    // Pressed until its box opens: on a busy machine a press while the page is still settling was lost once (WebKit,
    // the whole spec on five workers; never alone, and a refresh while editing keeps the edit: the test below)
    await expect(async () => {
      if (!(await mine.getByLabel('Edit your comment').count()))
        await mine.getByRole('button', { name: 'Edit comment' }).click({ timeout: 1000 });
      await expect(mine.getByLabel('Edit your comment')).toBeVisible({ timeout: 1000 });
    }).toPass();
    await mine.getByLabel('Edit your comment').fill('Because of the style guide.');
    await mine.getByRole('button', { name: 'Save' }).click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'PATCH', path: '/CR-2/comments/c9', body: { body: 'Because of the style guide.' } });
    await expect(mine.getByLabel('Edit your comment')).toHaveCount(0);
  });

  test('a refresh of the review while you edit your reply keeps the edit', async ({ page, tasksServer }) => {
    await openReviews(page, tasksServer);
    const theirs = {
      ...comment('c1', 'Why upper case?'),
      author: 'claude:a',
      replies: [comment('c9', 'Because.', null)],
    };
    const page_ = reviewPage({
      chains: [
        {
          id: 't1',
          anchor: { round: 3, path: null, side: 'new', lines: null, quote: null },
          comments: [theirs],
          placed: null,
          drifted: null,
        },
      ],
    });
    tasksServer.setReview('CR-2', page_);
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    const mine = page.locator('.review-conversation [data-comment="c9"]');
    await mine.getByRole('button', { name: 'Edit comment' }).click();
    await mine.getByLabel('Edit your comment').fill('Half written');
    const asked = tasksServer.reviewRequests.filter((r) => r === 'CR-2').length;
    // The review changed elsewhere (another comment), and the page reads it again
    tasksServer.setReview('CR-2', { ...page_, review: { ...page_.review, title: 'Review 2, retitled' } });
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect.poll(() => tasksServer.reviewRequests.filter((r) => r === 'CR-2').length).toBeGreaterThan(asked);
    await expect(page.getByText('Review 2, retitled').first()).toBeVisible();
    await expect(mine.getByLabel('Edit your comment')).toHaveValue('Half written');
  });

  // ATM-733 (Hakan): what came while the review was open shows where it came, until it is seen
  test('comments arriving while the review is open are badged on the threads’ toggle, marked New, cleared once seen', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    const page_ = reviewPage();
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    const badge = page.locator('#review-threads-toggle [data-new="comments"]');
    await expect(card(page, 'src/a.rs')).toBeVisible();
    await expect(page.locator('.review-new')).toHaveCount(0);
    // The threads closed: what comes on the review as a whole is out of view
    await page.locator('#review-threads-toggle').click();
    // An agent replies on src/a.rs, comments on the review as a whole, and adds round 4; the user comments too
    const [t1, t2, t3] = page_.chains as { comments: Record<string, unknown>[] }[];
    const agent = (id: string, body: string) => ({ ...comment(id, body), author: 'claude:b', resolved: null });
    tasksServer.setReview('CR-2', {
      ...page_,
      rounds: [
        ...page_.rounds,
        { number: 4, kind: { kind: 'range', base: 'base1', head: 'head4' }, files: [], by: 'claude:a', at: '' },
      ],
      view: { ...page_.view, round: 4 },
      chains: [
        { ...t1, comments: [{ ...t1.comments[0], replies: [agent('c11', 'Upper case is the style.')] }] },
        t2,
        t3,
        {
          id: 't12',
          anchor: { round: 4, path: null, side: 'new', lines: null, quote: null },
          comments: [{ ...agent('c12', 'Round 4 is up.'), resolved: false }],
          placed: null,
          drifted: null,
        },
        {
          id: 't13',
          anchor: { round: 4, path: null, side: 'new', lines: null, quote: null },
          comments: [{ ...comment('c13', 'My own note.'), author: 'Ana' }],
          placed: null,
          drifted: null,
        },
      ],
    });
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    // Held behind the toast until Show (ATM-1140), which goes to the round the address leaves to the latest
    await showUpdates(page);
    // The reply on src/a.rs and the agent's comment on the review (the user's own, Ana's, isn't new): both in the
    // threads (ATM-1137), closed, so neither is seen yet; the diff shows only the reply's thread's mark
    await expect(badge).toHaveText('2 new');
    await expect(diffOf(page, 'src/a.rs').locator('.thread-mark[data-chain="t1"] .thread-mark-count')).toHaveText('2');
    // Round 4 is the one shown: seen
    await expect(page.locator('#review-new-round')).toHaveCount(0);
    // The threads opened: the comment on the review in view, it is seen; the reply, further down the threads, once
    // scrolled to; then the badge goes
    await page.locator('#review-threads-toggle').click();
    await expect(page.locator('.review-conversation [data-comment="c12"]')).toBeVisible();
    await page.locator('#review-threads [data-comment="c11"]').scrollIntoViewIfNeeded();
    await expect(badge).toHaveCount(0);
    await expect(page.locator('.review-conversation [data-comment="c13"] .chain-new')).toHaveCount(0);
    await expect(page.locator('.review-new')).toHaveCount(0);
    await expect(page.locator('.chain-new')).toHaveCount(0);
  });

  // ATM-732 (Hakan): an agent's comment arriving above a box being written in cut the diff's rows again, which made
  // the box again: the reply's text was lost, and the comment's box lost its focus and its cursor
  test('comments arriving while you write a comment and a reply in the diff keep both, the cursor and the focus', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    const page_ = reviewPage();
    await page.goto(reviewPath(tasksServer, '/CR-2?file=src/a.rs'));
    const view = diffOf(page, 'src/a.rs');
    const threads = page.locator('#review-threads');
    // A reply to the chain on line 3 (in the threads, ATM-1137), half written, then a comment on line 31, being
    // written, its cursor inside it
    await threads.locator('[data-chain="t1"]').getByRole('button', { name: 'Reply' }).click();
    const reply = threads.getByLabel('Reply to Ana');
    await reply.fill('Half a reply');
    await view.locator('.diff-new').getByRole('button', { name: 'Line 31', exact: true }).first().click();
    const box = page.locator('.diff-composer textarea');
    await box.fill('Half a comment');
    await box.press('ArrowLeft');
    await box.press('ArrowLeft');
    await box.press('ArrowLeft');
    const caret = 'Half a comment'.length - 3;
    // An agent comments above each of them: on line 2, and on line 30
    const agents = (id: string, line: number, cid: string) => ({
      id,
      anchor: { round: 3, path: 'src/a.rs', side: 'new', lines: [line, line], quote: `line ${line}` },
      comments: [{ ...comment(cid, `Agent on line ${line}`), author: 'claude:b' }],
      placed: [line, line],
      drifted: null,
    });
    tasksServer.setReview('CR-2', {
      ...page_,
      chains: [...page_.chains, agents('t8', 2, 'c8'), agents('t9', 30, 'c9')],
    });
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    // Held behind the toast (ATM-1140); Show took the focus, and the reader goes back to their comment
    await showUpdates(page);
    await box.focus();
    await expect(view.locator('[data-chain="t8"]')).toBeVisible();
    await expect(view.locator('[data-chain="t9"]')).toBeVisible();
    await expect(threads.getByLabel('Reply to Ana')).toHaveValue('Half a reply');
    await expect(page.locator('.diff-composer textarea')).toHaveValue('Half a comment');
    await expect(page.locator('.diff-composer textarea')).toBeFocused();
    expect(
      await page
        .locator('.diff-composer textarea')
        .evaluate((el: HTMLTextAreaElement) => [el.selectionStart, el.selectionEnd]),
    ).toEqual([caret, caret]);
    // Typing goes on where it was
    await page.keyboard.type('XY');
    await expect(page.locator('.diff-composer textarea')).toHaveValue('Half a commXYent');
  });

  // ATM-612: drafts, only the user's, sent together with their decision
  test('drafts: one added from a diff’s lines; shown marked and counted; edited, removed, and sent with Comment', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    await page.goto(reviewPath(tasksServer, '/CR-2?file=src/a.rs'));
    const view = diffOf(page, 'src/a.rs');
    await view.locator('.diff-new').getByRole('button', { name: 'Line 2', exact: true }).first().click();
    await page.locator('.diff-composer textarea').fill('Later, maybe.');
    await page.locator('.diff-composer').getByRole('button', { name: 'Add to my review' }).click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({
        method: 'POST',
        path: '/CR-2/drafts',
        body: { path: 'src/a.rs', lines: [2, 2], side: 'new', round: 3, body: 'Later, maybe.' },
      });
    // The page as atm then serves it: the draft among its comments, placed on its line
    const draft = {
      id: 'd1',
      at: '2026-11-19T10:00:00Z',
      body: 'Later, maybe.',
      kind: 'comment',
      path: 'src/a.rs',
      lines: [2, 2],
      side: 'new',
      quote: 'line 2',
      round: 3,
      placed: [2, 2],
      drifted: null,
    };
    tasksServer.setReview('CR-2', reviewPage({ drafts: [draft] }));
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    // In the threads (ATM-1137); a mark on its line in the diff
    await expect(view.locator('.thread-mark[data-chain="draft-d1"]')).toBeVisible();
    const box = page.locator('#review-threads [data-chain="draft-d1"]');
    await expect(box.locator('.chain-draft')).toHaveText('Draft');
    await expect(page.locator('#review-pending')).toHaveText('1');
    // With a draft, a new comment's box adds one more by default (⌘ Enter)
    await view.locator('.diff-new').getByRole('button', { name: 'Line 4', exact: true }).first().click();
    await page.locator('.diff-composer textarea').fill('And this.');
    await page.locator('.diff-composer textarea').press('ControlOrMeta+Enter');
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ path: '/CR-2/drafts', body: { lines: [4, 4] } });
    // Edited in place, and removed
    await box.getByRole('button', { name: 'Edit draft' }).click();
    await box.getByLabel('Edit your draft').fill('Later.');
    await box.getByRole('button', { name: 'Save' }).click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'PATCH', path: '/CR-2/drafts/d1', body: { body: 'Later.' } });
    await box.getByRole('button', { name: 'Remove draft' }).click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'DELETE', path: '/CR-2/drafts/d1', body: {} });
    // Sent with Comment, no summary needed
    await page.locator('.review-submit-toggle').click();
    await expect(page.locator('#review-pending-note')).toHaveText(/1 draft will be sent with it/);
    await page.locator('[data-decision="comment"]').click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'POST', path: '/CR-2/decisions', body: { decision: 'comment' } });
  });

  // ATM-1127: one draft atm refuses never strands the rest. Submit sends the others; the refused one stays, its reason on
  // it; the page is read again to show both, and says why the decision wasn't sent
  test('a refused draft stays with its reason while the others are sent; the page reads again and says why', async ({
    page,
    tasksServer,
  }) => {
    const draft = (id: string, line: number, more: Record<string, unknown> = {}) => ({
      id,
      at: '2026-11-19T10:00:00Z',
      body: `Draft ${id}.`,
      kind: 'comment',
      path: 'src/a.rs',
      lines: [line, line],
      side: 'new',
      quote: `line ${line}`,
      round: 3,
      placed: [line, line],
      drifted: null,
      ...more,
    });
    await openReviews(page, tasksServer);
    tasksServer.setReview('CR-2', reviewPage({ drafts: [draft('d1', 2), draft('d2', 4)] }));
    await page.goto(reviewPath(tasksServer, '/CR-2?file=src/a.rs'));
    const view = diffOf(page, 'src/a.rs');
    await expect(page.locator('#review-pending')).toHaveText('2');
    // atm sends d2, keeps d1 with its reason, and holds the decision
    const refusal = 'src/a.rs isn’t one of the files round 3 shows in CR-2';
    const message = `1 sent, 1 kept as drafts, each with its reason: d1: ${refusal}. Your decision wasn't sent: it goes once every draft is sent or removed.`;
    tasksServer.answerReviewChanges(409, { error: message });
    const sent = reviewPage().chains as object[];
    tasksServer.setReview(
      'CR-2',
      reviewPage({
        chains: [
          ...sent,
          {
            id: 't9',
            anchor: { round: 3, path: 'src/a.rs', side: 'new', lines: [4, 4], quote: 'line 4' },
            comments: [
              {
                id: 'c9',
                author: 'Hakan',
                at: '2026-11-19T10:05:00Z',
                body: 'Draft d2.',
                resolved: false,
                replies: [],
              },
            ],
            placed: [4, 4],
            drifted: null,
            in_view: true,
          },
        ],
        drafts: [draft('d1', 2, { refusal })],
      }),
    );
    // c1 and c2 are open, so Approve is blocked (ATM-1135): the decisions are in Submit review's form
    await page.locator('.review-submit-toggle').click();
    await page.locator('[data-decision="comment"]').click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'POST', path: '/CR-2/decisions', body: { decision: 'comment' } });
    // Read again: d2 a comment now, d1 still a draft saying why, and the message kept
    // In the threads (ATM-1137); each a mark in the diff
    const threads = page.locator('#review-threads');
    await expect(view.locator('.thread-mark[data-chain="t9"]')).toBeVisible();
    await expect(threads.locator('[data-chain="t9"]')).toContainText('Draft d2.');
    await expect(threads.locator('[data-chain="draft-d1"] .chain-draft-refused')).toHaveText(`Not sent: ${refusal}`);
    await expect(page.locator('#review-pending')).toHaveText('1');
    await expect(page.getByText(message)).toBeVisible();
  });

  // ATM-1047: a comment written and not sent isn't lost when other lines are picked: it becomes a draft at its lines
  test('a comment being written becomes a draft when other lines are picked; the box opens empty there', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    await page.goto(reviewPath(tasksServer, '/CR-2?file=src/a.rs'));
    const view = diffOf(page, 'src/a.rs');
    await view.locator('.diff-new').getByRole('button', { name: 'Line 2', exact: true }).first().click();
    await page.locator('.diff-composer textarea').fill('Hold that thought.');
    await view.locator('.diff-new').getByRole('button', { name: 'Line 4', exact: true }).first().click();
    const kept = () =>
      tasksServer.reviewChanges.find(
        (c) => c.method === 'POST' && c.path === '/CR-2/drafts' && !(c.body as { unfinished?: boolean }).unfinished,
      );
    await expect
      .poll(kept)
      .toMatchObject({ body: { path: 'src/a.rs', lines: [2, 2], side: 'new', body: 'Hold that thought.' } });
    await expect(page.locator('.diff-composer .diff-composer-where')).toHaveText(/Line 4/);
    await expect(page.locator('.diff-composer textarea')).toHaveValue('');
    // An empty box picked away from keeps nothing more
    await view.locator('.diff-new').getByRole('button', { name: 'Line 3', exact: true }).first().click();
    expect(tasksServer.reviewChanges.filter((c) => c.method === 'POST' && c.path === '/CR-2/drafts')).toHaveLength(1);
  });

  // ATM-863 (inbox IN-20): tab-focused, with drafts written, Submit review opened its form and it closed at once
  test('tab-focused, with drafts, Submit review in the title bar opens its form and it stays open @webkit', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    const draft = {
      id: 'd1',
      at: '2026-11-19T10:00:00Z',
      body: 'Later, maybe.',
      kind: 'comment',
      path: 'src/a.rs',
      lines: [2, 2],
      side: 'new',
      quote: 'line 2',
      round: 3,
      placed: [2, 2],
      drifted: null,
    };
    await openReviews(page, tasksServer);
    tasksServer.setReview('CR-2', reviewPage({ drafts: [draft] }));
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    await expect(page.locator('#review-pending')).toHaveText('1');
    const toggle = page.locator('#app-titlebar .review-submit-toggle');
    await toggle.click();
    const form = page.locator('section.review-submit[aria-label="Submit"]');
    await expect(form).toBeVisible();
    await page.waitForTimeout(500);
    await expect(form).toBeVisible();
    await expect(toggle).toHaveAttribute('aria-expanded', 'true');
    await page.locator('#review-summary-body').fill('Two notes.');
    // An agent's reply arrives (held behind the toast, ATM-1140): the form, its summary and the draft count stay
    const replied = reviewPage({ drafts: [draft] });
    tasksServer.setReview('CR-2', {
      ...replied,
      review: { ...replied.review, updated: '2026-11-19T11:00:00Z' },
      chains: [
        ...replied.chains,
        {
          id: 't9',
          anchor: { round: 3, path: 'src/a.rs', side: 'new', lines: [30, 30], quote: 'line 30' },
          comments: [{ ...comment('c9', 'Done, see round 4'), author: 'claude:a' }],
          placed: [30, 30],
          drifted: null,
        },
      ],
    });
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect(heldSay(page)).toHaveAccessibleName(/1 comment/);
    await expect(form).toBeVisible();
    await expect(page.locator('#review-summary-body')).toHaveValue('Two notes.');
    await page.locator('[data-decision="comment"]').click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({
        method: 'submit_review_decision',
        path: 'CR-2',
        body: { decision: { decision: 'comment', body: 'Two notes.' } },
      });
  });

  // ATM-887 (inbox IN-26): the review's window has the footer every page has, at its bottom, nothing scrolling
  test('in the browser, a review’s page has the footer at the window’s bottom @webkit', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    const footer = page.locator('#review-window #site-footer');
    await expect(footer).toBeVisible();
    await expect(footer.locator('#footer-help')).toBeVisible();
    const [bottom, height] = await footer.evaluate((el) => [el.getBoundingClientRect().bottom, innerHeight]);
    expect(Math.abs(bottom - height)).toBeLessThanOrEqual(1);
    expect(await page.evaluate(() => document.scrollingElement!.scrollHeight - innerHeight)).toBeLessThanOrEqual(1);
  });

  // ATM-883 (inbox IN-23): a comment or reply half written was lost when the page was left (another tab, a reload)
  for (const [where, layout] of [
    ['the browser', false],
    ['the app', true],
  ] as const)
    test(
      `a comment and a reply being typed are kept as unfinished drafts: back after leaving and a reload; sent, gone (${where})`,
      WEBKIT_TOO,
      async ({ page, tasksServer }) => {
        if (layout) await tasksServer.asApp();
        await openReviews(page, tasksServer);
        const address = reviewPath(tasksServer, '/CR-2?file=src/a.rs');
        await page.goto(address);
        const view = diffOf(page, 'src/a.rs');
        /** The threads sidebar, where a reply is written (ATM-1137) */
        const threads = page.locator('#review-threads');
        /** What the page asked atm for, each change's draft or body (the routes' bodies, the app commands' arguments) */
        const asked = () =>
          tasksServer.reviewChanges.map((c) => {
            const body = c.body as Record<string, unknown>;
            return typeof body.draft === 'object' ? body.draft : body;
          });

        // A comment on line 2, half typed: kept once typing pauses, unfinished, on its lines
        tasksServer.answerReviewChanges(201, { id: 'd5' });
        await view.locator('.diff-new').getByRole('button', { name: 'Line 2', exact: true }).first().click();
        await page.locator('.diff-composer textarea').fill('Half a comment');
        await expect
          .poll(asked)
          .toContainEqual(
            expect.objectContaining({ path: 'src/a.rs', lines: [2, 2], body: 'Half a comment', unfinished: true }),
          );
        // A reply to c1, half typed: its own draft
        tasksServer.answerReviewChanges(201, { id: 'd6' });
        await threads.locator('[data-chain="t1"]').getByRole('button', { name: 'Reply' }).click();
        await threads.getByLabel('Reply to Ana').fill('Half a reply');
        await expect
          .poll(asked)
          .toContainEqual(expect.objectContaining({ reply_to: 'c1', body: 'Half a reply', unfinished: true }));
        // Nothing counted as a draft for the decision
        await expect(page.locator('#review-pending')).toHaveCount(0);

        // atm serves them on the page from now on
        const unfinished = [
          {
            id: 'd5',
            at: '2026-11-19T10:00:00Z',
            body: 'Half a comment',
            kind: 'comment',
            path: 'src/a.rs',
            lines: [2, 2],
            side: 'new',
            quote: 'line 2',
            round: 3,
            placed: [2, 2],
            drifted: null,
            unfinished: true,
          },
          { id: 'd6', at: '2026-11-19T10:01:00Z', body: 'Half a reply', kind: 'reply', to: 'c1', unfinished: true },
        ];
        tasksServer.setReview('CR-2', reviewPage({ drafts: unfinished }));

        if (layout) {
          // Another tab shown, and back: both boxes as they were
          await tasksServer.pushLink('/board');
          await expect(page.locator('#review-page')).toHaveCount(0);
          await tasksServer.chooseMenu({ kind: 'previous_tab' });
          await expect(threads.getByLabel('Reply to Ana')).toHaveValue('Half a reply');
          await expect(page.locator('.diff-composer textarea')).toHaveValue('Half a comment');
        }

        // Opened again from nothing (a reload, a new window): each box opens again with its text, where it was
        await page.goto(address);
        await expect(threads.getByLabel('Reply to Ana')).toHaveValue('Half a reply');
        await expect(page.locator('.diff-composer textarea')).toHaveValue('Half a comment');
        await expect(page.locator('.diff-composer')).toContainText('Line 2');
        // Not shown as drafts, nor counted
        await expect(page.locator('.chain-draft')).toHaveCount(0);
        await expect(page.locator('#review-pending')).toHaveCount(0);

        // Typed on: the same draft updated
        await threads.getByLabel('Reply to Ana').fill('Half a reply, finished');
        await expect.poll(asked).toContainEqual(expect.objectContaining({ body: 'Half a reply, finished' }));
        const update = tasksServer.reviewChanges.at(-1)!;
        expect(layout ? update.method : `${update.method} ${update.path}`).toBe(
          layout ? 'update_review_draft' : 'PATCH /CR-2/drafts/d6',
        );
        if (layout) expect(update.body).toMatchObject({ draft: 'd6' });

        // Sent at once: the reply goes, then its unfinished draft
        tasksServer.answerReviewChanges(201, { comment: 'c9' });
        await threads.locator('.chain-reply').getByRole('button', { name: 'Reply now' }).click();
        const removed = (id: string) =>
          tasksServer.reviewChanges.some((c) =>
            layout
              ? c.method === 'remove_review_draft' && (c.body as { draft?: string }).draft === id
              : c.method === 'DELETE' && c.path === `/CR-2/drafts/${id}`,
          );
        await expect.poll(() => removed('d6')).toBe(true);
        expect(
          tasksServer.reviewChanges.some((c) =>
            layout ? c.method === 'reply_to_review_comment' : c.path === '/CR-2/comments/c1/replies',
          ),
        ).toBe(true);
        // Canceled: the comment's draft goes too
        await page.locator('.diff-composer').getByRole('button', { name: 'Cancel' }).click();
        await expect.poll(() => removed('d5')).toBe(true);
      },
    );

  test('a press on a line number picks it, Shift-press extends the pick; Escape drops it', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    const newSide = diffOf(page, 'src/a.rs').locator('.diff-new');
    await newSide.getByRole('button', { name: 'Line 29', exact: true }).click();
    await newSide.getByRole('button', { name: 'Line 31', exact: true }).click({ modifiers: ['Shift'] });
    await expect(page.locator('.diff-composer')).toContainText('Lines 29–31');
    await expect(page.locator('.diff-composer textarea')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(page.locator('.diff-composer')).toHaveCount(0);
    await expect(page.locator('.diff-line.picked')).toHaveCount(0);
  });

  // ATM-794 (IN-12): ⌘F (Ctrl+F) finds in the diffs, both sides marked; the files not drawn yet counted apart, and
  // reached by next. In WebKit too (the app's engine, whose webview has no find of its own)
  test(
    '⌘F finds in the diffs: both sides, counted and marked; Escape closes it',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      await openDiffs(page, tasksServer);
      await page.keyboard.press('ControlOrMeta+f');
      const input = page.locator('#find-input');
      await expect(input).toBeFocused();
      await input.fill('line 3');
      await expect(page.locator('#find-count')).toHaveText(/^1 of \d+$/);
      // The old side's line 3 and the new side's LINE 3 are both among the marks
      const sides = await page.evaluate(() => {
        const all = [...(CSS.highlights.get('atm-find') ?? []), ...(CSS.highlights.get('atm-find-current') ?? [])];
        return [
          ...new Set(
            all.map((r) =>
              r.startContainer.parentElement?.closest('.diff-old')
                ? 'old'
                : r.startContainer.parentElement?.closest('.diff-new')
                  ? 'new'
                  : 'other',
            ),
          ),
        ].sort();
      });
      expect(sides).toEqual(expect.arrayContaining(['new', 'old']));
      await input.press('Enter');
      await expect(page.locator('#find-count')).toHaveText(/^2 of \d+$/);
      await page.keyboard.press('Escape');
      await expect(page.locator('#find-bar')).toHaveCount(0);
      expect(await page.evaluate(() => CSS.highlights.get('atm-find-current')?.size ?? 0)).toBe(0);
    },
  );

  test(
    'a file not drawn yet with the text is counted apart, and next goes there',
    { tag: '@webkit' },
    async ({ page, tasksServer }) => {
      const count = 120;
      const files = Array.from({ length: count }, (_, i) => {
        const path = `src/f${String(i).padStart(3, '0')}.rs`;
        const changed = i === count - 1 ? 'NEEDLE' : 'LINE 2';
        return {
          path,
          old_path: path,
          status: 'modified',
          binary: false,
          patch: `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1,3 +1,3 @@\n line 1\n-line 2\n+${changed}\n line 3\n`,
          before: 'base1',
          after: 'head3',
        };
      });
      await openReviews(page, tasksServer);
      for (const [i, f] of files.entries()) {
        const changed = i === count - 1 ? 'NEEDLE' : 'LINE 2';
        tasksServer
          .setRevisionDocument(
            'base1',
            projectDocument(f.path, lines(40), { kind: 'code', language: 'rust', line_offset: 1 }),
          )
          .setRevisionDocument(
            'head3',
            projectDocument(
              f.path,
              lines(40, (n) => (n === 2 ? changed : null)),
              {
                kind: 'code',
                language: 'rust',
                line_offset: 1,
              },
            ),
          );
      }
      tasksServer.setReview('CR-2', reviewPage({ chains: [], view: { round: 3, against: null, files } }));
      await page.goto(reviewPath(tasksServer, '/CR-2'));
      await expect(diffOf(page, 'src/f000.rs').locator('.diff-line').first()).toBeVisible();
      const last = `src/f${String(count - 1).padStart(3, '0')}.rs`;
      await expect(diffOf(page, last)).toHaveCount(0);
      await page.keyboard.press('ControlOrMeta+f');
      await page.locator('#find-input').fill('needle');
      await expect(page.locator('#find-count')).toHaveText('in 1 more file');
      await page.locator('#find-input').press('Enter');
      await expect(page.locator('#find-count')).toHaveText('1 of 1');
      await expect(diffOf(page, last).locator('.diff-line').first()).toBeVisible();
      const current = await page.evaluate(() => {
        const range = [...(CSS.highlights.get('atm-find-current') ?? [])][0];
        return range?.startContainer.parentElement?.closest<HTMLElement>('.review-file-card')?.dataset.file ?? null;
      });
      expect(current).toBe(last);
    },
  );

  // ATM-787: shown resolved at once; atm refusing it, the chain is open again and the page says why
  test('a Resolve atm refuses is put back, saying why', async ({ page, tasksServer }) => {
    await openDiffs(page, tasksServer);
    // In the threads sidebar (ATM-1137): the diff shows only its mark
    const inPlace = page.locator('#review-threads [data-chain="t1"]');
    let answer!: () => void;
    tasksServer.reviewChangesHeld = new Promise<void>((resolve) => (answer = resolve));
    tasksServer.answerReviewChanges(409, { error: 'The review has ended.' });
    await inPlace.getByRole('button', { name: /Resolve/ }).click();
    await expect(inPlace).toHaveAttribute('data-resolved', '');
    answer();
    await expect(inPlace).not.toHaveAttribute('data-resolved');
    await expect(inPlace.getByRole('button', { name: /Resolve/ })).toBeVisible();
    await expect(page.getByText('The review has ended.')).toBeVisible();
  });

  test('chains in the threads: Resolve above the comment, then a resolved check; a reply and a comment on the review are sent', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    // The thread in the sidebar (ATM-1137); in the diff, its mark
    await expect(page.locator('.diff-view .thread-mark[data-chain="t1"]')).toBeVisible();
    const inPlace = page.locator('#review-threads [data-chain="t1"]');
    await expect(inPlace).toBeVisible();
    await inPlace.getByRole('button', { name: 'Reply' }).click();
    await inPlace.getByLabel('Reply to Ana').fill('Shouting, on purpose.');
    await inPlace.locator('.chain-reply').getByRole('button', { name: 'Reply' }).click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({
        method: 'POST',
        path: '/CR-2/comments/c1/replies',
        body: { body: 'Shouting, on purpose.' },
      });
    await inPlace.getByRole('button', { name: /Resolve/ }).click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({
        method: 'PATCH',
        path: '/CR-2/comments/c1',
        body: { resolved: true },
      });
    // The review's own chain, resolved: a check above it, collapsed until its header is clicked
    const own = page.locator('.review-conversation [data-chain="t3"]');
    await expect(own.locator('.chain-folded-note')).toContainText('Resolved');
    await own.locator('.chain-gist').click();
    await expect(own.locator('.chain-state.resolved')).toContainText('Resolved');
    await page.getByRole('button', { name: 'Comment on the review' }).click();
    await page.locator('#review-comment-body').fill('Overall, fine.');
    await page.locator('.review-composer').getByRole('button', { name: 'Comment' }).click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({
        method: 'POST',
        path: '/CR-2/comments',
        body: { path: null, lines: null, round: null, body: 'Overall, fine.' },
      });
  });

  // ATM-675 (audit D2): the page was one component across reviews, so what was typed on one was posted to the next
  test('a comment typed on one review isn’t there on the next one gone to', async ({ page, tasksServer }) => {
    const data = loadFixture('standard');
    Object.assign(
      data.tasks.find((t) => t.id === 'T-001')!,
      {
        status: 'in_review',
        code_reviews: [
          { id: 'r2', ref: 'CR-2' },
          { id: 'r1', ref: 'CR-1' },
        ],
      },
    );
    tasksServer
      .setReviews({
        reviews: [
          { review: header(2), branch: 'dev/1', chains: 3, open: 2, needs_you: true },
          { review: header(1), branch: 'dev/1', chains: 0, open: 0, needs_you: true },
        ],
        you: 'Ana',
      })
      .setReview('CR-2', reviewPage())
      .setReview('CR-1', reviewPage({ review: header(1), chains: [] }));
    await openDashboard(page, tasksServer, data, { tab: 'reviews' });
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    await page.getByRole('button', { name: 'Comment on the review' }).click();
    await page.locator('#review-comment-body').fill('Half a thought');
    // To CR-1 without leaving the page: from the details of the task both review
    await page.locator('#review-page a[data-task="T-001"]').first().click();
    await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
    await page.locator('#detail-review .review-link', { hasText: 'CR-1' }).click();
    await expect(page.locator('#review-page')).toHaveAttribute('data-review', 'CR-1');
    await expect(page.locator('#review-comment-body')).toHaveCount(0);
    await page.getByRole('button', { name: 'Comment on the review' }).click();
    await expect(page.locator('#review-comment-body')).toHaveValue('');
  });

  test('viewed folds a file, kept in the browser; its fold opens it again', async ({ page, tasksServer }) => {
    await openDiffs(page, tasksServer);
    await card(page, 'src/a.rs').getByLabel('Viewed src/a.rs').check();
    await expect(card(page, 'src/a.rs')).toHaveClass(/folded/);
    await expect(diffOf(page, 'src/a.rs')).toHaveCount(0);
    await expect(page.locator('.review-viewed-count')).toHaveText('1 of 3 viewed');
    await page.reload();
    await expect(card(page, 'src/a.rs')).toHaveClass(/folded/);
    await expect(page.locator('.review-files').getByLabel('Viewed src/a.rs')).toBeChecked();
    await page.getByRole('button', { name: 'Show src/a.rs' }).click();
    await expect(diffOf(page, 'src/a.rs')).toBeVisible();
  });

  test('Prev and Next go from change to change across the files; n and p too, ] [ the files, v the file at the top', async ({
    page,
    tasksServer,
  }) => {
    await page.setViewportSize({ width: 1200, height: 420 });
    await openDiffs(page, tasksServer);
    // The files in the tree's order (ATM-596): docs/b.md (one change), src/a.rs (two), README.md (one)
    const current = page.locator('.review-current-change');
    const next = page.locator('#review-next-change');
    await next.click();
    await expect(card(page, 'docs/b.md').locator('.review-current-change')).toBeInViewport();
    await next.click();
    await expect(card(page, 'src/a.rs').locator('.review-current-change')).toBeInViewport();
    const first = await current.getAttribute('data-row');
    await next.click();
    await expect(current).not.toHaveAttribute('data-row', first!);
    await expect(card(page, 'src/a.rs').locator('.review-current-change')).toBeInViewport();
    // Past src/a.rs's two changes, into the next file's
    await next.click();
    await expect(card(page, 'README.md').locator('.review-current-change')).toBeInViewport();
    await page.locator('#review-prev-change').click();
    await expect(card(page, 'src/a.rs').locator('.review-current-change')).toBeInViewport();
    // The keys do the same
    await page.keyboard.press('n');
    await expect(card(page, 'README.md').locator('.review-current-change')).toBeInViewport();
    await page.keyboard.press('p');
    await expect(card(page, 'src/a.rs').locator('.review-current-change')).toBeInViewport();
    await page.keyboard.press(']');
    await expect(page.locator('.review-file.current .review-file-name')).toHaveAttribute('data-file', 'README.md');
    await page.keyboard.press('v');
    await expect(page.locator('.review-files').getByLabel('Viewed README.md')).toBeChecked();
    await page.keyboard.press('[');
    await expect(page.locator('.review-file.current .review-file-name')).toHaveAttribute('data-file', 'src/a.rs');
    // Not while typing
    await page.getByRole('button', { name: 'Comment on the review' }).click();
    await page.locator('#review-comment-body').focus();
    await page.keyboard.press(']');
    await expect(page.locator('.review-file.current .review-file-name')).toHaveAttribute('data-file', 'src/a.rs');
  });

  test('Prev and Next comment go from chain to chain across the files; c and Shift C too', async ({
    page,
    tasksServer,
  }) => {
    await page.setViewportSize({ width: 1200, height: 420 });
    const elsewhere = {
      id: 't4',
      anchor: { round: 3, path: 'README.md', side: 'new', lines: [1, 1], quote: null },
      comments: [comment('c4', 'And here.')],
      placed: [1, 1],
      drifted: null,
    };
    await openReviews(page, tasksServer);
    const base = reviewPage();
    tasksServer.setReview('CR-2', reviewPage({ chains: [...(base.chains as object[]), elsewhere] }));
    await page.goto(reviewPath(tasksServer, '/CR-2?file=src/a.rs'));
    await expect(diffOf(page, 'src/a.rs').locator('[data-chain="t1"]')).toBeVisible();
    // Each thread's mark in the document (ATM-1137), and the thread opened in the sidebar with it
    const current = page.locator('.thread-mark.review-current-change');
    // src/a.rs's two (t1 in place, t2 on lines folded away, below the file), then README.md's
    await page.locator('#review-next-comment').click();
    await expect(current).toHaveAttribute('data-chain', 't1');
    await page.locator('#review-next-comment').click();
    await expect(current).toHaveAttribute('data-chain', 't2');
    await page.locator('#review-next-comment').click();
    await expect(current).toHaveAttribute('data-chain', 't4');
    await expect(current).toBeInViewport();
    await page.locator('#review-prev-comment').click();
    await expect(current).toHaveAttribute('data-chain', 't2');
    await page.keyboard.press('c');
    await expect(current).toHaveAttribute('data-chain', 't4');
    await page.keyboard.press('Shift+C');
    await expect(current).toHaveAttribute('data-chain', 't2');
    await expect(page.locator('#review-threads [data-chain="t2"] .chain-gist')).toHaveAttribute(
      'aria-expanded',
      'true',
    );
  });

  // ATM-1137: the thread is read in the sidebar; in the document, its mark
  test('a thread’s mark hovered marks its lines; clicked, it opens the thread in the threads and keeps them marked', async ({
    page,
    tasksServer,
  }) => {
    await openDiffs(page, tasksServer);
    const mark = diffOf(page, 'src/a.rs').locator('.thread-mark[data-chain="t1"]');
    await expect(mark).toBeVisible();
    await expect(diffOf(page, 'src/a.rs').locator('.chain')).toHaveCount(0);
    await mark.hover();
    await expect(diffOf(page, 'src/a.rs').locator('.diff-new .diff-line.commented')).toHaveCount(1);
    await page.mouse.move(0, 0);
    await expect(page.locator('.diff-line.commented')).toHaveCount(0);
    // The threads closed: the click opens them, at the thread, expanded
    await page.locator('#review-threads-toggle').click();
    await expect(page.locator('#review-threads')).toBeHidden();
    await mark.click();
    await page.mouse.move(0, 0);
    const thread = page.locator('#review-threads [data-chain="t1"]');
    await expect(thread).toBeInViewport();
    await expect(thread.locator('.chain-gist')).toHaveAttribute('aria-expanded', 'true');
    await expect(thread.locator('.chain-gist')).toBeFocused();
    await expect(diffOf(page, 'src/a.rs').locator('.diff-new .diff-line.commented')).toHaveCount(1);
  });

  // ATM-633 (docs/task-review-state-machine.md §5.2): the page shows what the server's state machine allows, with its
  // words, and never repeats the rules
  test('Approve is as the server’s can says: blocked with its why, then allowed; Request changes too', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    const why = 'CR-2 can’t be approved while comments are open: c1';
    tasksServer.setReview(
      'CR-2',
      reviewPage({
        can: {
          approve: { ok: false, why },
          request_changes: { ok: false, why: 'CR-2 is changes requested: it can’t be sent back' },
          comment: { ok: true },
        },
      }),
    );
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    await page.getByRole('button', { name: 'Submit review' }).click();
    await expect(page.locator('#review-approve, [data-decision="approve"]').first()).toBeDisabled();
    await expect(page.locator('#review-approve-why')).toContainText(why);
    await expect(page.locator('[data-decision="request_changes"]')).toHaveCount(0);
    // The server allows it now (the comment resolved elsewhere): the page follows its next answer, Approve one click
    // (ATM-723: atm's answer, not the comments the page holds)
    const allowed = { approve: { ok: true }, request_changes: { ok: true }, comment: { ok: true } };
    tasksServer.setReview('CR-2', reviewPage({ can: allowed }));
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    await expect(page.locator('#review-approve')).toBeEnabled();
    await page.getByRole('button', { name: 'Other decisions' }).click();
    await expect(page.locator('[data-decision="approve"]')).toBeEnabled();
    await expect(page.locator('#review-approve-why')).toHaveCount(0);
    await expect(page.locator('[data-decision="request_changes"]')).toBeVisible();
  });

  // ATM-723: the controls follow atm's answers on each kind of review, the page keeping no rule of its own
  for (const [status, offered] of [
    ['waiting', ['comment', 'request_changes', 'approve']],
    ['live', ['comment', 'approve']],
    ['changes_requested', ['comment', 'approve']],
  ] as const) {
    test(`a ${status} review offers ${offered.join(', ')}, and Close under More; Edit on your own comments`, async ({
      page,
      tasksServer,
    }) => {
      await openReviews(page, tasksServer);
      const chains = reviewPage().chains;
      // On the review: the reviewer's comment, and the agent's reply to it
      const theirs = { ...comment('c4', 'Thanks.', null), author: 'claude:a' };
      // Open: a resolved comment is folded, its Edit not drawn
      chains[2] = { ...chains[2], comments: [{ ...comment('c3', 'Nice and small.'), replies: [theirs] }] };
      tasksServer.setReview('CR-2', reviewPage({ review: header(2, status), chains }));
      await page.goto(reviewPath(tasksServer, '/CR-2'));
      await page.getByRole('button', { name: /Submit review|Publish comments/ }).click();
      await expect(page.locator('.review-submit [data-decision]')).toHaveCount(offered.length);
      for (const decision of offered) await expect(page.locator(`[data-decision="${decision}"]`)).toBeVisible();
      await expect(page.locator('[data-decision="approve"]')).toBeDisabled(); // c1 is open (ATM-1135)
      await page.keyboard.press('Escape');
      // A reviewer closes any open review (ATM-747), as atm allows: under More (ATM-1136)
      await page.locator('#review-more').click();
      await expect(page.locator('#review-more-menu [data-more="close"]')).toBeVisible();
      await page.keyboard.press('Escape');
      const conversation = page.locator('.review-conversation');
      const edit = (id: string) =>
        conversation.locator(`[data-comment="${id}"] > .chain-meta`).getByRole('button', { name: 'Edit comment' });
      await expect(edit('c3')).toHaveCount(1);
      await expect(edit('c4')).toHaveCount(0);
    });
  }

  // ATM-1111: Skip task, a person's decision on the task beside the review's, the summary its reason
  test('Skip task sends the closing with its tasks skipped, the summary its reason', async ({ page, tasksServer }) => {
    await openReviews(page, tasksServer);
    const allowed = { ok: true };
    tasksServer.setReview(
      'CR-2',
      reviewPage({ can: { approve: allowed, request_changes: allowed, comment: allowed, skip: allowed } }),
    );
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    await page.locator('#review-more').click();
    await page.locator('#review-more-menu [data-more="skip"]').click();
    const skip = page.locator('[data-decision="skip"]');
    await expect(skip).toBeDisabled();
    await page.getByLabel('Why', { exact: true }).fill('Not needed after the redesign.');
    await skip.click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({
        method: 'PATCH',
        path: '/CR-2',
        body: { status: 'closed', reason: 'Not needed after the redesign.', skip_tasks: true },
      });
  });

  // ATM-747: a waiting review closed from its page, its task in review rejected with it; the page then shows atm's
  // answer, the review closed (and reopenable)
  test('Close on a waiting review sends why and the rejection of its tasks; then shows it closed', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    // Close is under More (ATM-1136), its form for it alone
    await page.locator('#review-more').click();
    await page.locator('#review-more-menu [data-more="close"]').click();
    await expect(page.locator('section.review-submit')).toHaveAttribute('data-intent', 'close');
    await expect(page.locator('section.review-submit [data-decision]')).toHaveCount(1);
    const close = page.locator('[data-decision="close"]');
    await expect(close).toBeDisabled();
    await page.getByLabel('Why', { exact: true }).fill('Superseded by CR-9.');
    await page.getByLabel(/also reject its task/).check();
    await close.click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({
        method: 'PATCH',
        path: '/CR-2',
        body: { status: 'closed', reason: 'Superseded by CR-9.', reject_tasks: true },
      });
    // atm's answer: closed
    tasksServer.setReview('CR-2', reviewPage({ review: header(2, 'closed') }));
    await page.reload();
    await expect(page.locator('#review-turn')).toHaveText('Closed');
    await expect(page.getByRole('button', { name: /Submit review|Other decisions|^More/ })).toHaveCount(0);
    await expect(page.locator('#review-reopen')).toBeVisible();
  });

  // ATM-1134: a review atm takes long to read says so, counting the seconds, not a bare "Loading…"; one atm fails to
  // read says why
  test('a review read for long counts the seconds; one that fails to be read says why', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    let answer: (status: number) => void = () => {};
    const answered = new Promise<number>((resolve) => (answer = resolve));
    await page.route(/\/api\/.*\/reviews\/CR-2(\?|$)/, async (route) => {
      const status = await answered;
      await route.fulfill({
        status,
        contentType: 'application/json',
        body: JSON.stringify({ error: 'CR-2 has no round 9' }),
      });
    });
    await page.clock.install();
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    const loading = page.locator('.reviews-loading');
    await expect(loading).toHaveText('Loading CR-2…');
    await page.clock.runFor(3000);
    await expect(loading).toHaveText('Loading CR-2… still reading it, 3 s');
    answer(404);
    await expect(page.locator('.reviews-problem')).toContainText('CR-2 has no round 9');
    await expect(loading).toHaveCount(0);
  });

  // ATM-1111: an ended review takes no decision; it takes comments and edits, and a person reopens it, saying why.
  // ATM-1136: no poke on an ended review
  test('an approved review offers no decision and no poke; Reopen, and Edit on your own comments', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer);
    const chains = reviewPage().chains;
    // An open comment of the reader's own (a resolved one is folded, its Edit not drawn)
    chains[2] = { ...chains[2], comments: [comment('c3', 'Nice and small.')] };
    tasksServer.setReview('CR-2', reviewPage({ review: header(2, 'approved'), chains }));
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    await expect(page.locator('#review-page')).toBeVisible();
    await expect(page.getByRole('button', { name: /Submit review|Approve|Other decisions|Poke/ })).toHaveCount(0);
    await expect(
      page
        .locator('.review-conversation [data-comment="c3"] > .chain-meta')
        .getByRole('button', { name: 'Edit comment' }),
    ).toHaveCount(1);
    await page.locator('#review-reopen').click();
    const send = page.locator('form.review-reopen').getByRole('button', { name: 'Reopen', exact: true });
    await expect(send).toBeDisabled();
    await page.getByLabel('Why reopen').fill('One more case.');
    await send.click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'POST', path: '/CR-2/reopenings', body: { reason: 'One more case.' } });
  });

  test('every comment resolved: Submit review is Approve, and one click approves', async ({ page, tasksServer }) => {
    await openReviews(page, tasksServer);
    const resolved = reviewPage().chains.map((c) => ({
      ...c,
      comments: c.comments.map((x) => ({ ...x, resolved: true })),
    }));
    tasksServer.setReview('CR-2', reviewPage({ chains: resolved }));
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    await expect(page.getByRole('button', { name: 'Submit review' })).toHaveCount(0);
    await page.locator('#review-approve').click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'POST', path: '/CR-2/decisions', body: { decision: 'approve' } });
  });

  test('a resolved comment is reopened from its fold', async ({ page, tasksServer }) => {
    await openReviews(page, tasksServer, 'CR-2');
    const own = page.locator('.review-conversation [data-chain="t3"]');
    await own.getByRole('button', { name: 'Reopen' }).click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'PATCH', path: '/CR-2/comments/c3', body: { resolved: false } });
  });

  test('the splitter between the files and the diffs is dragged, and its width kept', async ({ page, tasksServer }) => {
    await openDiffs(page, tasksServer);
    const bar = page.getByRole('separator', { name: 'Resize the files' });
    const tree = page.locator('.review-files');
    const before = (await tree.boundingBox())!.width;
    const box = (await bar.boundingBox())!;
    await page.mouse.move(box.x + box.width / 2, box.y + 100);
    await page.mouse.down();
    await page.mouse.move(box.x + 120, box.y + 100, { steps: 5 });
    await page.mouse.up();
    await expect.poll(async () => (await tree.boundingBox())!.width).toBeGreaterThan(before + 100);
    const width = await bar.getAttribute('aria-valuenow');
    await page.reload();
    await expect(page.getByRole('separator', { name: 'Resize the files' })).toHaveAttribute('aria-valuenow', width!);
  });

  // ATM-1022: the Submit and Poke popups are drawn at the document's top level (ATM-863), out of the page and its title
  // row, and their buttons had lost the page's button styles there: drawn as the browser's own. Each popup's buttons
  // look as the title row's do
  test('the Submit and Poke popups’ buttons look as the title row’s', async ({ page, tasksServer }) => {
    await openReviews(page, tasksServer, 'CR-2');
    const look = (button: Locator) =>
      button.evaluate((e) => {
        const s = getComputedStyle(e);
        return { radius: s.borderRadius, padding: s.padding, font: s.fontSize, row: s.display.endsWith('flex') };
      });
    // A text button of the title row (the poke is its icon alone, CR-487 c24)
    const titleRow = await look(page.locator('#review-request-changes'));
    expect(titleRow.radius).not.toBe('0px');
    await page.getByRole('button', { name: /^(Submit review|Other decisions)/ }).click();
    const submit = page.locator('.review-submit.floating[aria-label="Submit"]');
    await expect(submit).toBeVisible();
    const decisions = submit.locator('.review-actions .review-button');
    expect(await decisions.count()).toBeGreaterThan(1);
    for (const button of await decisions.all()) expect(await look(button)).toEqual(titleRow);
    await page.keyboard.press('Escape');
    await page.locator('#review-poke').click();
    const poke = page.getByRole('form', { name: 'Poke' });
    await expect(poke).toBeVisible();
    for (const button of await poke.locator('.review-button').all()) expect(await look(button)).toEqual(titleRow);
  });

  // ATM-611: a poke, from the review's page with a message, and from its row on the list
  test('poke: from the page with a message, and from the list; each is sent as the user', async ({
    page,
    tasksServer,
  }) => {
    await openReviews(page, tasksServer, 'CR-2');
    await page.locator('#review-poke').click();
    await page.getByLabel('Poke message').fill('Where are we?');
    await page.getByRole('form', { name: 'Poke' }).getByRole('button', { name: 'Poke', exact: true }).click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'POST', path: '/CR-2/pokes', body: { body: 'Where are we?' } });
    await expect(page.getByLabel('Poke message')).toHaveCount(0);
    // From the list, with no message
    await page.goto(reviewPath(tasksServer, ''));
    await page.locator('.review-poke[data-review="CR-2"]').click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'POST', path: '/CR-2/pokes', body: {} });
    await expect(page.locator('.review-poke[data-review="CR-2"]')).toHaveText('Poked');
  });

  // ATM-643: a poke has no Resolve, and is never open: with only a poke (answered) and a resolved comment left, the
  // review can be approved, as atm's rules let it
  test('a poke never keeps the review from an approval, nor counts as open', async ({ page, tasksServer }) => {
    await openReviews(page, tasksServer);
    const poke = {
      ...comment('c2', '', null),
      author: 'Ana',
      poke: true,
      replies: [comment('c3', 'Nearly there.', null)],
    };
    tasksServer.setReview(
      'CR-2',
      reviewPage({
        chains: [
          {
            id: 't1',
            anchor: { round: 3, path: null, side: 'new', lines: null, quote: null },
            comments: [{ ...comment('c1', 'Why upper case?'), resolved: true }],
            placed: null,
            drifted: null,
          },
          {
            id: 't2',
            anchor: { round: 3, path: null, side: 'new', lines: null, quote: null },
            comments: [poke],
            placed: null,
            drifted: null,
          },
        ],
      }),
    );
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    await expect(page.locator('.review-conversation [data-comment="c3"]')).toBeVisible();
    await expect(page.locator('[data-comment="c2"] .chain-resolve')).toHaveCount(0);
    // Nothing open: Approve is the decision at hand, pressable
    const approve = page.locator('#review-approve');
    await expect(approve).toBeEnabled();
    // None open (ATM-614)
    await expect(page.locator('#review-threads [data-filter="open"] .review-count')).toHaveText('0');
    await approve.click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'POST', path: '/CR-2/decisions', body: { decision: 'approve' } });
  });

  test('submit: a decision is sent; a refusal is shown, and nothing else changes', async ({ page, tasksServer }) => {
    await openReviews(page, tasksServer, 'CR-2');
    await page.getByRole('button', { name: 'Submit review' }).click();
    await page.getByLabel('Summary').fill('Two things.');
    await page.locator('section.review-submit').getByRole('button', { name: 'Request changes' }).click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({
        method: 'POST',
        path: '/CR-2/decisions',
        body: { decision: 'request_changes', body: 'Two things.' },
      });
    tasksServer.answerReviewChanges(403, { error: "the review's author can't decide it" });
    await page.getByRole('button', { name: 'Submit review' }).click();
    // Its comments open, Approve can't be pressed, and says why in atm's words (ATM-601, ATM-723, ATM-1135)
    const approve = page.getByRole('button', { name: 'Approve' });
    await expect(approve).toBeDisabled();
    await expect(approve).toHaveAccessibleDescription('CR-2 can’t be approved while comments are open: c1, c2');
    await page.getByLabel('Summary').fill('One more.');
    await page.getByRole('button', { name: 'Comment', exact: true }).click();
    await expect(page.getByRole('alert')).toHaveText("the review's author can't decide it");
    expect(tasksServer.reviewChanges.at(-1)).toMatchObject({ body: { decision: 'comment' } });
  });
});

test.describe('a live review (ATM-576)', () => {
  const BASELINE = 'a1b2c3d4e5'.repeat(4);
  /** CR-5, live (ATM-1123): no rounds, no task; its working copy against its baseline, with `files` */
  const livePage = (...files: ReturnType<typeof file>[]) =>
    reviewPage({
      review: header(5, 'live', { tasks: [], baseline: BASELINE }),
      rounds: [],
      chains: [],
      view: { round: 1, against: null, now: true, files },
      needs_you: false,
    });

  test('follows the working copy: a file written while the page is open shows; a comment is sent as on any review', async ({
    page,
    tasksServer,
  }) => {
    await page.clock.install();
    tasksServer.setReview('CR-5', livePage(file('src/a.rs', PATCH_A)));
    await openReviews(page, tasksServer, 'CR-5');
    await expect(page.locator('#review-following')).toHaveText('Following the working copy');
    await expect(card(page, 'src/a.rs')).toBeVisible();
    await expect(card(page, 'docs/b.md')).toHaveCount(0);
    // No round menu: its baseline in its place (ATM-1123)
    await expect(page.locator('#review-round')).toHaveCount(0);
    await expect(page.locator('#review-baseline')).toHaveText('Working copy against a1b2c3d');
    // The agent writes another file: the next ask, a moment later, shows it
    tasksServer.setReview('CR-5', livePage(file('src/a.rs', PATCH_A), file('docs/b.md', PATCH_B, 'added', null)));
    await page.clock.fastForward(2000);
    // Held behind the toast until the reader's Show (ATM-1140)
    await showUpdates(page);
    await expect(card(page, 'docs/b.md')).toBeVisible();
    // A comment: the server anchors it to its line (atm-lib's tests); the page sends it as on any review
    await page.getByRole('button', { name: 'Comment on the review' }).click();
    await page.locator('#review-comment-body').fill('Keep going.');
    await page.locator('.review-composer').getByRole('button', { name: 'Comment' }).click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'POST', path: '/CR-5/comments', body: { body: 'Keep going.' } });
  });

  // ATM-687 (Hakan): the working copy changing under a reader moves nothing and blanks nothing. Each change is a new
  // tree, so every file's `after` is another revision, its text mostly the same
  for (const view of ['source', 'rendered'] as const)
    for (const grown of ['far above', 'just above', 'here'] as const)
      test(
        `an update never blanks a file or moves either pane: the file being read stays put (${view}, ${grown === 'here' ? 'it grown below the place read' : `a file ${grown} it grown`})`,
        WEBKIT_TOO,
        async ({ page, tasksServer }) => {
          const head = ['line 1', 'line 2', 'line 3'];
          const added = (n: number, more = 0) => Array.from({ length: n + more }, (_, k) => `let value_${k} = ${k};`);
          /** File i: a Rust file adding 30 lines (more, `more`), or the plan, a Markdown document; its after side `rev` */
          const entry = (i: number, rev: string, more = 0) => {
            const md = i === 8;
            const path = md ? 'docs/plan.md' : `src/f${String(i).padStart(2, '0')}.rs`;
            const lines = md
              ? Array.from({ length: 30 + more }, (_, k) =>
                  k % 3 === 0 ? `## Part ${k}` : `Paragraph ${k} of the plan.`,
                )
              : added(30, more);
            const body = lines.map((l) => `+${l}`).join('\n');
            const patch = `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1,3 +1,${lines.length + 3} @@\n line 1\n line 2\n line 3\n${body}\n`;
            const doc = (text: string) =>
              md
                ? projectDocument(path, text)
                : projectDocument(path, text, { kind: 'code', language: 'rust', line_offset: 1 });
            tasksServer
              .setRevisionDocument(`b${i}`, doc(head.join('\n') + '\n'))
              .setRevisionDocument(rev, doc([...head, ...lines].join('\n') + '\n'));
            return { ...file(path, patch, 'modified', `b${i}`), after: rev };
          };
          const files = (rev: string, grown = -1) =>
            Array.from({ length: 14 }, (_, i) => entry(i, `${rev}${i}`, i === grown ? 20 : 0));
          tasksServer.setReview('CR-5', livePage(...files('a')));
          await openReviews(page, tasksServer, 'CR-5');
          if (view === 'rendered') await page.getByRole('button', { name: 'Rendered', exact: true }).click();
          const reading = files('a')[8].path;
          // The plan chosen on the left, then read a little into it
          await page.locator('.review-file-name', { hasText: 'plan.md' }).first().click();
          await expect(diffOf(page, reading)).toBeInViewport();
          await page.waitForTimeout(600);
          const box = (await page.locator('.review-diffs').boundingBox())!;
          await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
          await page.mouse.wheel(0, 150);
          await page.waitForTimeout(400);
          /** Every frame for `ms`: the read card's top in the pane, both panes' scroll, and whether any diff is blank */
          const sample = (ms: number) =>
            page.evaluate(
              ([p, ms]) =>
                new Promise<{ top: number; list: number; tree: number; blank: number; changed: number }[]>((done) => {
                  const pane = document.querySelector<HTMLElement>('.review-diffs')!;
                  const tree = document.querySelector<HTMLElement>('.review-files')!;
                  const card = () => document.querySelector(`.review-file-card[data-file="${CSS.escape(p)}"]`)!;
                  let changed = 0;
                  const seen = new MutationObserver((records) => (changed += records.length));
                  seen.observe(card(), { childList: true, subtree: true, characterData: true });
                  const out: { top: number; list: number; tree: number; blank: number; changed: number }[] = [];
                  const start = performance.now();
                  const read = () => {
                    out.push({
                      top: Math.round(card().getBoundingClientRect().top - pane.getBoundingClientRect().top),
                      list: Math.round(pane.scrollTop),
                      tree: Math.round(tree.scrollTop),
                      blank: document.querySelectorAll('.diff-loading').length,
                      changed,
                    });
                    if (performance.now() - start < ms) requestAnimationFrame(read);
                    else {
                      seen.disconnect();
                      done(out);
                    }
                  };
                  requestAnimationFrame(read);
                }),
              [reading, ms] as const,
            );
          // The working copy changes: a new tree (every file's after side renamed, its text the same), and a file grows
          // by 20 lines at its end: one far above the one read (not drawn), the one just above it (drawn), or the one
          // read, below the place read (in WebKit, anchored inside the card, the pane jumped 1,033 px). The page asks
          // again within LIVE_MS
          const which = { 'far above': 2, 'just above': 7, here: 8 }[grown];
          const frames = sample(4500);
          tasksServer.setReview('CR-5', livePage(...files('n', which)));
          const arrived = await frames;
          // Held behind the toast (ATM-1140); the reader's Show puts it on the page, and still nothing moves
          await expect(heldSay(page)).toHaveAccessibleName(/1 file changed/);
          const shown = sample(1500);
          await showUpdates(page);
          const all = [...arrived, ...(await shown)];
          // The update shown: the grown file's header counts its 50 lines
          await expect(card(page, files('n')[which].path).locator('.review-file-head')).toContainText('+50');
          const first = all[0];
          const why = JSON.stringify(all.filter((f, i) => i === 0 || JSON.stringify(f) !== JSON.stringify(all[i - 1])));
          for (const f of all) {
            expect(f.blank, why).toBe(0);
            expect(Math.abs(f.top - first.top), why).toBeLessThan(3);
            expect(f.tree, why).toBe(first.tree);
          }
          // The plan's own text didn't change: nothing in its card was drawn again
          if (grown !== 'here') expect(all.at(-1)!.changed, why).toBe(0);
        },
      );

  test('the baseline picker compares it with the commit or branch given; refused, it says why', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setReview('CR-5', livePage(file('README.md', PATCH_C)));
    await openReviews(page, tasksServer, 'CR-5');
    tasksServer.answerReviewChanges(400, { error: "nope isn't a commit here" });
    await page.locator('#review-baseline').click();
    const form = page.locator('#review-baseline-form');
    await form.getByLabel('Commit or branch').fill('nope');
    await form.getByRole('button', { name: 'Compare' }).click();
    await expect(form.getByRole('alert')).toHaveText("nope isn't a commit here");
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'PUT', path: '/CR-5/baseline', body: { baseline: 'nope' } });
    tasksServer.answerReviewChanges(200, header(5, 'live', { tasks: [], baseline: 'f'.repeat(40) }));
    await form.getByLabel('Commit or branch').fill('main');
    await form.getByRole('button', { name: 'Compare' }).click();
    await expect(form).toHaveCount(0);
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'PUT', path: '/CR-5/baseline', body: { baseline: 'main' } });
  });

  test('ends with Close review or a comment, never approved nor sent back; Close sends why', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setReview('CR-5', livePage(file('README.md', PATCH_C)));
    await openReviews(page, tasksServer, 'CR-5');
    await expect(page.getByRole('button', { name: 'Approve', exact: true })).toHaveCount(0);
    await expect(page.getByRole('button', { name: /Submit review/ })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Request changes' })).toHaveCount(0);
    // Close under More (ATM-1136)
    await page.locator('#review-more').click();
    await page.locator('#review-more-menu [data-more="close"]').click();
    const close = page.getByRole('button', { name: 'Close review' });
    await expect(close).toBeDisabled();
    await page.getByLabel('Why', { exact: true }).fill('Going another way.');
    await close.click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'PATCH', path: '/CR-5', body: { status: 'closed', reason: 'Going another way.' } });
  });

  // ATM-628: an unsaved live view, the working copy as a review's page with no number, nothing stored
  const unsavedPage = (...files: ReturnType<typeof file>[]) =>
    reviewPage({
      review: {
        ...header(5, 'live', { tasks: [], baseline: BASELINE }),
        reference: 'live',
        number: 0,
        title: 'Live review',
      },
      rounds: [],
      chains: [],
      view: { round: 1, against: null, now: true, files },
      needs_you: false,
    });

  test('New live review opens the working copy at once, saved by its first comment as a review of its own', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.setReview('live', unsavedPage(file('README.md', PATCH_C)));
    tasksServer.setReview('CR-5', livePage(file('README.md', PATCH_C)));
    await openReviews(page, tasksServer);
    await page.getByRole('button', { name: 'New live review' }).click();
    await expect.poll(() => shown(page)).toBe(reviewPath(tasksServer, '/live'));
    await expect(page.locator('.review-title')).toContainText('Live review (not saved)');
    await expect(page.locator('#review-following')).toBeVisible();
    expect(tasksServer.reviewChanges).toHaveLength(0);
    // Its first comment saves it: the review's own address replaces the view's
    tasksServer.answerReviewChanges(201, { review: 'CR-5', comment: 'c1' });
    await page.getByRole('button', { name: 'Comment on the review' }).click();
    await page.locator('#review-comment-body').fill('Keep going.');
    await page.locator('.review-composer').getByRole('button', { name: 'Comment' }).click();
    await expect
      .poll(() => tasksServer.reviewChanges.at(-1))
      .toMatchObject({ method: 'POST', path: '/live/comments', body: { body: 'Keep going.', base: null } });
    await expect.poll(() => shown(page)).toBe(reviewPath(tasksServer, '/CR-5'));
    await expect(page.locator('.review-title')).not.toContainText('not saved');
  });

  test('an unsaved live view closed goes back to the list, nothing sent', async ({ page, tasksServer }) => {
    tasksServer.setReview('live', unsavedPage(file('README.md', PATCH_C)));
    await openReviews(page, tasksServer, 'live');
    await expect(page.locator('.review-title')).toContainText('not saved');
    // Nothing to decide on it: no Approve, no More, only Close, with no reason to give
    await expect(page.locator('#review-approve')).toHaveCount(0);
    await expect(page.locator('#review-more')).toHaveCount(0);
    await page.locator('#review-close-unsaved').click();
    await expect.poll(() => shown(page)).toBe(reviewPath(tasksServer, ''));
    expect(tasksServer.reviewChanges).toHaveLength(0);
  });
});

// Timed (@timed): in a project of their own, after the others (playwright.config.ts, ATM-641)
test.describe('performance', { tag: '@timed' }, () => {
  // As performance.spec.ts: inside the page, from the action until two frames after it is drawn
  const BUDGET_MS = 200 * (process.env.CI ? 2 : 1);

  // ATM-787 (IN-5): Resolve shows at once, before atm has answered (it is held here until the chain is drawn resolved)
  test('Resolve shows the chain resolved within budget, before atm answers', async ({ page, tasksServer }) => {
    await openDiffs(page, tasksServer);
    let answer!: () => void;
    tasksServer.reviewChangesHeld = new Promise<void>((resolve) => (answer = resolve));
    // In the threads (ATM-1137); the diff has only its mark
    const chain = '#review-threads [data-chain="t1"]';
    await expect(page.locator(chain)).not.toHaveAttribute('data-resolved');
    const ms = await page.evaluate(async (chain) => {
      const frame = () => new Promise((r) => requestAnimationFrame(r));
      const start = performance.now();
      (document.querySelector(`${chain} .chain-resolve`) as HTMLElement).click();
      while (!document.querySelector(chain)?.hasAttribute('data-resolved')) await frame();
      await frame();
      await frame();
      return performance.now() - start;
    }, chain);
    console.log('resolve shown (ms):', Math.round(ms));
    // atm hasn't answered yet: what the page shows is its own
    expect(tasksServer.reviewChanges.at(-1)).toMatchObject({ method: 'PATCH', path: '/CR-2/comments/c1' });
    expect(ms).toBeLessThan(BUDGET_MS);
    answer();
  });

  // ATM-789 (IN-8): a review of 180 long comments opened from a task's details, and Back to them, each within budget,
  // inside the page from the click until two frames after. All its comments drawn at once froze the page for 0.8 s
  // (seconds on a loaded machine, the details' × unanswered)
  test('a review of many comments opens from a task’s details, and goes back to them, within budget', async ({
    page,
    tasksServer,
  }) => {
    const data = loadFixture('standard');
    Object.assign(
      data.tasks.find((t) => t.id === 'T-004')!,
      {
        status: 'in_review',
        code_reviews: [{ id: 'r2', ref: 'CR-2' }],
      },
    );
    tasksServer
      .setReviews({
        reviews: [{ review: header(2), branch: 'dev/1', chains: 63, open: 63, needs_you: true }],
        you: 'Ana',
      })
      .setReview('CR-2', reviewPage({ chains: [...reviewPage().chains, ...manyComments()] }));
    await openDashboard(page, tasksServer, data, { tab: 'list' });
    await page.locator('.task-card[data-id="T-004"] .task-name').first().click();
    await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
    // CompMD loaded, as it is once a page has shown any text: the first opening of a page isn't measured here
    await expect(page.locator('#detail-panel .compmd[data-compmd="ready"]').first()).toBeAttached();
    /** From a click on `selector` until `shown` is on the page, two frames after */
    const timed = (selector: string, shown: string) =>
      page.evaluate(
        async ([selector, shown]) => {
          const frame = () => new Promise((r) => requestAnimationFrame(r));
          const start = performance.now();
          (document.querySelector(selector) as HTMLElement).click();
          while (!document.querySelector(shown)) await frame();
          await frame();
          await frame();
          return performance.now() - start;
        },
        [selector, shown],
      );
    const open = await timed('#detail-review .review-link', '#review-page .chain-comment');
    await expect(page.locator('#review-page .compmd[data-compmd="ready"]').first()).toBeAttached();
    const back = await timed('.review-back', '#detail-overlay.open .detail-close');
    console.log('many comments (ms):', JSON.stringify({ open: Math.round(open), back: Math.round(back) }));
    expect(open).toBeLessThan(BUDGET_MS);
    expect(back).toBeLessThan(BUDGET_MS);
  });

  test('a large review (300 files) goes to a file far down within budget, making only the diffs near the view', async ({
    page,
    tasksServer,
  }) => {
    const files = Array.from({ length: 300 }, (_, i) => {
      const path = `src/m${String(Math.floor(i / 20)).padStart(2, '0')}/f${String(i).padStart(3, '0')}.rs`;
      return {
        path,
        old_path: path,
        status: 'modified',
        binary: false,
        patch: `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1,3 +1,3 @@\n line 1\n-line 2\n+LINE 2\n line 3\n`,
        before: 'base1',
        after: 'head3',
      };
    });
    await openReviews(page, tasksServer);
    for (const f of files) {
      tasksServer
        .setRevisionDocument(
          'base1',
          projectDocument(f.path, lines(200), { kind: 'code', language: 'rust', line_offset: 1 }),
        )
        .setRevisionDocument(
          'head3',
          projectDocument(
            f.path,
            lines(200, (i) => (i === 2 ? 'LINE 2' : null)),
            { kind: 'code', language: 'rust', line_offset: 1 },
          ),
        );
    }
    tasksServer.setReview('CR-2', reviewPage({ chains: [], view: { round: 3, against: null, files } }));
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    await expect(page.locator('.review-file')).toHaveCount(300);
    await expect(page.locator('.review-file-card')).toHaveCount(300);
    await expect(diffOf(page, 'src/m00/f000.rs').locator('.diff-line').first()).toBeVisible();
    // Only the cards near the view have their diff
    expect(await page.locator('.diff-view').count()).toBeLessThan(60);
    // From the click: its diff made, its lines drawn, two frames after
    const phases = await page.evaluate(async () => {
      const frame = () => new Promise((r) => requestAnimationFrame(r));
      const start = performance.now();
      const since = () => Math.round(performance.now() - start);
      (document.querySelector('.review-file-name[data-file="src/m07/f150.rs"]') as HTMLElement).click();
      while (!document.querySelector('.diff-view[data-path="src/m07/f150.rs"]')) await frame();
      const made = since();
      while (!document.querySelector('.diff-view[data-path="src/m07/f150.rs"] .diff-line')) await frame();
      const drawn = since();
      await frame();
      await frame();
      return { made, drawn, total: performance.now() - start };
    });
    console.log('review file far down (ms):', JSON.stringify({ ...phases, total: Math.round(phases.total) }));
    expect(phases.total).toBeLessThan(BUDGET_MS);
  });

  // ATM-644: the pointer over a long file's lines, its + following it: each step from the pointer's move until two
  // frames after, on the old side of Split and in Unified wrapped
  test('the + follows the pointer over a long file at once, on either side, wrapped too (measured)', async ({
    page,
    tasksServer,
  }) => {
    const path = 'src/long.rs';
    const n = 600;
    const old = lines(n);
    const now = lines(n, (i) => (i % 3 === 0 ? `CHANGED ${i} ${'y'.repeat(i % 5 === 0 ? 200 : 20)}` : null));
    const patch =
      `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1,${n} +1,${n} @@\n` +
      old
        .trimEnd()
        .split('\n')
        .map((l, i) => {
          const changed = now.trimEnd().split('\n')[i];
          return changed === l ? ` ${l}` : `-${l}\n+${changed}`;
        })
        .join('\n') +
      '\n';
    const f = { path, old_path: path, status: 'modified', binary: false, patch, before: 'base1', after: 'head3' };
    await openReviews(page, tasksServer);
    tasksServer
      .setRevisionDocument('base1', projectDocument(path, old, { kind: 'code', language: 'rust', line_offset: 1 }))
      .setRevisionDocument('head3', projectDocument(path, now, { kind: 'code', language: 'rust', line_offset: 1 }));
    tasksServer.setReview('CR-2', reviewPage({ chains: [], view: { round: 3, against: null, files: [f] } }));
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    await expect(diffOf(page, path).locator('.diff-line').first()).toBeVisible();

    /** The pointer over 80 lines of the first run of `side` in turn: each step's time until two frames after, and
     * whether the + was on that line then */
    const sweep = (side: string) =>
      page.evaluate(async (side) => {
        const frame = () => new Promise((r) => requestAnimationFrame(r));
        const code = document.querySelector<HTMLElement>(`.diff-view .diff-${side} .diff-code, .diff-view .diff-code`)!;
        const rows = [...code.querySelectorAll<HTMLElement>('.diff-line:not(.diff-pad)')].slice(0, 80);
        const steps: number[] = [];
        let followed = 0;
        // Each forced style read is a restyle of the whole page in the app's WebKit (ATM-644): the pointer forces none
        let reads = 0;
        const read = window.getComputedStyle;
        window.getComputedStyle = (el, pseudo) => {
          reads++;
          return read.call(window, el, pseudo);
        };
        for (const row of rows) {
          const box = row.getBoundingClientRect();
          const start = performance.now();
          code.dispatchEvent(
            new MouseEvent('mousemove', { bubbles: true, clientX: box.left + 40, clientY: box.top + box.height / 2 }),
          );
          await frame();
          await frame();
          steps.push(performance.now() - start);
          if (row.querySelector('.diff-plus')) followed++;
        }
        window.getComputedStyle = read;
        steps.sort((a, b) => a - b);
        return {
          steps: steps.length,
          followed,
          reads,
          median: Math.round(steps[steps.length >> 1]),
          slowest: Math.round(steps.at(-1)!),
          total: Math.round(steps.reduce((a, b) => a + b, 0)),
        };
      }, side);

    // Every run drawn first (CompMD highlights them in turn, ATM-587), so what is counted is the pointer's alone
    const drawn = () =>
      expect(diffOf(page, path).locator('.compmd[data-compmd="loading"]')).toHaveCount(0, { timeout: 20_000 });
    await drawn();
    const split = await sweep('old');
    await pickLayout(page, 'Unified');
    await setWrap(page, true);
    await expect(diffOf(page, path).locator('.diff-code.wrap').first()).toBeVisible();
    await drawn();
    const wrapped = await sweep('unified');
    console.log('pointer over lines (ms):', JSON.stringify({ split, wrapped }));
    for (const s of [split, wrapped]) {
      expect(s.followed).toBe(s.steps);
      expect(s.reads, 'computed-style reads while the pointer moves').toBe(0);
      // Two frames are ~33 ms; a step is that and its own work
      expect(s.median).toBeLessThan(BUDGET_MS / 4);
      expect(s.slowest).toBeLessThan(BUDGET_MS);
    }
  });

  // ATM-646: a review shaped as CompMD's CR-7 (15 files, one long: ~100,000 px of cards not made yet; CR-7's was 500,000,
  // which only costs this test time). A jump to its last file must not restyle the whole page over and over: with
  // CompMD 0.7.1 each CompMD page opened or closed set the document's adopted style sheets and read a computed style,
  // a full restyle each (~1 s in the app's WebKit). CompMD 0.8.0 shares one style sheet per document and reads the
  // color scheme only for a frame or a component (ATM-648): the jump restyles nothing, and the page itself forces none
  test('a jump to the last file of a long review restyles the page only for the CompMD pages it shows (measured)', async ({
    page,
    tasksServer,
  }) => {
    const sizes = Array.from({ length: 15 }, (_, i) => (i === 7 ? 5_000 : i % 3 === 0 ? 120 : 30));
    const files = sizes.map((added, i) => {
      const path = `src/f${String(i).padStart(2, '0')}.rs`;
      const body = Array.from({ length: added }, (_, n) => `+let v${n} = ${n};`).join('\n');
      return {
        path,
        old_path: path,
        status: 'modified',
        binary: false,
        patch: `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1,3 +1,${added + 3} @@\n line 1\n line 2\n line 3\n${body}\n`,
        before: `b${i}`,
        after: `a${i}`,
      };
    });
    await page.addInitScript(() => {
      const w = window as unknown as { restyles: Record<string, number> };
      w.restyles = { adopted: 0, computed: 0, pages: 0 };
      const desc = Object.getOwnPropertyDescriptor(Document.prototype, 'adoptedStyleSheets');
      if (desc?.set)
        Object.defineProperty(Document.prototype, 'adoptedStyleSheets', {
          ...desc,
          set(v) {
            w.restyles.adopted++;
            desc.set!.call(this, v);
          },
        });
      const read = window.getComputedStyle.bind(window);
      window.getComputedStyle = (el, pseudo) => {
        w.restyles.computed++;
        return read(el, pseudo);
      };
      // A CompMD page opened: its element marked compmd-page by CompMD
      new MutationObserver((list) => {
        for (const m of list)
          if (m.type === 'attributes' && (m.target as Element).classList.contains('compmd-page')) w.restyles.pages++;
      }).observe(document, { subtree: true, attributes: true, attributeFilter: ['class'] });
    });
    await openReviews(page, tasksServer);
    files.forEach((f) => {
      const added = f.patch
        .split('\n')
        .filter((l) => l.startsWith('+') && !l.startsWith('+++'))
        .map((l) => l.slice(1));
      const head = ['line 1', 'line 2', 'line 3'];
      tasksServer
        .setRevisionDocument(
          f.before,
          projectDocument(f.path, head.join('\n') + '\n', { kind: 'code', language: 'rust', line_offset: 1 }),
        )
        .setRevisionDocument(
          f.after,
          projectDocument(f.path, [...head, ...added].join('\n') + '\n', {
            kind: 'code',
            language: 'rust',
            line_offset: 1,
          }),
        );
    });
    tasksServer.setReview('CR-2', reviewPage({ chains: [], view: { round: 3, against: null, files } }));
    await page.goto(reviewPath(tasksServer, '/CR-2'));
    await expect(diffOf(page, files[0].path).locator('.diff-line').first()).toBeVisible();
    const height = await page.locator('.review-diffs').evaluate((el) => el.scrollHeight);
    expect(height).toBeGreaterThan(100_000);
    await page.waitForTimeout(1500);
    const counts = () =>
      page.evaluate(() => ({ ...(window as unknown as { restyles: Record<string, number> }).restyles }));
    const before = await counts();
    // The last file, from the tree; then a moment for whatever follows the jump
    await page.locator('.review-file-name').last().click();
    await expect(diffOf(page, files.at(-1)!.path).locator('.diff-line').first()).toBeVisible();
    await page.waitForTimeout(3000);
    const after = await counts();
    const jump = {
      adopted: after.adopted - before.adopted,
      computed: after.computed - before.computed,
      pages: after.pages - before.pages,
    };
    console.log('jump to the last file, restyle triggers:', JSON.stringify({ before, jump }));
    // The cards in view and near it, a page a side of each run: no more (the cards passed over aren't made)
    expect(jump.pages).toBeGreaterThan(0);
    expect(jump.pages).toBeLessThanOrEqual(8);
    // No page sets the document's sheets as it opens or closes (CompMD 0.8.0's one sheet a document; with 0.7.1, 10 for
    // 7 pages), and nothing reads a computed style (0.7.1 read 28: its scheme, four a page; the review's own code forced
    // 68 more before ATM-644)
    expect(jump.adopted).toBe(0);
    expect(jump.computed).toBe(0);
  });

  // ATM-587: a review shaped as CompMD's CR-1 (94 files, ~3,000 lines added: a few long files, most short, some long
  // lines), measured: its page opened, then its diffs scrolled from top to bottom
  test('a long review (94 files, ~3,000 lines): its diffs draw and scroll, measured', async ({ page, tasksServer }) => {
    const sizes = Array.from({ length: 94 }, (_, i) => (i % 31 === 0 ? 600 : i % 7 === 0 ? 120 : 12));
    const files = sizes.map((added, i) => {
      const path = `src/d${String(Math.floor(i / 10)).padStart(2, '0')}/f${String(i).padStart(3, '0')}.rs`;
      const longLine = (n: number) => `let value_${n} = "${'x'.repeat(n % 5 === 0 ? 240 : 30)}";`;
      const body = Array.from({ length: added }, (_, n) => `+${longLine(n)}`).join('\n');
      return {
        path,
        old_path: path,
        status: 'modified',
        binary: false,
        patch: `diff --git a/${path} b/${path}\n--- a/${path}\n+++ b/${path}\n@@ -1,3 +1,${added + 3} @@\n line 1\n line 2\n line 3\n${body}\n`,
        before: `b${i}`,
        after: `a${i}`,
      };
    });
    await openReviews(page, tasksServer);
    files.forEach((f, i) => {
      const head = ['line 1', 'line 2', 'line 3'];
      const added = f.patch
        .split('\n')
        .filter((l) => l.startsWith('+') && !l.startsWith('+++'))
        .map((l) => l.slice(1));
      const doc = (text: string) => projectDocument(f.path, text, { kind: 'code', language: 'rust', line_offset: 1 });
      tasksServer
        .setRevisionDocument(`b${i}`, doc(head.join('\n') + '\n'))
        .setRevisionDocument(`a${i}`, doc([...head, ...added].join('\n') + '\n'));
    });
    tasksServer.setReview('CR-2', reviewPage({ chains: [], view: { round: 3, against: null, files } }));
    await page.goto(reviewPath(tasksServer));
    await expect(page.locator('.review-row[data-review="CR-2"] .review-link')).toBeVisible();
    // From the review's page drawn (its data read) to its first diff's lines (ATM-1136: the diffs open with the page)
    const opened = await page.evaluate(async () => {
      const frame = () => new Promise((r) => requestAnimationFrame(r));
      (document.querySelector('.review-row[data-review="CR-2"] .review-link') as HTMLElement).click();
      while (!document.querySelector('#review-page[data-review="CR-2"] .review-file-card')) await frame();
      const start = performance.now();
      while (!document.querySelector('.diff-view .diff-line')) await frame();
      const firstDrawn = performance.now() - start;
      await frame();
      await frame();
      return { firstDrawn: Math.round(firstDrawn), settled: Math.round(performance.now() - start) };
    });
    await expect(page.locator('.review-file-card')).toHaveCount(94);
    // Scrolled in steps of a screen, as a reader does, each step waiting for its frame: the slowest frames, long
    // tasks and the whole time
    const scrolled = await page.evaluate(async () => {
      const pane = document.querySelector('.review-diffs') as HTMLElement;
      const long: number[] = [];
      const observer = new PerformanceObserver((list) => list.getEntries().forEach((e) => long.push(e.duration)));
      try {
        observer.observe({ type: 'longtask', buffered: false });
      } catch {
        // no long-task timing in this browser
      }
      const frame = () => new Promise((r) => requestAnimationFrame(r));
      const frames: number[] = [];
      const start = performance.now();
      let last = start;
      for (let steps = 0; steps < 2000 && pane.scrollTop + pane.clientHeight < pane.scrollHeight - 2; steps++) {
        pane.scrollTop += pane.clientHeight;
        await frame();
        const now = performance.now();
        frames.push(now - last);
        last = now;
      }
      observer.disconnect();
      // The first steps run into the page settling (the cards near the first screen made once it is idle, in one
      // frame of about 100 ms); each step's frame after them
      const settling = Math.round(Math.max(0, ...frames.slice(0, 3)));
      const afterSettled = Math.round(Math.max(0, ...frames.slice(3)));
      frames.sort((a, b) => b - a);
      return {
        steps: frames.length,
        total: Math.round(performance.now() - start),
        settling,
        afterSettled,
        slowest: frames.slice(0, 3).map(Math.round),
        median: Math.round(frames[Math.floor(frames.length / 2)] ?? 0),
        longTasks: long.length,
        longest: Math.round(Math.max(0, ...long)),
        rows: document.querySelectorAll('.diff-line').length,
        // Rows drawn more than FAR (3,200 px) and a screen away from the view: the page keeps none
        farRows: (() => {
          const view = pane.getBoundingClientRect();
          const reach = 3200 + view.height;
          return [...document.querySelectorAll('.review-file-card')].filter((card) => {
            const box = card.getBoundingClientRect();
            const far = box.bottom < view.top - reach || box.top > view.bottom + reach;
            return far && card.querySelector('.diff-line');
          }).length;
        })(),
        nodes: document.querySelectorAll('*').length,
        // Cards standing shorter than a header (ATM-615: the pane's column squeezed every skipped card to its border)
        collapsed: (() => {
          const head = (document.querySelector('.review-file-head') as HTMLElement).offsetHeight;
          return [...document.querySelectorAll('.review-file-card')].filter(
            (card) => card.getBoundingClientRect().height < head,
          ).length;
        })(),
      };
    });
    console.log('long review (ms):', JSON.stringify({ ...opened, ...scrolled }));
    // The end is reached; budgets follow from the measurements (docs/review-performance.md): the first file drawn
    // and the page settled within the interaction budget (measured: about 65 and 110 ms), no step after that a frame
    // of more than half of it (measured: about 30 ms), and the page holding the rows near the view, not every file's
    // (measured: 30 to 200 at the end; 7,788 before ATM-587)
    await expect(diffOf(page, files.at(-1)!.path)).toBeAttached();
    expect(opened.firstDrawn).toBeLessThan(BUDGET_MS);
    expect(scrolled.settling).toBeLessThan(BUDGET_MS);
    expect(scrolled.afterSettled).toBeLessThan(BUDGET_MS / 2);
    // Rows bounded by where the view is, not by a count: a 600-line file in view is 1,200 rows in split
    expect(scrolled.farRows).toBe(0);
    expect(scrolled.collapsed).toBe(0);

    // ATM-620: memory stays bounded by where the view is, not by every card ever made. Back to the top in steps of a
    // screen, the page settled, a garbage collection forced: the DOM nodes still alive (DevTools' count, detached ones
    // too) within a bound set from the measurements
    await page.evaluate(async () => {
      const pane = document.querySelector('.review-diffs') as HTMLElement;
      const frame = () => new Promise((r) => requestAnimationFrame(r));
      for (let steps = 0; steps < 2000 && pane.scrollTop > 0; steps++) {
        pane.scrollTop -= pane.clientHeight;
        await frame();
      }
    });
    // Settled (ATM-742): the work a scroll leaves (cards made or let go when the page is idle) done, as the page says it,
    // not after a fixed second, which a loaded run (CI's retry) doesn't always give it: the page's nodes the same over
    // two idle periods in a row
    await page.evaluate(async () => {
      const idle = () => new Promise((r) => requestIdleCallback(() => requestAnimationFrame(r), { timeout: 2000 }));
      let last = -1;
      for (let i = 0; i < 50; i++) {
        await idle();
        await idle();
        const now = document.querySelectorAll('*').length;
        if (now === last) return;
        last = now;
      }
    });
    const cdp = await page.context().newCDPSession(page);
    await cdp.send('Performance.enable');
    // Collected until nothing more goes (one collection can leave what the last one let go): the nodes still alive
    const nodes = async () => {
      await cdp.send('HeapProfiler.collectGarbage');
      const { metrics } = await cdp.send('Performance.getMetrics');
      return metrics.find((m) => m.name === 'Nodes')!.value;
    };
    let alive = await nodes();
    for (let i = 0; i < 5; i++) {
      const next = await nodes();
      if (next >= alive) break;
      alive = next;
    }
    console.log('long review, DOM nodes alive after down and back:', alive, 'on the page:', scrolled.nodes);
    // Measured (docs/diff-viewer-profile.md): 93,240 before the fixes (a render after its text was gone kept its
    // card; content-visibility kept every card's old layout), 21,840 after them; the page itself about 5,400
    expect(alive).toBeLessThan(30_000);
  });
});
