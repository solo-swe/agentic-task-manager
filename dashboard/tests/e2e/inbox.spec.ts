import type { Page } from '@playwright/test';
import { expect, openDashboard, test, type FixtureInboxItem, type TasksServer } from './helpers';
import { E2E_SESSION } from './session.mjs';

// The Inbox page (docs/inbox-design.md §6, ATM-762), with the fixture playing atm's inbox routes and commands

const ITEMS: FixtureInboxItem[] = [
  { id: 'IN-3', text: 'Look at how others triage', state: 'created', created_by: 'Hakan' },
  { id: 'IN-2', text: 'a dark sidebar?', state: 'discarded', reason: 'The themes set it.', created_by: 'Hakan' },
  { id: 'IN-1', text: 'Remember the diff position', state: 'injected', tasks: ['T-004'], created_by: 'Hakan' },
];

async function openInbox(page: Page, tasksServer: TasksServer, items = ITEMS) {
  tasksServer.inbox = items.map((i) => ({ ...i }));
  await openDashboard(page, tasksServer, 'standard', { tab: 'inbox' });
  await expect(page.locator('#inbox-page')).toBeVisible();
}

const rows = (page: Page) => page.locator('#inbox-items .inbox-item');

test.describe('the Inbox page', () => {
  test('lists the open items; Enter in the box adds one, as the user, keeping the box focused', async ({
    page,
    tasksServer,
  }) => {
    await openInbox(page, tasksServer);
    await expect(rows(page)).toHaveCount(1);
    await expect(page.locator('.inbox-chip[data-state="created"]')).toHaveText('Not processed1');
    // The injected item, its tasks not started (ATM-798)
    await expect(page.locator('.inbox-chip[data-state="tasks"]')).toHaveText('Tasks created1');
    const box = page.locator('#inbox-add-text');
    await expect(box).toBeFocused();
    await box.fill('Scroll to the moved card');
    await box.press('Enter');
    await expect(rows(page)).toHaveCount(2);
    await expect(rows(page).first()).toContainText('IN-4');
    await expect(rows(page).first()).toContainText('Scroll to the moved card');
    await expect(box).toHaveValue('');
    await expect(box).toBeFocused();
    expect(tasksServer.inboxChanges).toEqual([
      { method: 'POST', path: '', body: { text: 'Scroll to the moved card' }, session: E2E_SESSION },
    ]);
  });

  test('Discard asks why; the item is then in Discarded with its reason, and Restore brings it back', async ({
    page,
    tasksServer,
  }) => {
    await openInbox(page, tasksServer);
    await rows(page).first().locator('[data-action="discard"]').click();
    const confirm = page.locator('#inbox-discard-confirm');
    await expect(confirm).toBeDisabled();
    await page.locator('#inbox-discard-reason').fill('Not now.');
    await confirm.click();
    await expect(page.locator('#inbox-empty')).toBeVisible();
    // The filter is the address's: Discarded, kept over a reload
    await page.locator('.inbox-chip[data-state="discarded"]').click();
    await expect(page).toHaveURL(/\/inbox\?(.*&)?state=discarded$/);
    await page.reload();
    await expect(rows(page)).toHaveCount(2);
    const it = page.locator('[data-item="IN-3"]');
    await expect(it).toContainText('discarded: Not now.');
    await it.locator('[data-action="restore"]').click();
    await expect(rows(page)).toHaveCount(1);
    // Back: Open again
    await page.goBack();
    await expect(page.locator('.inbox-chip[data-state="created"]')).toHaveAttribute('aria-pressed', 'true');
    await expect(rows(page)).toHaveCount(1);
  });

  test('All lists every state; an injected item links its task, which opens over the page', async ({
    page,
    tasksServer,
  }) => {
    await openInbox(page, tasksServer);
    await page.locator('.inbox-chip[data-state="all"]').click();
    await expect(rows(page)).toHaveCount(3);
    await page.locator('[data-item="IN-1"] .inbox-tasks a[data-task="T-004"]').click();
    await expect(page.locator('#detail-overlay')).toHaveClass(/open/);
    await expect(page).toHaveURL(/\/inbox\?(.*&)?state=all&task=T-004$/);
  });

  // ATM-812 (docs/inbox-replies-design.md §4, §6): an item's thread, the reply box, Question for you, Waiting on you
  test('an item opens on its thread: a note, a question and its answer; Question for you and Waiting on you follow', async ({
    page,
    tasksServer,
  }) => {
    await openInbox(page, tasksServer);
    const item = page.locator('[data-item="IN-3"]');
    // Opened: its thread (none yet) and the reply box
    await item.locator('.inbox-title').click();
    const thread = page.locator('#inbox-thread-IN-3');
    await expect(thread).toBeVisible();
    const kind = thread.locator('.inbox-reply-kind-choice');
    await expect(kind.locator('option')).toHaveText(['Note', 'Question']);
    const box = thread.locator('.inbox-reply-text');
    // A note; Enter sends
    await box.fill('One task, **probably**.');
    await box.press('Enter');
    await expect(thread.locator('.inbox-reply[data-reply="r1"] .inbox-reply-kind')).toHaveText('note');
    await expect(thread.locator('.inbox-reply[data-reply="r1"] strong')).toHaveText('probably');
    await expect(box).toHaveValue('');
    // A question: the item waits on you, the Waiting on you filter appears
    await kind.selectOption('question');
    await box.fill('Which board?');
    await thread.locator('.inbox-reply-send').click();
    await expect(thread.locator('.inbox-reply[data-reply="r2"]')).toHaveAttribute('data-open', 'true');
    await expect(item.locator('.inbox-question')).toHaveText('Question for you');
    const waiting = page.locator('.inbox-chip[data-state="waiting"]');
    await expect(waiting).toHaveText('Waiting on you1');
    // Its answer, picked by the question
    await expect(kind.locator('option')).toHaveText(['Note', 'Question', 'Answer r2']);
    await kind.selectOption('answer:r2');
    await box.fill('All of them.');
    await box.press('Enter');
    await expect(thread.locator('.inbox-reply[data-reply="r3"] .inbox-reply-kind')).toHaveText('answer to r2');
    await expect(thread.locator('.inbox-reply[data-reply="r2"]')).toHaveAttribute('data-open', 'false');
    await expect(item.locator('.inbox-question')).toHaveCount(0);
    await expect(waiting).toHaveCount(0);
    // Closed, the item says how many replies it has
    await item.locator('.inbox-title').click();
    await expect(item.locator('.inbox-reply-count')).toHaveText('3 replies');
    expect(tasksServer.inboxChanges.map((c) => [c.method, c.path, c.body])).toEqual([
      ['POST', '/IN-3/replies', { kind: 'note', body: 'One task, **probably**.' }],
      ['POST', '/IN-3/replies', { kind: 'question', body: 'Which board?' }],
      ['POST', '/IN-3/replies', { kind: 'answer', answers: 'r2', body: 'All of them.' }],
    ]);
  });

  test('Waiting on you lists the items with a question for you; one from another project waits on its requester', async ({
    page,
    tasksServer,
  }) => {
    const question = { id: 'r1', kind: 'question', body: 'Which one?' };
    await openInbox(page, tasksServer, [
      { id: 'IN-5', text: 'Ours', state: 'created', replies: [{ ...question }] },
      { id: 'IN-4', text: 'Theirs', state: 'created', from_project: 'LFB', replies: [{ ...question }] },
      ...ITEMS,
    ]);
    await expect(page.locator('[data-item="IN-5"] .inbox-question')).toHaveText('Question for you');
    await expect(page.locator('[data-item="IN-4"] .inbox-question')).toHaveText('Waiting on the requester');
    await page.locator('.inbox-chip[data-state="waiting"]').click();
    await expect(page).toHaveURL(/\/inbox\?(.*&)?state=waiting$/);
    await expect(rows(page)).toHaveCount(1);
    await expect(rows(page).first()).toHaveAttribute('data-item', 'IN-5');
  });

  // ATM-814 (docs/inbox-replies-design.md §4): the requester's project shows what other projects ask of it
  test('Asked of you: a question another project asks about an item left there, with a link to answer it there', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.addProject('second', 'minimal', 'Second Project');
    tasksServer.askedOfYou = [
      {
        project: 'second',
        project_name: 'SEC',
        item: {
          id: 'IN-7',
          text: 'Your API drops the sprint\n\nSeen on 0.45',
          state: 'created',
          from_project: 'STD',
          replies: [{ id: 'r1', kind: 'question', body: 'Which **route**?', by: 'Ana', open: true }],
          waiting_on_requester: true,
        },
      },
    ];
    await openInbox(page, tasksServer);
    const asked = page.locator('#inbox-asked');
    await expect(asked).toBeVisible();
    const entry = asked.locator('.inbox-asked-item[data-item="IN-7"]');
    await expect(entry.locator('.inbox-asked-project')).toHaveText('SEC');
    await expect(entry.locator('.inbox-asked-title')).toHaveText('Your API drops the sprint');
    await expect(entry.locator('.inbox-asked-question strong')).toHaveText('route');
    // The link opens that project's inbox, where it is answered
    await entry.locator('.inbox-asked-open').click();
    await expect(page).toHaveURL(/\/projects\/second\/inbox$/);
  });

  test('Asked of you: nothing asked, no section', async ({ page, tasksServer }) => {
    await openInbox(page, tasksServer);
    await expect(page.locator('#inbox-items')).toBeVisible();
    await expect(page.locator('#inbox-asked')).toHaveCount(0);
  });

  test('a reply atm refuses says why, and the text stays', async ({ page, tasksServer }) => {
    await openInbox(page, tasksServer);
    await page.locator('.inbox-chip[data-state="discarded"]').click();
    const item = page.locator('[data-item="IN-2"]');
    await item.locator('.inbox-title').click();
    // A decided item offers no question
    await expect(page.locator('#inbox-thread-IN-2 .inbox-reply-kind-choice option')).toHaveText(['Note']);
    tasksServer.inbox = [];
    const box = page.locator('#inbox-thread-IN-2 .inbox-reply-text');
    await box.fill('Too late');
    await box.press('Enter');
    await expect(page.locator('#inbox-problem')).toHaveText('no item IN-2');
    await expect(box).toHaveValue('Too late');
  });

  test('Edit changes an open item’s text in place', async ({ page, tasksServer }) => {
    await openInbox(page, tasksServer);
    await rows(page).first().locator('[data-action="edit"]').click();
    const text = page.getByRole('textbox', { name: "The item's text" });
    await text.fill('Look at how Linear triages');
    await page.getByRole('button', { name: 'Save' }).click();
    await expect(rows(page).first()).toContainText('Look at how Linear triages');
    expect(tasksServer.inboxChanges.at(-1)).toMatchObject({ method: 'PATCH', path: '/IN-3' });
  });

  test('in the app: through its commands, with no request to a server; the draft kept on its tab', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.inbox = ITEMS.map((i) => ({ ...i }));
    await page.goto(`/projects/${tasksServer.projectId}/inbox`);
    await expect(rows(page)).toHaveCount(1);
    const box = page.locator('#inbox-add-text');
    await box.fill('From the app');
    await box.press('Enter');
    await expect(rows(page)).toHaveCount(2);
    expect(tasksServer.inboxChanges.at(-1)).toMatchObject({ method: 'add_inbox_item' });
    expect(tasksServer.httpRequests.filter((p) => p.includes('/inbox'))).toEqual([]);
    // Half written, another tab and back: still there
    await box.fill('Half written');
    await tasksServer.pushLink('/projects');
    await expect(page.locator('#projects-overview')).toBeVisible();
    await page.locator('#app-sidebar-open [role="tab"]').first().click();
    await expect(page.locator('#inbox-add-text')).toHaveValue('Half written');
  });
});
