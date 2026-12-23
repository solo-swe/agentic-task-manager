import { render, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { AskedItem } from '$generated/api';
import AskedOfYou from '../../src/lib/inbox/AskedOfYou.svelte';
import { dashboard } from '../../src/lib/state.svelte';

// Asked of you (ATM-814, docs/inbox-replies-design.md §4): what other projects ask of this one, on its Inbox page

const loadAsked = vi.fn();
vi.mock('../../src/lib/api/inbox', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/inbox')>()),
  loadAsked: (...args: unknown[]) => loadAsked(...args),
}));

const entry = (project: string, id: string, questions: { id: string; body: string; open: boolean }[]): AskedItem => ({
  project,
  project_name: project.toUpperCase(),
  item: {
    id,
    key: id,
    text: `${id}: a bug in the API\n\nMore`,
    state: 'created',
    from_project: 'LFB',
    replies: questions.map((q) => ({ ...q, kind: 'question' as const, by: 'Ana' })),
    waiting_on_requester: true,
    open_questions: questions.filter((q) => q.open).map((q) => q.id),
  },
});

describe('AskedOfYou', () => {
  beforeEach(() => {
    loadAsked.mockReset();
    dashboard.workspace = 'default';
  });

  it('each item another project asks about: its project, its first line, its open questions, a link to answer there', async () => {
    loadAsked.mockResolvedValue({
      unchanged: false,
      validators: {},
      asked: [
        entry('atm', 'IN-4', [
          { id: 'r1', body: 'Which version?', open: false },
          { id: 'r2', body: 'Still on 0.45?', open: true },
        ]),
        entry('cmd', 'IN-9', [{ id: 'r1', body: 'Steps?', open: true }]),
      ],
    });
    const { container } = render(AskedOfYou, { project: 'lfb' });
    await waitFor(() => expect(container.querySelector('#inbox-asked')).not.toBeNull());
    expect(loadAsked).toHaveBeenCalledWith('lfb', undefined, undefined);
    const items = [...container.querySelectorAll<HTMLElement>('.inbox-asked-item')];
    expect(items.map((i) => [i.dataset.project, i.dataset.item])).toEqual([
      ['atm', 'IN-4'],
      ['cmd', 'IN-9'],
    ]);
    expect(items[0].querySelector('.inbox-asked-project')).toHaveTextContent('ATM');
    expect(items[0].querySelector('.inbox-asked-title')).toHaveTextContent('IN-4: a bug in the API');
    // Only the open question
    expect([...items[0].querySelectorAll<HTMLElement>('.inbox-asked-question')].map((q) => q.dataset.reply)).toEqual([
      'r2',
    ]);
    expect(items[0].querySelector('.inbox-asked-open')).toHaveAttribute('href', '/projects/atm/inbox');
    expect(items[0].querySelector('.inbox-asked-open')).toHaveTextContent("Answer in ATM's inbox");
  });

  it('nothing asked, or the read failing: no section', async () => {
    loadAsked.mockResolvedValue({ unchanged: false, validators: {}, asked: [] });
    const empty = render(AskedOfYou, { project: 'lfb' });
    await waitFor(() => expect(loadAsked).toHaveBeenCalled());
    expect(empty.container.querySelector('#inbox-asked')).toBeNull();
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    loadAsked.mockRejectedValue(new Error('HTTP 500'));
    const failed = render(AskedOfYou, { project: 'lfb' });
    await waitFor(() => expect(logged).toHaveBeenCalled());
    expect(failed.container.querySelector('#inbox-asked')).toBeNull();
    logged.mockRestore();
  });

  it('asked again on each refresh of the page’s inbox, by its validators', async () => {
    loadAsked.mockResolvedValue({ unchanged: false, validators: { etag: '"a1"' }, asked: [] });
    const { rerender } = render(AskedOfYou, { project: 'lfb', refresh: 1 });
    await waitFor(() => expect(loadAsked).toHaveBeenCalledTimes(1));
    loadAsked.mockResolvedValue({ unchanged: true });
    await rerender({ project: 'lfb', refresh: 2 });
    await waitFor(() => expect(loadAsked).toHaveBeenCalledTimes(2));
    expect(loadAsked).toHaveBeenLastCalledWith('lfb', undefined, { etag: '"a1"' });
  });
});
