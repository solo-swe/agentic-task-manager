import type { Page } from '@playwright/test';
import { openDashboard, projectDocument, TasksServer } from './helpers';
import { AGENT, chainOn, comment, MADE, reviewFixture, SIDES } from '../fixtures/review-page';
import type { ReviewPageData, ReviewStatus, ViewFile } from '../../src/lib/reviews/types';

// The review page's fake API (ATM-1114, docs/code-reviews-analysis.md §3.11): the page alone, on the e2e fixture's
// review routes, never atm. A test opens CR-7 from the review fixture, then says what happens next and when: another
// person's comment, a reply, a resolve, a new round, a decision, the task changing, a refused or slow write, the feed
// dropping. An event changes what the routes answer; the page sees it on its next ask, which `deliver` brings with the
// page's clock (its 10-second poll), never by waiting in real time.

/** What the page asks for again every 10 s while it is in view (`ReviewsTab.svelte`) */
const POLL_MS = 10_000;

export class ReviewFake {
  /** The page as the routes answer it now, the latest round's */
  data: ReviewPageData = reviewFixture();
  /** Earlier rounds' pages, served to an ask naming their round */
  private earlier = new Map<number, ReviewPageData>();
  private changes = 0;
  /** Other tabs on the same review, each its page and the fixture's server for it: served what this one is */
  private tabs: { page: Page; server: TasksServer }[] = [];

  constructor(
    readonly page: Page,
    readonly server: TasksServer,
  ) {}

  /** Another tab of the same browser on the review, at `query`: served as this one is, its clock its own */
  async openTab(query = ''): Promise<Page> {
    const page = await this.page.context().newPage();
    const server = new TasksServer(page);
    await server.install();
    this.tabs.push({ page, server });
    await this.openOn(page, server, query);
    return page;
  }

  get reference(): string {
    return this.data.review.reference;
  }

  /** The address of the review's page, with `query` (`?file=src/app.rs`) */
  address(query = ''): string {
    return `/projects/${this.server.projectId}/reviews/${this.reference}${query}`;
  }

  /** The page's clock installed (so the poll is the test's to run), the review served, its page opened at `query`.
   * `realClock`: the browser's own, for a test timing the page against the budget (ATM-982): the fake clock's animation
   * frames wait on its time, so a frame counted there isn't one painted */
  async open(query = '', { realClock = false } = {}): Promise<void> {
    await this.openOn(this.page, this.server, query, realClock);
  }

  private async openOn(page: Page, server: TasksServer, query: string, realClock = false): Promise<void> {
    if (!realClock) await page.clock.install();
    for (const side of SIDES)
      server.setRevisionDocument(
        side.revision,
        projectDocument(
          side.path,
          side.text,
          side.code ? { kind: 'code', language: side.code, line_offset: 1 } : undefined,
        ),
      );
    server.setReviews({
      reviews: [{ review: this.data.review, branch: this.data.branch, chains: 1, open: 1, needs_you: true }],
      you: this.data.you,
    });
    this.serveOn(server);
    await openDashboard(page, server, 'standard', { tab: 'reviews' });
    await page.goto(this.address(query));
  }

  /** What the routes answer, now, in every tab: the latest page, and each earlier round's */
  private serve(): this {
    for (const server of [this.server, ...this.tabs.map((t) => t.server)]) this.serveOn(server);
    return this;
  }

  private serveOn(server: TasksServer) {
    server.setReview(this.reference, structuredClone(this.data));
    for (const [round, page] of this.earlier) server.setReviewRound(this.reference, round, structuredClone(page));
  }

  /** A file of the view, added or changed in place by path (a binary file, a submodule), then served */
  withFile(file: ViewFile): this {
    const others = this.data.view.files.filter((f) => f.path !== file.path);
    this.data.view = { ...this.data.view, files: [...others, file] };
    return this.serve();
  }

  /** The review changed: a later `updated`, as atm stamps every change, then served */
  private changed(): this {
    this.changes += 1;
    this.data.review.updated = new Date(Date.parse(MADE) + this.changes * 1000).toISOString();
    return this.serve();
  }

  /** Another person's (or an agent's) comment on line `line` of `path`, on the round shown */
  comment(id: string, path: string, line: number, body: string, by = AGENT): this {
    const chain = chainOn(`t-${id}`, path, line, this.data.view.round, [comment(id, body, by)]);
    this.data.chains = [...this.data.chains, chain];
    return this.changed();
  }

  /** A reply by `by` to the first comment of chain `chain` */
  reply(chain: string, id: string, body: string, by = AGENT): this {
    const found = this.data.chains.find((c) => c.id === chain)!;
    found.comments[0].replies = [...found.comments[0].replies, comment(id, body, by, null)];
    return this.changed();
  }

  /** Comment `id`'s box ticked, by someone else */
  resolve(id: string): this {
    for (const chain of this.data.chains) for (const c of chain.comments) if (c.id === id) c.resolved = true;
    return this.changed();
  }

  /** The agent's next round, changing `files` (the round shown's files by default); the round before stays served */
  newRound(files: ViewFile[] = this.data.view.files): this {
    const before = structuredClone(this.data);
    this.earlier.set(before.view.round, before);
    const number = this.data.rounds.length + 1;
    this.data.rounds = [
      ...this.data.rounds,
      { number, kind: { kind: 'range', base: `r${number - 1}`, head: `r${number}` }, files: [], by: AGENT, at: MADE },
    ];
    this.data.view = { ...this.data.view, round: number, files };
    return this.changed();
  }

  /** Someone else decided: approved, changes asked for, or closed; what the reader may do follows */
  decide(status: ReviewStatus): this {
    this.data.review.status = status;
    this.data.needs_you = false;
    const ended = status === 'approved' || status === 'closed';
    const no = (why: string) => ({ ok: false, why });
    this.data.can = {
      ...this.data.can,
      approve: ended ? no(`CR-7 is ${status}: it can’t be changed`) : { ok: true },
      request_changes: no(`CR-7 is ${status.replace('_', ' ')}: it can’t be sent back`),
      close: ended ? no(`CR-7 is ${status}: it can’t be changed`) : { ok: true },
      reopen: ended ? { ok: true } : no(`CR-7 is ${status.replace('_', ' ')}: it can’t be reopened`),
    };
    return this.changed();
  }

  /** The review's task list changed (another task added to it) */
  taskChanged(): this {
    this.data.review.tasks = [...this.data.review.tasks, 'T-002'];
    return this.changed();
  }

  /** The page's next writes refused by atm, with `status` and its reason */
  refuseWrites(status: number, error: string): this {
    this.server.answerReviewChanges(status, { error });
    return this;
  }

  /** The page's next writes held until the returned function is called: a slow answer */
  holdWrites(): () => void {
    let release = () => {};
    this.server.reviewChangesHeld = new Promise((done) => (release = () => done(undefined)));
    return release;
  }

  /** The feed dropped: the page's asks for the review fail, as with atm serve gone */
  dropFeed(): this {
    this.server.refuseReview(this.reference, 503, 'atm serve isn’t answering');
    return this;
  }

  /** The feed back */
  restoreFeed(): this {
    this.server.acceptReview(this.reference);
    return this;
  }

  /** The page's next ask in every tab, as its poll makes it: what the events changed reaches them now */
  async deliver(): Promise<void> {
    for (const page of [this.page, ...this.tabs.map((t) => t.page)]) await page.clock.runFor(POLL_MS);
  }
}

/** The kinds of update a review gets while it is open (§3.3's list), each as the fake makes it. `held`: the page keeps
 * it behind the updates icon (ATM-1140, `updates.ts`'s `holdRead`); the others it shows at once (the header's fields)
 * or never gets (the feed dropped) */
export const UPDATES: { name: string; held: boolean; make: (fake: ReviewFake) => unknown }[] = [
  { name: 'nothing changed', held: false, make: () => undefined },
  {
    name: 'another person’s comment on the same file',
    held: true,
    make: (f) => f.comment('c20', 'src/app.rs', 100, 'And here?'),
  },
  { name: 'a reply on the open thread', held: true, make: (f) => f.reply('t1', 'c21', 'Because it sums.') },
  { name: 'a comment resolved by someone else', held: true, make: (f) => f.resolve('c1') },
  { name: 'a new round', held: true, make: (f) => f.newRound() },
  { name: 'a decision by someone else', held: false, make: (f) => f.decide('changes_requested') },
  { name: 'the task changing', held: false, make: (f) => f.taskChanged() },
  { name: 'the feed dropping', held: false, make: (f) => f.dropFeed() },
];
