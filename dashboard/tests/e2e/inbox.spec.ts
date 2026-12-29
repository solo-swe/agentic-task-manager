import type { Page } from '@playwright/test';
import {
  addressOf,
  expect,
  leaveSettings,
  openDashboard,
  openSettingsSection,
  test,
  type FixtureInboxItem,
  type TasksServer,
} from './helpers';
import { E2E_SESSION } from './session.mjs';

const ITEMS: FixtureInboxItem[] = [
  { id: 'IN-3', text: 'Look at how others triage', state: 'created', created_by: 'Hakan' },
  { id: 'IN-2', text: 'a dark sidebar?', state: 'discarded', reason: 'The themes set it.', created_by: 'Hakan' },
  { id: 'IN-1', text: 'Remember the diff position', state: 'injected', created_by: 'Hakan' },
];

const idOf = (item: string) => `00000000-0000-4000-8000-${item.slice(3).padStart(12, '0')}`;

async function openInbox(page: Page, tasksServer: TasksServer, items = ITEMS) {
  tasksServer.inbox = items.map((i) => ({ ...i }));
  await openDashboard(page, tasksServer, 'standard', { tab: 'inbox' });
  await expect(page.locator('#inbox-page')).toBeVisible();
}

const column = (page: Page, status: string) => page.locator(`#inbox-page .kanban-column[data-status="${status}"]`);
const card = (page: Page, item: string) => page.locator(`#inbox-page .kanban-card[data-id="${idOf(item)}"]`);

test.describe('the Inbox page', () => {
  test('a board of the inbox’s statuses, Discarded behind Show skipped; no sprint, priority or claim on a card', async ({
    page,
    tasksServer,
  }) => {
    await openInbox(page, tasksServer);
    await expect(page.locator('#inbox-page #kanban')).toBeVisible();
    await expect(page.locator('#kanban')).toHaveCount(1);
    await expect(column(page, 'created').locator('.kanban-card')).toHaveCount(1);
    await expect(column(page, 'injected').locator('.kanban-card')).toHaveCount(1);
    await expect(column(page, 'discarded')).toHaveCount(0);
    await page.locator('#kanban-show-skipped').check();
    await expect(column(page, 'discarded').locator('.kanban-card')).toHaveCount(1);
    expect(tasksServer.listRequests).toContain(
      'collection=inbox&status=created&sort=ready_first&fields=card&offset=0&limit=50',
    );
    const open = card(page, 'IN-3');
    await expect(open).toContainText('Look at how others triage');
    await expect(open.locator('.kanban-card-sprint, .priority-badge, .kanban-claim, .kanban-next-up')).toHaveCount(0);
  });

  test('Enter in the box adds an item, as the user, as a card in Created, keeping the box focused', async ({
    page,
    tasksServer,
  }) => {
    await openInbox(page, tasksServer);
    const box = page.locator('#inbox-add-text');
    await expect(box).toBeFocused();
    await box.fill('Scroll to the moved card');
    await box.press('Enter');
    await expect(card(page, 'IN-4')).toContainText('Scroll to the moved card');
    await expect(column(page, 'created').locator('.kanban-card')).toHaveCount(2);
    await expect(box).toHaveValue('');
    await expect(box).toBeFocused();
    expect(tasksServer.inboxChanges).toEqual([
      {
        method: 'POST',
        path: '',
        body: { collection: 'inbox', text: 'Scroll to the moved card' },
        session: E2E_SESSION,
      },
    ]);
  });

  test('the list instead of the board, every item in it, remembered over a reload', async ({ page, tasksServer }) => {
    await openInbox(page, tasksServer);
    await page.locator('#inbox-list').click();
    await expect(page.locator('#inbox-page .task-card')).toHaveCount(3);
    await expect(page.locator('#inbox-page #kanban')).toHaveCount(0);
    await page.reload();
    await expect(page.locator('#inbox-list')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('#inbox-page .task-card')).toHaveCount(3);
  });

  test('an item’s details: its conversation, no type or sprint; Discard asks why, then Restore brings it back', async ({
    page,
    tasksServer,
  }) => {
    await openInbox(page, tasksServer, [
      {
        id: 'IN-3',
        text: 'Look at how others triage',
        state: 'created',
        replies: [{ id: 'r1', kind: 'question', body: 'Which **board**?', by: 'claude:1' }],
      },
    ]);
    await card(page, 'IN-3').locator('.kanban-card-name, a').first().click();
    const details = page.locator('#detail-overlay');
    await expect(details).toHaveClass(/open/);
    await expect(details.locator('#detail-sprint')).toHaveCount(0);
    await expect(details.locator('#detail-conversation-mark')).toHaveText('Question for you');
    const thread = details.locator('.conversation-thread[data-thread="c1"]');
    await expect(thread).toHaveAttribute('data-issue', 'true');
    await expect(thread.locator('strong')).toHaveText('board');
    await details.locator('#detail-discard').click();
    const confirm = page.locator('#inbox-discard-confirm');
    await expect(confirm).toBeDisabled();
    await page.locator('#inbox-discard-reason').fill('Not now.');
    await confirm.click();
    await expect(details.locator('#detail-restore')).toBeVisible();
    await details.locator('#detail-restore').click();
    await expect(details.locator('#detail-discard')).toBeVisible();
    expect(tasksServer.inboxChanges.map((c) => [c.method, c.path, c.body])).toEqual([
      ['PUT', '/IN-3/status', { status: 'discarded', reason: 'Not now.' }],
      ['PUT', '/IN-3/status', { status: 'created' }],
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
    await expect(card(page, 'IN-5').locator('.conversation-mark')).toHaveText('Question for you');
    await expect(card(page, 'IN-4').locator('.conversation-mark')).toHaveText('Waiting on the requester');
    const waiting = page.locator('#inbox-waiting-filter');
    await expect(waiting).toHaveText('Waiting on you (1)');
    await waiting.click();
    await expect(page.locator('#inbox-waiting .task-card')).toHaveCount(1);
    await expect(page.locator('#inbox-waiting .task-card')).toHaveAttribute('data-id', idOf('IN-5'));
    expect(tasksServer.listRequests).toContain('collection=inbox&question_for_you=true&offset=0&limit=50');
  });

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
    await entry.locator('.inbox-asked-open').click();
    await expect(page).toHaveURL(/\/projects\/second\/inbox$/);
  });

  test('Asked of you: nothing asked, no section', async ({ page, tasksServer }) => {
    await openInbox(page, tasksServer);
    await expect(page.locator('#inbox-page #kanban')).toBeVisible();
    await expect(page.locator('#inbox-asked')).toHaveCount(0);
  });

  test('back on the Kanban tab, the project’s tasks again', async ({ page, tasksServer }) => {
    await openInbox(page, tasksServer);
    await page.locator('#tab-kanban').click();
    await expect(page.locator('#kanban .kanban-card[data-id^="00000000-0000-4000-8000"]')).toHaveCount(0);
    await expect(page.locator('#kanban .kanban-card').first()).toBeVisible();
  });

  test('its key changed in Settings ▸ Keys opens the quick add, q no longer (ATM-1326)', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, 'standard');
    await openSettingsSection(page, 'keys');
    const field = page.locator('#key-add_to_inbox .key-field');
    await field.click();
    await field.press('i');
    await expect(field).toHaveText('i');
    await leaveSettings(page);
    await expect(page.locator('#kanban')).toBeVisible();
    await page.keyboard.press('q');
    await expect(page.locator('#quick-add-overlay')).not.toHaveClass(/open/);
    await page.keyboard.press('i');
    await expect(page.locator('#quick-add-overlay')).toHaveClass(/open/);
  });

  test('q on the Kanban tab opens the quick add, focused; Enter adds to the inbox through its route and closes', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.inbox = ITEMS.map((i) => ({ ...i }));
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#kanban')).toBeVisible();
    await page.keyboard.press('q');
    await expect(page.locator('#quick-add-overlay')).toHaveClass(/open/);
    const box = page.locator('#quick-add-text');
    await expect(box).toBeFocused();
    await expect(page.locator('#quick-add-project')).toHaveValue(tasksServer.projectId);
    await box.fill('Jotted from the board');
    await box.press('Enter');
    await expect(page.locator('#quick-add-overlay')).not.toHaveClass(/open/);
    expect(tasksServer.inboxChanges).toEqual([
      { method: 'POST', path: '', body: { collection: 'inbox', text: 'Jotted from the board' }, session: E2E_SESSION },
    ]);
    await page.locator('#tab-inbox').click();
    await expect(card(page, 'IN-4')).toContainText('Jotted from the board');
  });

  test('q, then More… (Ctrl+Enter): the item added, and its details open on the Inbox page in Edit mode, writing its description (ATM-1269)', async ({
    page,
    tasksServer,
  }) => {
    tasksServer.inbox = ITEMS.map((i) => ({ ...i }));
    await openDashboard(page, tasksServer, 'standard');
    await expect(page.locator('#kanban')).toBeVisible();
    await page.keyboard.press('q');
    const box = page.locator('#quick-add-text');
    await expect(box).toBeFocused();
    await box.fill('A longer thought');
    await box.press('Control+Enter');
    await expect(page.locator('#quick-add-overlay')).not.toHaveClass(/open/);
    expect(tasksServer.inboxChanges).toEqual([
      { method: 'POST', path: '', body: { collection: 'inbox', text: 'A longer thought' }, session: E2E_SESSION },
    ]);
    await expect
      .poll(() => addressOf(page))
      .toMatch(new RegExp(`^/projects/${tasksServer.projectId}/inbox\\?task=${idOf('IN-4')}`));
    await expect(page.locator('#task-editor')).toBeVisible();
    await expect(page.locator('#edit-description')).toBeFocused();
  });

  test('q typed in the search box is a letter; Esc closes the quick add, adding nothing', async ({
    page,
    tasksServer,
  }) => {
    await openDashboard(page, tasksServer, 'standard');
    const search = page.locator('#task-search');
    await search.click();
    await page.keyboard.press('q');
    await expect(search).toHaveValue('q');
    await expect(page.locator('#quick-add-overlay')).not.toHaveClass(/open/);
    await search.blur();
    await page.keyboard.press('q');
    await expect(page.locator('#quick-add-overlay')).toHaveClass(/open/);
    await page.locator('#quick-add-text').fill('never mind');
    await page.keyboard.press('Escape');
    await expect(page.locator('#quick-add-overlay')).not.toHaveClass(/open/);
    expect(tasksServer.inboxChanges).toEqual([]);
  });

  test('in the app: through its commands, with no request to a server; the draft kept on its tab', async ({
    page,
    tasksServer,
  }) => {
    await tasksServer.asApp();
    tasksServer.use('standard');
    tasksServer.inbox = ITEMS.map((i) => ({ ...i }));
    await page.goto(`/projects/${tasksServer.projectId}/inbox`);
    await expect(column(page, 'created').locator('.kanban-card')).toHaveCount(1);
    const box = page.locator('#inbox-add-text');
    await box.fill('From the app');
    await box.press('Enter');
    await expect(column(page, 'created').locator('.kanban-card')).toHaveCount(2);
    expect(tasksServer.inboxChanges.at(-1)).toMatchObject({ method: 'add_task' });
    expect(tasksServer.httpRequests.filter((p) => p.includes('/inbox') || p.includes('collection='))).toEqual([]);
    await box.fill('Half written');
    await tasksServer.pushLink('/projects');
    await expect(page.locator('#projects-overview')).toBeVisible();
    await page.locator('#app-sidebar-open [role="tab"]').first().click();
    await expect(page.locator('#inbox-add-text')).toHaveValue('Half written');
  });
});
