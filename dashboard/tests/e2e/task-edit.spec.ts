import type { Page } from '@playwright/test';
import { expect, openDashboard, test } from './helpers';
import { E2E_SESSION } from './session.mjs';

// The details' Edit mode (ATM-1171): a task edited from its details, saved through `PATCH …/tasks/<key>` with the
// page's session token, and shown as atm has it after; atm's refusal shown in the form. The fixture plays atm's edit.
const panel = (page: Page) => page.locator('#detail-panel');

async function openTask(page: Page, id: string) {
  await page.locator(`.task-card[data-id="${id}"] .task-name`).click();
  await expect(page.locator('#detail-description .compmd')).toHaveAttribute('data-compmd', 'ready');
}

test.describe('editing a task', () => {
  test.beforeEach(async ({ page, tasksServer }) => {
    await openDashboard(page, tasksServer, 'standard', { tab: 'list' });
  });

  test('saves what changed and shows the task as edited', async ({ page, tasksServer }) => {
    await openTask(page, 'T-004');
    await panel(page).locator('#detail-edit').click();
    const name = page.locator('#edit-name');
    await expect(name).toBeFocused();
    await expect(name).toHaveValue('User login');
    await name.fill('User login, with SSO');
    await page.locator('#edit-description').fill('Sign in with **SSO** too.');
    await page.locator('#edit-description-preview').click();
    await expect(page.locator('#edit-description-shown strong')).toHaveText('SSO');
    await page.locator('#edit-labels').fill('auth, sso');
    await page.locator('#edit-save').click();

    await expect(page.locator('#task-editor')).toBeHidden();
    expect(tasksServer.taskEdits).toEqual([
      {
        key: 'T-004',
        body: {
          name: 'User login, with SSO',
          description: 'Sign in with **SSO** too.',
          add_labels: ['auth', 'sso'],
        },
        session: E2E_SESSION,
      },
    ]);
    await expect(panel(page).locator('h3')).toHaveText('T-004 User login, with SSO');
    await expect(page.locator('#detail-description')).toContainText('Sign in with SSO too.');
  });

  test('shows atm’s refusal and keeps the draft; Cancel leaves it unsaved', async ({ page, tasksServer }) => {
    tasksServer.taskEditRefusal = { status: 400, error: 'T-004 can’t depend on T-099, which doesn’t exist' };
    await openTask(page, 'T-004');
    await panel(page).locator('#detail-edit').click();
    await page.locator('#edit-dependencies').fill('T-099');
    await page.locator('#edit-save').click();
    await expect(page.locator('#edit-error')).toHaveText('T-004 can’t depend on T-099, which doesn’t exist');
    await expect(page.locator('#edit-dependencies')).toHaveValue('T-099');
    await page.locator('#edit-cancel').click();
    await expect(page.locator('#task-editor')).toBeHidden();
    await expect(panel(page).locator('#detail-body')).toBeVisible();
    expect(tasksServer.taskEdits.map((e) => e.body)).toEqual([
      { add_dependencies: ['T-099'], remove_dependencies: ['T-002', 'T-003'] },
    ]);
  });
});
